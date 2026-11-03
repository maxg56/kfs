use crate::drivers::keyboard::Key;
use crate::drivers::vga::{self, HEIGHT};

use super::lines::Terminal;
use super::{BLANK_LINE, CAPACITY, to_vga_byte};

/// Lines PgUp and PgDn move the view by: one screen minus a line of overlap.
const PAGE: usize = HEIGHT - 1;

impl Terminal {
    pub(super) fn max_view(&self) -> usize {
        self.kept().saturating_sub(HEIGHT)
    }

    pub fn page_up(&mut self) {
        self.view = (self.view + PAGE).min(self.max_view());
    }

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

    pub fn cursor(&self) -> (usize, usize) {
        (self.kept().min(HEIGHT) - 1, self.col)
    }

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
    pub(super) fn kept_lines(&self) -> usize {
        self.kept()
    }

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
