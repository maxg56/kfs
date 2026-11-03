use super::line::{Line, ascii};
use super::{Edit, LINE_MAX};
use crate::drivers::keyboard::Key;

/// The cursor is in `0..=len`.
pub struct LineEditor {
    line: Line,
    cursor: usize,
}

impl LineEditor {
    /// An empty line with the cursor at its start; `const` so it can live in a `static`.
    pub const fn new() -> Self {
        Self {
            line: Line::EMPTY,
            cursor: 0,
        }
    }

    /// Applies `key` to the line and says what changed.
    ///
    /// Printable ASCII is inserted at the cursor while the line is not full; Backspace and Delete
    /// remove the character before and under the cursor; Left, Right, Home and End move it; Enter
    /// empties the editor and hands back the finished line. Any other key, or a move that
    /// has nowhere to go, is [`Edit::Ignored`].
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let mut editor = LineEditor::new();
    /// editor.key(Key::Char('l'));
    /// editor.key(Key::Char('s'));
    /// assert_eq!(editor.key(Key::Enter), Edit::Line("ls"));
    /// assert_eq!(editor.as_str(), "");
    /// ```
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

    /// Types `text` at the cursor, one character at a time as [`Self::key`] would, so characters that don't fit are dropped.
    pub fn insert(&mut self, text: &str) {
        for c in text.chars() {
            self.key(Key::Char(c));
        }
    }

    /// Replaces the whole line with `text`, cut to [`LINE_MAX`] bytes, and puts the cursor after it.
    pub fn replace(&mut self, text: &str) {
        self.line.set(text);
        self.cursor = self.line.len;
    }

    /// The line typed so far.
    pub fn as_str(&self) -> &str {
        self.line.as_str()
    }

    /// The cursor's index in the line, between 0 and its length.
    pub fn cursor(&self) -> usize {
        self.cursor
    }
}

#[cfg(test)]
mod tests;
