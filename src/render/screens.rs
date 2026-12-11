//! Full-screen and overlay menus: the title, pause, perk choice and death.

use crate::color::{ASH, BLACK, BLOOD, BONE, DIM, GORE, Rgb, rgb};
use crate::game::Game;
use crate::term::screen::Screen;

use super::group;

const TITLE: [&str; 5] = [
    "████▄  ██████  ▄██▄  ████▄     ▄█████ ██████ ██ ██     ██    ",
    "██  ██ ██     ██  ██ ██  ██    ██       ██   ██ ██     ██    ",
    "██  ██ █████  ██████ ██  ██    ▀████▄   ██   ██ ██     ██    ",
    "██  ██ ██     ██  ██ ██  ██        ██   ██   ██ ██     ██    ",
    "████▀  ██████ ██  ██ ████▀     █████▀   ██   ██ ██████ ██████",
];

/// Draws the title screen.
pub fn title(screen: &mut Screen, game: &mut Game, muted: bool) {
    let w = screen.width();
    let h = screen.height();
    let top = (h / 2 - 9).max(1);
    let width = TITLE[0].chars().count() as i32;
    let left = (w - width) / 2;
    let clock = game.clock;
    for (row, line) in TITLE.iter().enumerate() {
        for (col, ch) in line.chars().enumerate() {
            if ch == ' ' {
                continue;
            }
            let flicker = ((clock * 13.0 + col as f32 * 0.7).sin() * 0.5 + 0.5) * 0.15;
            let t = row as f32 / 4.0;
            let c = BONE.lerp(BLOOD, t * 0.9 + flicker);
            screen.put(left + col as i32, top + row as i32, ch, c);
        }
    }
    // Blood running from the letters, each column at its own pace.
    for col in 0..width {
        let seed = (col as u32).wrapping_mul(2_654_435_761) >> 16;
        if !seed.is_multiple_of(3) {
            continue;
        }
        let ch = TITLE[4].chars().nth(col as usize).unwrap_or(' ');
        if ch == ' ' {
            continue;
        }
        let speed = 0.6 + (seed % 7) as f32 * 0.15;
        let length = ((clock * speed + (seed % 13) as f32) % 9.0) as i32;
        for d in 0..length {
            let fade = 1.0 - d as f32 / 9.0;
            let glyph = if d == length - 1 { '•' } else { '│' };
            screen.put(
                left + col,
                top + 5 + d,
                glyph,
                BLOOD.lerp(GORE, 1.0 - fade).scale(fade + 0.2),
            );
        }
    }
    let mut y = top + 15;
    screen.text_centered(y, "time only moves when you do", ASH);
    y += 2;
    let blink = (clock * 2.5).sin() > -0.3;
    screen.text_centered(y, "[ enter ]  descend", if blink { BONE } else { DIM });
    y += 2;
    let controls = [
        "wasd move · arrows / ijkl attack · mouse aims, click fires",
        "space dash · f throw · e grab · p pause · m mute · q quit",
    ];
    for line in controls {
        screen.text_centered(y, line, DIM.lerp(ASH, 0.5));
        y += 1;
    }
    if game.record.runs > 0 {
        y += 1;
        let best = format!(
            "deepest {} · best {} · {} descents",
            game.record.best_depth,
            group(game.record.best_score),
            game.record.runs
        );
        screen.text_centered(y, &best, GORE.lerp(BLOOD, 0.5));
    }
    if muted {
        screen.text(w - 7, h - 1, "muted", DIM);
    }
}

/// Draws a boxed black panel.
fn panel(screen: &mut Screen, x: i32, y: i32, w: i32, h: i32, edge: Rgb) {
    screen.fill(x, y, w, h, BLACK);
    for xx in x..x + w {
        screen.put(xx, y, '─', edge);
        screen.put(xx, y + h - 1, '─', edge);
    }
    for yy in y..y + h {
        screen.put(x, yy, '│', edge);
        screen.put(x + w - 1, yy, '│', edge);
    }
    screen.put(x, y, '┌', edge);
    screen.put(x + w - 1, y, '┐', edge);
    screen.put(x, y + h - 1, '└', edge);
    screen.put(x + w - 1, y + h - 1, '┘', edge);
}

