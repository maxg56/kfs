//! The Shell's line editor: builds a line from keys and keeps the Command history.
//! Knows nothing about commands or Terminals.

use crate::drivers::keyboard::Key;

/// Characters a line holds at most: with the 5-column prompt, 79 columns, so the cursor
/// stays on the input row even after a full line.
pub const LINE_MAX: usize = 74;

/// Lines a [`History`] keeps.
const HISTORY: usize = 8;

/// What a key did to a [`LineEditor`].
#[derive(Debug, PartialEq, Eq)]
pub enum Edit<'a> {
    /// Nothing: not an editing key, the line is full, or the cursor can't move that way.
    Ignored,
    /// The line or the cursor changed.
    Changed,
    /// Enter finished this line; the editor starts a new one.
    Line(&'a str),
}

/// Printable ASCII in a fixed-size buffer.
#[derive(Clone, Copy)]
struct Line {
    bytes: [u8; LINE_MAX],
    len: usize,
}

impl Line {
    const EMPTY: Self = Self {
        bytes: [0; LINE_MAX],
        len: 0,
    };

    fn as_str(&self) -> &str {
        ascii(&self.bytes[..self.len])
    }

    /// Replaces the contents with `text`, cut to [`LINE_MAX`].
    fn set(&mut self, text: &str) {
        self.len = text.len().min(LINE_MAX);
        self.bytes[..self.len].copy_from_slice(&text.as_bytes()[..self.len]);
    }
}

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

/// The Command history: a ring of the last [`HISTORY`] lines run, and where Up and Down
/// have got to in it.
pub struct History {
    lines: [Line; HISTORY],
    /// Index in `lines` of the newest line.
    newest: usize,
    /// How many lines are kept, at most [`HISTORY`].
    count: usize,
    /// How many lines back the recalled one is; 0 for the draft.
    back: usize,
    /// The line being typed when Up first recalled one.
    draft: Line,
}

impl History {
    pub const fn new() -> Self {
        Self {
            lines: [Line::EMPTY; HISTORY],
            newest: 0,
            count: 0,
            back: 0,
            draft: Line::EMPTY,
        }
    }

    /// Adds a line just run, unless it is empty or the same as the newest; the oldest
    /// goes once [`HISTORY`] are kept. Up starts from the newest again.
    pub fn push(&mut self, line: &str) {
        self.back = 0;
        if line.trim().is_empty() || (self.count > 0 && self.lines[self.newest].as_str() == line) {
            return;
        }
        self.newest = (self.newest + 1) % HISTORY;
        self.lines[self.newest].set(line);
        self.count = (self.count + 1).min(HISTORY);
    }

    /// Up: the line before the one recalled, or `None` at the oldest. The first Up keeps
    /// `current` as the draft.
    pub fn older(&mut self, current: &str) -> Option<&str> {
        if self.back == self.count {
            return None;
        }
        if self.back == 0 {
            self.draft.set(current);
        }
        self.back += 1;
        Some(self.recalled())
    }

    /// Down: the line after the one recalled, the draft past the newest, or `None`
    /// on the draft.
    pub fn newer(&mut self) -> Option<&str> {
        self.back = self.back.checked_sub(1)?;
        Some(self.recalled())
    }

    fn recalled(&self) -> &str {
        match self.back {
            0 => self.draft.as_str(),
            back => self.lines[(self.newest + HISTORY + 1 - back) % HISTORY].as_str(),
        }
    }
}

/// `bytes` as text: a [`Line`] only ever stores printable ASCII.
fn ascii(bytes: &[u8]) -> &str {
    core::str::from_utf8(bytes).unwrap_or_default()
}

#[cfg(test)]
mod tests;
