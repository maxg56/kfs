use crate::drivers::keyboard::Key;
use crate::drivers::vga::{self, HEIGHT};

use super::lines::Terminal;
use super::{BLANK_LINE, CAPACITY, to_vga_byte};

/// Lines PgUp and PgDn move the view by: one screen minus a line of overlap.
const PAGE: usize = HEIGHT - 1;

impl Terminal {
    /// The farthest `view` can go: the lines kept beyond one screen.
    pub(super) fn max_view(&self) -> usize {
        self.kept().saturating_sub(HEIGHT)
    }

    /// Scrolls the view back by one page, stopping at the oldest line kept.
    pub fn page_up(&mut self) {
        self.view = (self.view + PAGE).min(self.max_view());
    }

    /// Scrolls the view forward by one page, stopping at the bottom.
    pub fn page_down(&mut self) {
        self.view = self.view.saturating_sub(PAGE);
    }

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

    /// The cursor's `(row, col)` on the VGA buffer, `row` being at most the last row.
    pub fn cursor(&self) -> (usize, usize) {
        (self.kept().min(HEIGHT) - 1, self.col)
    }

    /// Applies a key to the Terminal as typed input: characters, Enter and Backspace go to the bottom first and are echoed, PgUp and PgDn scroll, anything else is ignored.
    ///
    /// This changes the lines kept, not the VGA buffer: [`Self::show`] draws them.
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

    /// The hardware cursor is hidden while the view has scrolled the cursor's line off.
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
    /// Test helper: how many lines are kept.
    pub(super) fn kept_lines(&self) -> usize {
        self.kept()
    }

    /// Test helper: the first byte of the `n`th kept line, counting from the oldest.
    pub(super) fn kept_line_start(&self, n: usize) -> u8 {
        self.lines[(self.oldest + n) % CAPACITY][0].byte
    }

    /// Test helper: the byte on `row` and `col` of the VGA buffer as [`Self::show`] would draw it.
    pub(super) fn char_at(&self, row: usize, col: usize) -> u8 {
        self.lines[self.line_index(row)][col].byte
    }

    /// Test helper: the colours on `row` and `col` of the VGA buffer as [`Self::show`] would draw it.
    pub(super) fn color_at(&self, row: usize, col: usize) -> vga::ColorCode {
        self.lines[self.line_index(row)][col].color
    }
}

#[cfg(test)]
mod tests;
