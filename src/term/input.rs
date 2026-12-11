//! Turns terminal key and mouse events into the controls the game reads each
//! frame.
//!
//! Terminals that report key releases give exact held keys. Others only
//! repeat presses while a key is down, so a key counts as held for a short
//! while after each press: long enough to bridge the first repeat delay,
//! short enough that letting go stops you quickly. Where the operating
//! system will say which keys are physically down, that is used instead, so
//! holding several keys at once is exact and instant everywhere.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

use device_query::{DeviceQuery, DeviceState, Keycode};

use crate::math::Vec2;

/// Frames in a row where the terminal reported a held key but the system
/// showed none, after which the system is taken to be blind.
const BLIND_AFTER: u8 = 12;

/// The system's own view of which keys are down.
struct OsKeys(DeviceState);

impl OsKeys {
    /// Opens it unless switched off with `DEAD_STILL_OS_KEYS=0`, or the game
    /// runs over a remote login where this keyboard is not the player's.
    fn open() -> Option<Self> {
        match std::env::var("DEAD_STILL_OS_KEYS").ok().as_deref() {
            Some("0" | "off" | "false") => return None,
            Some("1" | "on" | "true") => {}
            _ => {
                let remote = ["SSH_CONNECTION", "SSH_TTY", "SSH_CLIENT"]
                    .iter()
                    .any(|name| std::env::var_os(name).is_some());
                if remote {
                    return None;
                }
            }
        }
        // Some systems refuse by panicking instead of returning nothing.
        catch_unwind(DeviceState::new).ok().map(Self)
    }

    /// Fills `down` with the held keys that are down, and returns whether the
    /// system showed any key at all.
    fn read(&self, down: &mut [bool; HeldKey::COUNT]) -> bool {
        *down = [false; HeldKey::COUNT];
        let keys = catch_unwind(AssertUnwindSafe(|| self.0.get_keys())).unwrap_or_default();
        for key in &keys {
            if let Some(k) = os_held(key) {
                down[k as usize] = true;
            }
        }
        !keys.is_empty()
    }
}

/// How long a single press counts as held before the first repeat arrives.
const FIRST_HOLD: Duration = Duration::from_millis(330);
/// How long each repeat extends the hold.
const REPEAT_HOLD: Duration = Duration::from_millis(130);
/// Presses closer together than this are treated as key repeat.
const REPEAT_WINDOW: Duration = Duration::from_millis(600);
/// The mouse steers the aim for this long after it last moved.
const MOUSE_AIM: Duration = Duration::from_secs(3);

/// One-shot actions, delivered once per press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Throw,
    Pickup,
    Dash,
    Pause,
    Confirm,
    Choice(u8),
    Mute,
    Quit,
    Restart,
    Up,
    Down,
    Left,
    Right,
    ForceQuit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeldKey {
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    AimUp,
    AimDown,
    AimLeft,
    AimRight,
}

impl HeldKey {
    const COUNT: usize = 8;

