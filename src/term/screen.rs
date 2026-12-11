//! A double-buffered grid of colored cells. Each frame is drawn into the
//! back buffer and only the cells that changed are sent to the terminal.

use std::io::{self, Write};

use crossterm::Command;
use crossterm::cursor::MoveTo;
use crossterm::style::{Color, ResetColor, SetBackgroundColor, SetForegroundColor};
use crossterm::terminal::{BeginSynchronizedUpdate, Clear, ClearType, EndSynchronizedUpdate};

use crate::color::{Rgb, to_ansi256};

type Rgb8 = (u8, u8, u8);

/// One terminal cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub fg: (u8, u8, u8),
    pub bg: (u8, u8, u8),
}

impl Cell {
    const BLANK: Self = Self {
        ch: ' ',
        fg: (0, 0, 0),
        bg: (0, 0, 0),
    };
}

/// The frame being drawn and the frame last shown.
pub struct Screen {
    width: u16,
    height: u16,
    cells: Vec<Cell>,
    shown: Vec<Cell>,
    redraw: bool,
    truecolor: bool,
    out: String,
}

impl Screen {
    pub fn new(truecolor: bool) -> Self {
        Self {
            width: 0,
            height: 0,
            cells: Vec::new(),
            shown: Vec::new(),
            redraw: true,
            truecolor,
            out: String::new(),
        }
    }

    /// Width in cells.
    pub const fn width(&self) -> i32 {
        self.width as i32
    }

    /// Height in cells.
    pub const fn height(&self) -> i32 {
        self.height as i32
    }

    /// Matches the terminal size; a change forces a full redraw.
    pub fn resize(&mut self, width: u16, height: u16) {
        if width != self.width || height != self.height {
            self.width = width;
            self.height = height;
            let len = usize::from(width) * usize::from(height);
            self.cells = vec![Cell::BLANK; len];
            self.shown = vec![Cell::BLANK; len];
            self.redraw = true;
        }
    }

    /// Forces every cell to be sent on the next present.
    pub fn invalidate(&mut self) {
        self.redraw = true;
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.width() || y >= self.height() {
            None
        } else {
            Some(y as usize * usize::from(self.width) + x as usize)
        }
    }

    /// Blanks every cell to `bg`.
    pub fn clear(&mut self, bg: Rgb) {
        let bg = bg.to_u8();
        self.cells.fill(Cell {
            ch: ' ',
            fg: bg,
            bg,
        });
    }

    /// Sets a whole cell.
    pub fn set(&mut self, x: i32, y: i32, ch: char, fg: Rgb, bg: Rgb) {
        if let Some(i) = self.index(x, y) {
            self.cells[i] = Cell {
                ch,
                fg: fg.to_u8(),
                bg: bg.to_u8(),
            };
        }
    }

    /// Sets the glyph and its color, keeping the background.
    pub fn put(&mut self, x: i32, y: i32, ch: char, fg: Rgb) {
        if let Some(i) = self.index(x, y) {
            self.cells[i].ch = ch;
            self.cells[i].fg = fg.to_u8();
        }
    }

    /// The background color of a cell.
    pub fn bg(&self, x: i32, y: i32) -> Rgb {
        self.index(x, y)
            .map_or(Rgb::default(), |i| Rgb::from_u8(self.cells[i].bg))
    }

    /// Writes text starting at `x`; returns the column after it.
    pub fn text(&mut self, x: i32, y: i32, text: &str, fg: Rgb) -> i32 {
        let mut cx = x;
        for ch in text.chars() {
            self.put(cx, y, ch, fg);
            cx += 1;
        }
        cx
    }

    /// Writes text centered on the screen's width.
    pub fn text_centered(&mut self, y: i32, text: &str, fg: Rgb) {
        let x = (self.width() - text.chars().count() as i32) / 2;
        self.text(x, y, text, fg);
    }

