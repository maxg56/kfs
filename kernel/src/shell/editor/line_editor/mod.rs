//! The [`LineEditor`]: builds a line from keys, with a cursor.

use super::line::{Line, ascii};
use super::{Edit, LINE_MAX};
use crate::drivers::keyboard::Key;

/// Builds a line from keys, with a cursor in `0..=len`. Knows nothing about commands.
pub struct LineEditor {
    line: Line,
    cursor: usize,
}

impl LineEditor {
    pub const fn new() -> Self {
        Self {
            line: Line::EMPTY,
            cursor: 0,
        }
    }

    /// Applies `key`: a printable ASCII character is inserted at the cursor if there is
    /// room, Backspace and Delete remove the character before and under it, Left, Right,
    /// Home and End move it, Enter returns the line.
    pub fn key(&mut self, key: Key) -> Edit<'_> {
        let len = self.line.len;
        match key {
            Key::Char(c @ ' '..='~') if len < LINE_MAX => {
                self.line
                    .bytes
                    .copy_within(self.cursor..len, self.cursor + 1);
                self.line.bytes[self.cursor] = c as u8;
                self.line.len += 1;
                self.cursor += 1;
            }
            Key::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                self.remove_at_cursor();
            }
            Key::Delete if self.cursor < len => self.remove_at_cursor(),
            Key::Left | Key::Home if self.cursor > 0 => {
                self.cursor = if key == Key::Home { 0 } else { self.cursor - 1 };
            }
            Key::Right | Key::End if self.cursor < len => {
                self.cursor = if key == Key::End {
                    len
                } else {
                    self.cursor + 1
                };
            }
            Key::Enter => {
                self.cursor = 0;
                let len = core::mem::take(&mut self.line.len);
                return Edit::Line(ascii(&self.line.bytes[..len]));
            }
            _ => return Edit::Ignored,
        }
        Edit::Changed
    }

    fn remove_at_cursor(&mut self) {
        let len = self.line.len;
        self.line
            .bytes
            .copy_within(self.cursor + 1..len, self.cursor);
        self.line.len -= 1;
    }

    /// Inserts `text` at the cursor, as far as it fits.
    pub fn insert(&mut self, text: &str) {
        for c in text.chars() {
            self.key(Key::Char(c));
        }
    }

    /// Replaces the whole line with `text`, the cursor at its end.
    pub fn replace(&mut self, text: &str) {
        self.line.set(text);
        self.cursor = self.line.len;
    }

    /// The line typed so far.
    pub fn as_str(&self) -> &str {
        self.line.as_str()
    }

    /// Where the next character goes, in characters from the start of the line.
    pub fn cursor(&self) -> usize {
        self.cursor
    }
}

#[cfg(test)]
mod tests;
