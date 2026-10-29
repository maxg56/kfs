//! The Shell's line editor: builds a line from keys. Knows nothing about commands or Terminals.

use crate::drivers::keyboard::Key;

/// Characters a line holds at most: with the prompt, one VGA buffer row.
const LINE_MAX: usize = 75;

/// What a key did to a [`LineEditor`].
#[derive(Debug, PartialEq, Eq)]
pub enum Edit<'a> {
    /// Nothing: not an editing key, the line is full, or Backspace on an empty line.
    Ignored,
    /// A character was added or removed.
    Changed,
    /// Enter finished this line; the editor starts a new one.
    Line(&'a str),
}

/// Builds a line from keys in a fixed-size buffer. Knows nothing about commands.
pub struct LineEditor {
    bytes: [u8; LINE_MAX],
    len: usize,
}

impl LineEditor {
    pub const fn new() -> Self {
        Self {
            bytes: [0; LINE_MAX],
            len: 0,
        }
    }

    /// Applies `key`: a printable ASCII character is appended if there is room,
    /// Backspace removes the last one, Enter returns the line.
    pub fn key(&mut self, key: Key) -> Edit<'_> {
        match key {
            Key::Char(c @ ' '..='~') if self.len < LINE_MAX => {
                self.bytes[self.len] = c as u8;
                self.len += 1;
            }
            Key::Backspace if self.len > 0 => self.len -= 1,
            Key::Enter => {
                let len = core::mem::take(&mut self.len);
                return Edit::Line(ascii(&self.bytes[..len]));
            }
            _ => return Edit::Ignored,
        }
        Edit::Changed
    }

    /// The line typed so far.
    pub fn as_str(&self) -> &str {
        ascii(&self.bytes[..self.len])
    }
}

/// `bytes` as text: a [`LineEditor`] only ever stores printable ASCII.
fn ascii(bytes: &[u8]) -> &str {
    core::str::from_utf8(bytes).unwrap_or_default()
}

#[cfg(test)]
fn type_keys(editor: &mut LineEditor, text: &str) {
    for c in text.chars() {
        assert_eq!(editor.key(Key::Char(c)), Edit::Changed);
    }
}

#[test_case]
fn the_line_editor_returns_the_typed_line_on_enter_then_starts_over() {
    let mut editor = LineEditor::new();
    type_keys(&mut editor, "help me");
    assert_eq!(editor.key(Key::Enter), Edit::Line("help me"));
    assert_eq!(editor.key(Key::Enter), Edit::Line(""));
}

#[test_case]
fn backspace_removes_the_last_character_but_never_past_the_start() {
    let mut editor = LineEditor::new();
    type_keys(&mut editor, "ab");
    assert_eq!(editor.key(Key::Backspace), Edit::Changed);
    assert_eq!(editor.key(Key::Backspace), Edit::Changed);
    assert_eq!(editor.key(Key::Backspace), Edit::Ignored);
    type_keys(&mut editor, "c");
    assert_eq!(editor.key(Key::Enter), Edit::Line("c"));
}

#[test_case]
fn input_past_the_buffer_is_ignored() {
    let mut editor = LineEditor::new();
    for _ in 0..LINE_MAX {
        type_keys(&mut editor, "x");
    }
    assert_eq!(editor.key(Key::Char('y')), Edit::Ignored);
    assert_eq!(editor.key(Key::Backspace), Edit::Changed);
    type_keys(&mut editor, "z");
    let Edit::Line(line) = editor.key(Key::Enter) else {
        panic!("Enter gave no line");
    };
    assert_eq!(line.len(), LINE_MAX);
    assert!(line.ends_with("xz"));
}

#[test_case]
fn non_editing_keys_and_non_ascii_characters_are_ignored() {
    let mut editor = LineEditor::new();
    for key in [
        Key::PageUp,
        Key::PageDown,
        Key::Function(1),
        Key::Char('é'),
        Key::Char('\t'),
    ] {
        assert_eq!(editor.key(key), Edit::Ignored);
    }
    assert_eq!(editor.key(Key::Enter), Edit::Line(""));
}
