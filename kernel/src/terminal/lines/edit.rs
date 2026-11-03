//! Erasing and rewriting what a Terminal's cursor line holds.

use crate::drivers::vga::{Cell, WIDTH};

use super::Terminal;
use crate::terminal::{CAPACITY, to_vga_byte};

impl Terminal {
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