/// Draws the pause overlay.
pub fn paused(screen: &mut Screen, muted: bool) {
    let (w, h) = (screen.width(), screen.height());
    let (pw, ph) = (44, 11);
    let (x, y) = ((w - pw) / 2, (h - ph) / 2);
    panel(screen, x, y, pw, ph, GORE);
    screen.text_centered(y + 2, "S T I L L", BLOOD);
    screen.text_centered(y + 4, "p / enter   resume", BONE);
    screen.text_centered(y + 5, "q           abandon the run", ASH);
    let sound = if muted {
        "m           sound: off"
    } else {
        "m           sound: on "
    };
    screen.text_centered(y + 6, sound, ASH);
    screen.text_centered(y + 8, "nothing moves while you wait", DIM);
}

/// Draws the perk cards.
pub fn perks(screen: &mut Screen, game: &Game) {
    let (w, h) = (screen.width(), screen.height());
    let n = game.offer.len() as i32;
    if n == 0 {
        return;
    }
    let card_w = ((w - 4) / n).min(26);
    let card_h = 8;
    let total = card_w * n;
    let left = (w - total) / 2;
    let top = (h - card_h) / 2;
    screen.fill(0, top - 4, w, card_h + 8, BLACK);
    screen.text_centered(top - 3, "Y O U   G O   D O W N", BLOOD);
    screen.text_centered(top - 2, "take something from the dark", ASH);
    for (i, perk) in game.offer.iter().enumerate() {
        let x = left + i as i32 * card_w;
        let chosen = i == game.cursor;
        let edge = if chosen { BLOOD } else { DIM };
        panel(screen, x + 1, top, card_w - 2, card_h, edge);
        let inner = card_w - 6;
        screen.text(
            x + 3,
            top + 1,
            &format!("{}", i + 1),
            if chosen { BONE } else { ASH },
        );
        screen.put(x + card_w - 4, top + 1, perk.icon(), perk.color());
        screen.text(x + 3, top + 2, perk.name(), if chosen { BONE } else { ASH });
        let level = game.perks.level(*perk);
        let mut pips = String::new();
        for l in 0..perk.max_level() {
            pips.push(if l < level { '■' } else { '□' });
        }
        screen.text(x + 3, top + 3, &pips, perk.color());
        for (k, line) in wrap(perk.blurb(), inner.max(8) as usize)
            .iter()
            .take(3)
            .enumerate()
        {
            screen.text(x + 3, top + 4 + k as i32, line, rgb(170, 160, 155));
        }
    }
    screen.text_centered(
        top + card_h + 1,
        "1 2 3 or ← → and enter",
        DIM.lerp(ASH, 0.5),
    );
}

/// Draws the death screen.
pub fn dead(screen: &mut Screen, game: &Game) {
    let (w, h) = (screen.width(), screen.height());
    let (pw, ph) = (50.min(w - 2), 14);
    let (x, y) = ((w - pw) / 2, (h - ph) / 2);
    panel(screen, x, y, pw, ph, BLOOD);
    screen.text_centered(y + 2, "Y O U   W E N T   S T I L L", BLOOD);
    screen.text_centered(y + 3, game.cause, ASH);
    let lines = [
        format!("depth  {}", game.depth),
        format!("kills  {}", game.kills),
        format!("score  {}", group(game.score)),
        format!("best   {}", group(game.record.best_score)),
    ];
    for (i, line) in lines.iter().enumerate() {
        screen.text_centered(y + 5 + i as i32, line, BONE);
    }
    if game.new_record && (game.clock * 3.0).sin() > 0.0 {
        screen.text_centered(y + 10, "a new record in blood", BLOOD);
    }
    screen.text_centered(y + 12, "r rise again · q leave", ASH);
}

/// Splits text into lines no wider than `width`.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_on_words() {
        assert_eq!(
            wrap("the quick brown fox", 9),
            vec!["the quick", "brown fox"]
        );
    }

    #[test]
    fn title_rows_match() {
        let len = TITLE[0].chars().count();
        assert!(TITLE.iter().all(|l| l.chars().count() == len));
    }
}
