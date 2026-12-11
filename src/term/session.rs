//! Owns the terminal while the game runs: raw mode, the alternate screen, a
//! hidden cursor, mouse reporting and key-release reporting where the
//! terminal supports it. Everything is put back on drop and on panic.

use std::io::{self, Write};

use crossterm::cursor::{Hide, Show};
use crossterm::event::{
    DisableFocusChange, DisableMouseCapture, EnableFocusChange, EnableMouseCapture,
    KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use crossterm::terminal::{
    DisableLineWrap, EnableLineWrap, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode,
    enable_raw_mode, supports_keyboard_enhancement,
};
use crossterm::{execute, queue};

/// The fullscreen terminal session.
pub struct Session {
    key_releases: bool,
    active: bool,
}

impl Session {
    /// Takes over the terminal.
    pub fn enter() -> io::Result<Self> {
        install_panic_hook();
        enable_raw_mode()?;
        let mut out = io::stdout();
        execute!(
            out,
            EnterAlternateScreen,
            DisableLineWrap,
            Hide,
            EnableMouseCapture,
            EnableFocusChange
        )?;
        let key_releases = supports_keyboard_enhancement().unwrap_or(false);
        if key_releases {
            queue!(
                out,
                PushKeyboardEnhancementFlags(
                    KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
                        | KeyboardEnhancementFlags::REPORT_EVENT_TYPES
                        // Without this, letters and space send no release events.
                        | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES
                )
            )?;
            out.flush()?;
        }
        Ok(Self {
            key_releases,
            active: true,
        })
    }

    /// Whether the terminal reports key releases, so held keys are exact.
    pub const fn key_releases(&self) -> bool {
        self.key_releases
    }

    /// Gives the terminal back.
    pub fn leave(&mut self) {
        if self.active {
            restore(self.key_releases);
            self.active = false;
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.leave();
    }
}

/// Puts the terminal back the way the shell expects it. Errors are ignored on
/// purpose: this also runs while unwinding, when nothing better can be done.
fn restore(key_releases: bool) {
    let mut out = io::stdout();
    if key_releases {
        let _ = queue!(out, PopKeyboardEnhancementFlags);
    }
    let _ = execute!(
        out,
        DisableFocusChange,
        DisableMouseCapture,
        Show,
        EnableLineWrap,
        LeaveAlternateScreen
    );
    let _ = disable_raw_mode();
}

/// Makes a panic restore the terminal before printing its message.
fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore(true);
        previous(info);
    }));
}
