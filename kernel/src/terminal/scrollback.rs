//! A Terminal's view over its Scrollback, the keys echoed onto it, and showing that view
//! on the VGA buffer.

use crate::drivers::keyboard::Key;
use crate::drivers::vga::{self, HEIGHT};

use super::lines::Terminal;
use super::{BLANK_LINE, CAPACITY, to_vga_byte};

/// Lines PgUp and PgDn move the view by: one screen minus a line of overlap.
const PAGE: usize = HEIGHT - 1;

impl Terminal {
    /// How far the view can scroll up: the kept lines above the ones that fill the VGA buffer.
    pub(super) fn max_view(&self) -> usize {
        self.kept().saturating_sub(HEIGHT)
    }

    /// Scrolls the view up by a page, to the oldest line kept at most.
    pub fn page_up(&mut self) {
        self.view = (self.view + PAGE).min(self.max_view());
    }

    /// Scrolls the view down by a page, to the newest line at most.
    pub fn page_down(&mut self) {
        self.view = self.view.saturating_sub(PAGE);
    }

    /// How many lines are kept, the cursor's included.
    fn kept(&self) -> usize {
        (self.newest + CAPACITY - self.oldest) % CAPACITY + 1
    }

    /// Index in `lines` of the line on `row` of the VGA buffer: the bottom `HEIGHT`
    /// lines kept (`view` lines further back if scrolled), or all of them from the top
    /// while there are fewer.
    fn line_index(&self, row: usize) -> usize {
        let top = if self.kept() > HEIGHT {
            self.newest + CAPACITY - (HEIGHT - 1) - self.view
        } else {
            self.oldest
        };
        (top + row) % CAPACITY
    }

    /// Where the next character will be written, as (row, column) of the VGA buffer.
    pub fn cursor(&self) -> (usize, usize) {
        (self.kept().min(HEIGHT) - 1, self.col)
    }

    /// Reacts to a key as typing would: characters and Enter print, Backspace erases,
    /// PgUp and PgDn scroll the view. Other keys do nothing.
    pub fn echo(&mut self, key: Key) {
        // Typing first returns the view to the bottom.
        match key {
            Key::Char(c) => {
                self.view = 0;
                self.write_byte(to_vga_byte(c));
            }
            Key::Enter => {
                self.view = 0;
                self.write_byte(b'\n');
            }
            Key::Backspace => {
                self.view = 0;
                self.backspace();
            }
            Key::PageUp => self.page_up(),
            Key::PageDown => self.page_down(),
            _ => {}
        }
    }

    /// Draws the Terminal's view onto the VGA buffer and puts the hardware cursor at its
    /// cursor, or hides it while the view has scrolled the cursor's line off.
    pub(super) fn show(&self) {
        let kept = self.kept().min(HEIGHT);
        for row in 0..HEIGHT {
            let line = if row < kept {
                &self.lines[self.line_index(row)]
            } else {
                &BLANK_LINE
            };
            vga::write_at(row, 0, line);
        }
        let (row, col) = self.cursor();
        vga::move_cursor(row, col);
        vga::set_cursor_visible(self.view == 0);
    }
}

#[cfg(test)]
impl Terminal {
    /// How many lines are kept, the cursor's included.
    pub(super) fn kept_lines(&self) -> usize {
        self.kept()
    }

    /// The first byte of the `n`th kept line, counting from the oldest.
    pub(super) fn kept_line_start(&self, n: usize) -> u8 {
        self.lines[(self.oldest + n) % CAPACITY][0].byte
    }

    pub(super) fn char_at(&self, row: usize, col: usize) -> u8 {
        self.lines[self.line_index(row)][col].byte
    }

    pub(super) fn color_at(&self, row: usize, col: usize) -> vga::ColorCode {
        self.lines[self.line_index(row)][col].color
    }
}

#[cfg(test)]
mod tests;