    /// The key for the other way along the same axis.
    const fn opposite(self) -> Self {
        match self {
            Self::MoveUp => Self::MoveDown,
            Self::MoveDown => Self::MoveUp,
            Self::MoveLeft => Self::MoveRight,
            Self::MoveRight => Self::MoveLeft,
            Self::AimUp => Self::AimDown,
            Self::AimDown => Self::AimUp,
            Self::AimLeft => Self::AimRight,
            Self::AimRight => Self::AimLeft,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Hold {
    down: bool,
    until: Option<Instant>,
    last_press: Option<Instant>,
}

/// What the player is doing this frame.
#[derive(Debug, Clone, Default)]
pub struct Controls {
    /// Normalized movement direction, or zero.
    pub movement: Vec2,
    /// Direction from the aim keys, or zero.
    pub aim_keys: Vec2,
    /// The mouse cell, while the mouse is steering the aim.
    pub mouse: Option<(u16, u16)>,
    /// The left mouse button is down.
    pub mouse_fire: bool,
    pub actions: Vec<Action>,
}

impl Controls {
    /// Whether `action` was pressed this frame.
    pub fn pressed(&self, action: Action) -> bool {
        self.actions.contains(&action)
    }

    /// Whether the player is trying to attack.
    pub fn firing(&self) -> bool {
        self.mouse_fire || !self.aim_keys.is_zero()
    }
}

/// Tracks held keys, the mouse and pending actions between frames.
pub struct Input {
    holds: [Hold; HeldKey::COUNT],
    key_releases: bool,
    actions: Vec<Action>,
    mouse_pos: Option<(u16, u16)>,
    mouse_moved: Option<Instant>,
    mouse_left: bool,
    os: Option<OsKeys>,
    os_down: [bool; HeldKey::COUNT],
    /// Held keys the terminal reported since the last frame.
    tapped: [bool; HeldKey::COUNT],
    missed: u8,
    unfocused: bool,
}

impl Input {
    pub fn new(key_releases: bool) -> Self {
        Self {
            holds: [Hold::default(); HeldKey::COUNT],
            key_releases,
            actions: Vec::new(),
            mouse_pos: None,
            mouse_moved: None,
            mouse_left: false,
            os: None,
            os_down: [false; HeldKey::COUNT],
            tapped: [false; HeldKey::COUNT],
            missed: 0,
            unfocused: false,
        }
    }

    /// Asks the system which keys are down, for terminals that report no
    /// releases. Does nothing where the terminal does, or the system will not say.
    pub fn use_os_keys(&mut self) {
        if !self.key_releases {
            self.os = OsKeys::open();
        }
    }

    /// Refreshes the system's key state and drops it if it never agrees with
    /// the terminal.
    fn read_os(&mut self) {
        let Some(os) = &self.os else {
            return;
        };
        let any = os.read(&mut self.os_down);
        if any {
            self.missed = 0;
        } else if self.tapped.iter().any(|&t| t) {
            self.missed = self.missed.saturating_add(1);
            if self.missed >= BLIND_AFTER {
                self.os = None;
                self.os_down = [false; HeldKey::COUNT];
            }
        }
    }

    /// Feeds one terminal event.
    pub fn handle(&mut self, event: &Event, now: Instant) {
        match event {
            Event::Key(key) => self.key(key, now),
            Event::Mouse(mouse) => self.mouse(mouse, now),
            Event::FocusGained => self.unfocused = false,
            Event::FocusLost => {
                self.unfocused = true;
                self.release_all();
                self.actions.push(Action::Pause);
            }
            _ => {}
        }
    }

    fn key(&mut self, key: &KeyEvent, now: Instant) {
        if key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Char('c' | 'C'))
        {
            self.actions.push(Action::ForceQuit);
            return;
        }
        let held = held_key(key.code);
        match key.kind {
            KeyEventKind::Release => {
                if let Some(k) = held {
                    self.holds[k as usize].down = false;
                    self.holds[k as usize].until = None;
                }
            }
            KeyEventKind::Press | KeyEventKind::Repeat => {
                if let Some(k) = held {
                    self.press_held(k, now);
                    // Arrow keys also steer menus; only the first press counts.
                    if key.kind == KeyEventKind::Press
                        && let Some(nav) = menu_action(k)
                    {
                        self.actions.push(nav);
                    }
                }
                if key.kind == KeyEventKind::Press
                    && let Some(action) = action_for(key.code)
                {
                    self.actions.push(action);
                }
            }
        }
    }

    /// Records a press or repeat of a held key.
    fn press_held(&mut self, k: HeldKey, now: Instant) {
        // Pressing a direction cancels its opposite, so tapping left then
        // right turns at once even without release events.
        let opposite = &mut self.holds[k.opposite() as usize];
        opposite.down = false;
        opposite.until = None;
        if k as usize >= HeldKey::AimUp as usize {
            // Keyboard aim takes over from the mouse.
            self.mouse_moved = None;
        }
        self.tapped[k as usize] = true;
        let hold = &mut self.holds[k as usize];
        if self.key_releases {
            hold.down = true;
        } else {
            let repeating = hold
                .last_press
                .is_some_and(|t| now.duration_since(t) < REPEAT_WINDOW);
            hold.until = Some(now + if repeating { REPEAT_HOLD } else { FIRST_HOLD });
        }
        hold.last_press = Some(now);
    }

    /// Tracks the mouse position and buttons.
    fn mouse(&mut self, mouse: &MouseEvent, now: Instant) {
        self.mouse_pos = Some((mouse.column, mouse.row));
        match mouse.kind {
            MouseEventKind::Moved | MouseEventKind::Drag(_) => {
                self.mouse_moved = Some(now);
            }
            MouseEventKind::Down(MouseButton::Left) => {
                self.mouse_moved = Some(now);
                self.mouse_left = true;
            }
            MouseEventKind::Up(MouseButton::Left) => self.mouse_left = false,
            MouseEventKind::Down(MouseButton::Right) => {
                self.mouse_moved = Some(now);
                self.actions.push(Action::Throw);
            }
            _ => {}
        }
    }

    /// Lets go of every key, for when the window loses focus.
    pub fn release_all(&mut self) {
        for hold in &mut self.holds {
            hold.down = false;
            hold.until = None;
        }
        self.mouse_left = false;
    }

    fn is_held(&self, k: HeldKey, now: Instant) -> bool {
        if self.os.is_some() && !self.unfocused {
            return self.os_down[k as usize] || self.tapped[k as usize];
        }
        let hold = self.holds[k as usize];
        hold.down || hold.until.is_some_and(|t| now < t)
    }

    fn axis(&self, neg: HeldKey, pos: HeldKey, now: Instant) -> f32 {
        f32::from(u8::from(self.is_held(pos, now))) - f32::from(u8::from(self.is_held(neg, now)))
    }

    /// The controls for this frame. One-shot actions are handed out once.
    pub fn frame(&mut self, now: Instant) -> Controls {
        self.read_os();
        let movement = Vec2::new(
            self.axis(HeldKey::MoveLeft, HeldKey::MoveRight, now),
            self.axis(HeldKey::MoveUp, HeldKey::MoveDown, now),
        )
        .normalized();
        let aim_keys = Vec2::new(
            self.axis(HeldKey::AimLeft, HeldKey::AimRight, now),
            self.axis(HeldKey::AimUp, HeldKey::AimDown, now),
        )
        .normalized();
        let mouse_active = self
            .mouse_moved
            .is_some_and(|t| now.duration_since(t) < MOUSE_AIM)
            || self.mouse_left;
        let controls = Controls {
            movement,
            aim_keys,
            mouse: if mouse_active { self.mouse_pos } else { None },
            mouse_fire: self.mouse_left,
            actions: std::mem::take(&mut self.actions),
        };
        self.tapped = [false; HeldKey::COUNT];
        controls
    }
}

/// The held key a physical key stands for, if any.
const fn os_held(key: &Keycode) -> Option<HeldKey> {
    Some(match key {
        Keycode::W => HeldKey::MoveUp,
        Keycode::S => HeldKey::MoveDown,
        Keycode::A => HeldKey::MoveLeft,
        Keycode::D => HeldKey::MoveRight,
        Keycode::Up | Keycode::I => HeldKey::AimUp,
        Keycode::Down | Keycode::K => HeldKey::AimDown,
        Keycode::Left | Keycode::J => HeldKey::AimLeft,
        Keycode::Right | Keycode::L => HeldKey::AimRight,
        _ => return None,
    })
}

/// The held key a key code stands for, if any.
fn held_key(code: KeyCode) -> Option<HeldKey> {
    Some(match code {
        KeyCode::Char('w' | 'W') => HeldKey::MoveUp,
        KeyCode::Char('s' | 'S') => HeldKey::MoveDown,
        KeyCode::Char('a' | 'A') => HeldKey::MoveLeft,
        KeyCode::Char('d' | 'D') => HeldKey::MoveRight,
        KeyCode::Up | KeyCode::Char('i' | 'I') => HeldKey::AimUp,
        KeyCode::Down | KeyCode::Char('k' | 'K') => HeldKey::AimDown,
        KeyCode::Left | KeyCode::Char('j' | 'J') => HeldKey::AimLeft,
        KeyCode::Right | KeyCode::Char('l' | 'L') => HeldKey::AimRight,
        _ => return None,
    })
}

const fn menu_action(k: HeldKey) -> Option<Action> {
    match k {
        HeldKey::AimUp | HeldKey::MoveUp => Some(Action::Up),
        HeldKey::AimDown | HeldKey::MoveDown => Some(Action::Down),
        HeldKey::AimLeft | HeldKey::MoveLeft => Some(Action::Left),
        HeldKey::AimRight | HeldKey::MoveRight => Some(Action::Right),
    }
}

/// The one-shot action a key code stands for, if any.
fn action_for(code: KeyCode) -> Option<Action> {
    Some(match code {
        KeyCode::Char(' ') => Action::Dash,
        KeyCode::Char('f' | 'F') => Action::Throw,
        KeyCode::Char('e' | 'E') => Action::Pickup,
        KeyCode::Char('p' | 'P') | KeyCode::Esc => Action::Pause,
        KeyCode::Enter => Action::Confirm,
        KeyCode::Char('m' | 'M') => Action::Mute,
        KeyCode::Char('q' | 'Q') => Action::Quit,
        KeyCode::Char('r' | 'R') => Action::Restart,
        KeyCode::Char(c @ '1'..='3') => Action::Choice(c as u8 - b'1'),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyEventState;

    fn key(code: KeyCode, kind: KeyEventKind) -> Event {
        Event::Key(KeyEvent {
            code,
            modifiers: KeyModifiers::NONE,
            kind,
            state: KeyEventState::NONE,
        })
    }

    #[test]
    fn release_events_end_the_hold() {
        let mut input = Input::new(true);
        let now = Instant::now();
        input.handle(&key(KeyCode::Char('d'), KeyEventKind::Press), now);
        assert!(input.frame(now).movement.x > 0.9);
        input.handle(&key(KeyCode::Char('d'), KeyEventKind::Release), now);
        assert!(input.frame(now).movement.is_zero());
    }

    #[test]
    fn without_releases_a_press_expires() {
        let mut input = Input::new(false);
        let now = Instant::now();
        input.handle(&key(KeyCode::Char('w'), KeyEventKind::Press), now);
        assert!(input.frame(now).movement.y < -0.9);
        assert!(input.frame(now + FIRST_HOLD * 2).movement.is_zero());
    }

    #[test]
    fn opposite_direction_cancels() {
        let mut input = Input::new(false);
        let now = Instant::now();
        input.handle(&key(KeyCode::Char('a'), KeyEventKind::Press), now);
        input.handle(&key(KeyCode::Char('d'), KeyEventKind::Press), now);
        assert!(input.frame(now).movement.x > 0.9);
    }

    #[test]
    fn actions_are_delivered_once() {
        let mut input = Input::new(false);
        let now = Instant::now();
        input.handle(&key(KeyCode::Char('f'), KeyEventKind::Press), now);
        assert!(input.frame(now).pressed(Action::Throw));
        assert!(!input.frame(now).pressed(Action::Throw));
    }
}
