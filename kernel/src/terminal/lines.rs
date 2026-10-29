//! A Terminal's ring of lines, its cursor and colour, and writing to them.

use crate::drivers::vga::{Cell, ColorCode, WIDTH};

use super::{BLANK_LINE, CAPACITY, to_vga_byte};

/// A Terminal's contents, cursor and colour, kept apart from the VGA buffer it may be shown on.
pub struct Terminal {
    /// A ring of the last [`CAPACITY`] lines, oldest at `oldest`, newest (the cursor's) at `newest`.
    pub(super) lines: [[Cell; WIDTH]; CAPACITY],
    /// Index in `lines` of the oldest line kept. Stored rather than derived from the line
    /// count, so the cursor may later move back to an earlier line.
    pub(super) oldest: usize,
    /// Index in `lines` of the line the cursor is on.
    pub(super) newest: usize,
    /// Colours given to the characters printed from now on.
    pub(super) color: ColorCode,
    pub(super) col: usize,
    /// The last character filled a line, so the cursor already moved to the next one;
    /// a `\n` right after it must not move it again.
    wrapped: bool,
    /// Per line of `lines`: it continues the previous one because that filled all
    /// columns, not because of `\n`, so Backspace may cross back onto it.
    continued: [bool; CAPACITY],
    /// How many lines the view is scrolled up from the newest one (0: the bottom). At most
    /// `max_view()`; the VGA buffer shows the lines that far back, and the cursor is hidden
    /// whenever this isn't 0.
    pub(super) view: usize,
}

impl Terminal {
    pub const fn new() -> Self {
        Self {
            lines: [BLANK_LINE; CAPACITY],
            oldest: 0,
            newest: 0,
            color: ColorCode::DEFAULT,
            col: 0,
            wrapped: false,
            continued: [false; CAPACITY],
            view: 0,
        }
    }

    /// Sets the colours of everything printed from now on.
    pub fn set_color(&mut self, color: ColorCode) {
        self.color = color;
    }

    /// Writes `s` at the cursor, wrapping at the end of a line; `\n` starts a new line.
    pub fn print(&mut self, s: &str) {
        for c in s.chars() {
            self.write_byte(if c == '\n' { b'\n' } else { to_vga_byte(c) });
        }
    }

    pub(super) fn write_byte(&mut self, byte: u8) {
        let wrapped = core::mem::replace(&mut self.wrapped, false);
        if byte == b'\n' {
            if wrapped {
                // The cursor already moved on; this `\n` only ends the full line for good.
                self.continued[self.newest] = false;
            } else {
                self.new_line(false);
            }
            return;
        }
        self.lines[self.newest][self.col] = Cell {
            byte,
            color: self.color,
        };
        self.col += 1;
        if self.col == WIDTH {
            self.new_line(true);
            self.wrapped = true;
        }
    }

    /// A line of spaces in the current colour.
    fn blank_line(&self) -> [Cell; WIDTH] {
        [Cell {
            byte: b' ',
            color: self.color,
        }; WIDTH]
    }

    /// Moves to the start of a new line, blank in the current colour. Once `CAPACITY`
    /// lines are kept, the new line takes the place of the oldest, which is dropped.
    /// `continued` says the previous line filled all columns rather than ending with `\n`.
    fn new_line(&mut self, continued: bool) {
        self.newest = (self.newest + 1) % CAPACITY;
        if self.newest == self.oldest {
            self.oldest = (self.oldest + 1) % CAPACITY;
        }
        self.col = 0;
        self.lines[self.newest] = self.blank_line();
        self.continued[self.newest] = continued;
        if self.view > 0 {
            // Keep the same lines in view; old ones may have dropped out of the ring.
            self.view = (self.view + 1).min(self.max_view());
        }
    }

    /// Erases the character before the cursor. It may cross an automatic wrap back onto
    /// the full line above, never a line ended by `\n`; there it does nothing.
    pub fn backspace(&mut self) {
        if self.col == 0 {
            // Never move above the oldest line kept.
            if !self.continued[self.newest] || self.newest == self.oldest {
                return;
            }
            self.continued[self.newest] = false;
            self.newest = (self.newest + CAPACITY - 1) % CAPACITY;
            self.col = WIDTH;
        }
        self.wrapped = false;
        self.col -= 1;
        self.lines[self.newest][self.col] = Cell {
            byte: b' ',
            color: self.color,
        };
    }

    /// Blanks the Terminal in its current colour and puts the cursor and the view back
    /// at the top; the Scrollback is emptied too.
    pub fn clear(&mut self) {
        self.oldest = 0;
        self.newest = 0;
        self.col = 0;
        self.wrapped = false;
        self.view = 0;
        self.lines[0] = self.blank_line();
    }

    /// Writes `text` on the cursor's line from column `from_col`, blanks the rest of the
    /// line and puts the cursor `cursor` characters into `text`. The text must end before
    /// the last column, so nothing wraps; the view returns to the bottom.
    pub fn rewrite_input(&mut self, from_col: usize, text: &str, cursor: usize) {
        self.view = 0;
        self.wrapped = false;
        let mut text = text.chars();
        let color = self.color;
        for cell in &mut self.lines[self.newest][from_col.min(WIDTH)..] {
            let byte = text.next().map_or(b' ', to_vga_byte);
            *cell = Cell { byte, color };
        }
        self.col = (from_col + cursor).min(WIDTH - 1);
    }
}

/// Prints `n` lines, line `i` starting with byte `i + 11` (never `\n`), for `n` up to 245.
#[cfg(test)]
pub(super) fn print_numbered_lines(terminal: &mut Terminal, n: usize) {
    for i in 0..n {
        terminal.write_byte(i as u8 + 11);
        terminal.print("\n");
    }
}

#[cfg(test)]
mod tests;