    /// Fills a rectangle with a background color and blanks.
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, bg: Rgb) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, ' ', bg, bg);
            }
        }
    }

    /// Runs `grade` over every foreground and background color, for screen-wide
    /// effects such as the frozen-time tint.
    pub fn grade(&mut self, grade: impl Fn(i32, i32, Rgb) -> Rgb) {
        let w = i32::from(self.width.max(1));
        for (i, cell) in self.cells.iter_mut().enumerate() {
            let (x, y) = (i as i32 % w, i as i32 / w);
            cell.fg = grade(x, y, Rgb::from_u8(cell.fg)).to_u8();
            cell.bg = grade(x, y, Rgb::from_u8(cell.bg)).to_u8();
        }
    }

    /// Sends the changed cells to the terminal in one write.
    pub fn present(&mut self, out: &mut impl Write) -> io::Result<()> {
        self.out.clear();
        push(&mut self.out, BeginSynchronizedUpdate);
        if self.redraw {
            push(&mut self.out, ResetColor);
            push(&mut self.out, Clear(ClearType::All));
        }
        let mut cursor: Option<(u16, u16)> = None;
        let mut colors: Option<(Rgb8, Rgb8)> = None;
        let w = usize::from(self.width);
        for (i, cell) in self.cells.iter().enumerate() {
            if !self.redraw && self.shown[i] == *cell {
                continue;
            }
            let (x, y) = ((i % w) as u16, (i / w) as u16);
            if cursor != Some((x, y)) {
                push(&mut self.out, MoveTo(x, y));
            }
            let wanted = (cell.fg, cell.bg);
            if colors != Some(wanted) {
                push(
                    &mut self.out,
                    SetForegroundColor(term_color(self.truecolor, cell.fg)),
                );
                push(
                    &mut self.out,
                    SetBackgroundColor(term_color(self.truecolor, cell.bg)),
                );
                colors = Some(wanted);
            }
            self.out.push(cell.ch);
            cursor = Some((x + 1, y));
        }
        push(&mut self.out, ResetColor);
        push(&mut self.out, EndSynchronizedUpdate);
        out.write_all(self.out.as_bytes())?;
        out.flush()?;
        self.shown.copy_from_slice(&self.cells);
        self.redraw = false;
        Ok(())
    }
}

fn term_color(truecolor: bool, (r, g, b): (u8, u8, u8)) -> Color {
    {
        if truecolor {
            Color::Rgb { r, g, b }
        } else {
            Color::AnsiValue(to_ansi256((r, g, b)))
        }
    }
}

/// Appends a terminal command's escape sequence to the frame text.
fn push(out: &mut String, command: impl Command) {
    // Writing into a String cannot fail.
    let _ = command.write_ansi(out);
}

/// Whether the terminal claims 24-bit color.
pub fn detect_truecolor() -> bool {
    let colorterm = std::env::var("COLORTERM").unwrap_or_default();
    if colorterm.contains("truecolor") || colorterm.contains("24bit") {
        return true;
    }
    let program = std::env::var("TERM_PROGRAM").unwrap_or_default();
    // Apple Terminal reports nothing and only shows 256 colors.
    !program.is_empty() && program != "Apple_Terminal"
}

/// The screen's glyphs as text, for tests.
#[cfg(test)]
fn debug_dump(screen: &Screen) -> String {
    let mut s = String::new();
    for y in 0..screen.height() {
        for x in 0..screen.width() {
            if let Some(i) = screen.index(x, y) {
                s.push(screen.cells[i].ch);
            }
        }
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::BONE;

    #[test]
    fn second_present_sends_only_changes() {
        let mut screen = Screen::new(true);
        screen.resize(10, 3);
        screen.text(0, 0, "hello", BONE);
        let mut first = Vec::new();
        screen.present(&mut first).unwrap();
        let mut second = Vec::new();
        screen.present(&mut second).unwrap();
        assert!(second.len() < first.len());
        assert!(!String::from_utf8_lossy(&second).contains("hello"));
    }

    #[test]
    fn out_of_bounds_writes_are_ignored() {
        let mut screen = Screen::new(false);
        screen.resize(4, 2);
        screen.set(-1, 0, 'x', BONE, BONE);
        screen.set(4, 1, 'x', BONE, BONE);
        assert_eq!(debug_dump(&screen), "    \n    \n");
    }
}
