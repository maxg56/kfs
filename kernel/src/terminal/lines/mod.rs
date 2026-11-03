use crate::drivers::vga::{Cell, ColorCode, WIDTH};

use super::{BLANK_LINE, CAPACITY, to_vga_byte};

mod edit;

/// One Terminal: a ring of the last `CAPACITY` lines of cells, the cursor, the colours printed with and the scrolled view.
pub struct Terminal {
    /// The ring of lines; `oldest` and `newest` say which are in use.
    pub(super) lines: [[Cell; WIDTH]; CAPACITY],
    /// Index in `lines` of the oldest line kept. Stored rather than derived from the line
    /// count, so the cursor may later move back to an earlier line.
    pub(super) oldest: usize,
    /// Index in `lines` of the line the cursor is on, the newest one.
    pub(super) newest: usize,
    /// Colours of the characters printed next.
    pub(super) color: ColorCode,
    /// Cursor column on the newest line, in `0..WIDTH`.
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
    /// An empty Terminal in the default colours; `const` so it can live in a `static`.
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

    /// Sets the colours of what is printed next; characters already printed keep theirs.
    pub fn set_color(&mut self, color: ColorCode) {
        self.color = color;
    }

    /// Prints `s` at the cursor, wrapping at the last column and starting a line on `\n`; anything outside printable ASCII shows as a placeholder.
    ///
    /// This changes the lines kept, not the VGA buffer: [`Self::show`] draws them.
    pub fn print(&mut self, s: &str) {
        for c in s.chars() {
            self.write_byte(if c == '\n' { b'\n' } else { to_vga_byte(c) });
        }
    }

    /// Prints one already-converted VGA `byte` at the cursor; `b'\n'` ends the line instead.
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

    fn blank_line(&self) -> [Cell; WIDTH] {
        [Cell {
            byte: b' ',
            color: self.color,
        }; WIDTH]
    }

    /// Once `CAPACITY` lines are kept, the new line takes the place of the oldest, which is dropped.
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

    /// Drops every line and puts the cursor back at the top left, scrolled to the bottom.
    ///
    /// This changes the lines kept, not the VGA buffer: [`Self::show`] draws them.
    pub fn clear(&mut self) {
        self.oldest = 0;
        self.newest = 0;
        self.col = 0;
        self.wrapped = false;
        self.view = 0;
        self.lines[0] = self.blank_line();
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
