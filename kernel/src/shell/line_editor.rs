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
    assert_eq!(editor.cursor(), 0);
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
        Key::Up,
        Key::Down,
        Key::Tab,
        Key::Function(1),
        Key::Char('é'),
        Key::Char('\t'),
    ] {
        assert_eq!(editor.key(key), Edit::Ignored);
    }
    assert_eq!(editor.key(Key::Enter), Edit::Line(""));
}

#[test_case]
fn characters_insert_and_backspace_and_delete_erase_at_the_cursor() {
    let mut editor = LineEditor::new();
    type_keys(&mut editor, "hlp");
    editor.key(Key::Left);
    editor.key(Key::Left);
    type_keys(&mut editor, "e");
    assert_eq!((editor.as_str(), editor.cursor()), ("help", 2));
    assert_eq!(editor.key(Key::Delete), Edit::Changed);
    assert_eq!((editor.as_str(), editor.cursor()), ("hep", 2));
    assert_eq!(editor.key(Key::Backspace), Edit::Changed);
    assert_eq!((editor.as_str(), editor.cursor()), ("hp", 1));
    assert_eq!(editor.key(Key::End), Edit::Changed);
    assert_eq!(editor.key(Key::Delete), Edit::Ignored);
    assert_eq!(editor.key(Key::Enter), Edit::Line("hp"));
}

#[test_case]
fn the_cursor_stops_at_both_ends_of_the_line() {
    let mut editor = LineEditor::new();
    assert_eq!(editor.key(Key::Left), Edit::Ignored);
    assert_eq!(editor.key(Key::Home), Edit::Ignored);
    type_keys(&mut editor, "ab");
    assert_eq!(editor.key(Key::Right), Edit::Ignored);
    assert_eq!(editor.key(Key::End), Edit::Ignored);
    assert_eq!(editor.key(Key::Home), Edit::Changed);
    assert_eq!(editor.cursor(), 0);
    assert_eq!(editor.key(Key::Backspace), Edit::Ignored);
    assert_eq!(editor.key(Key::Right), Edit::Changed);
    assert_eq!(editor.cursor(), 1);
}

#[test_case]
fn a_full_line_refuses_an_insertion_in_the_middle() {
    let mut editor = LineEditor::new();
    for _ in 0..LINE_MAX {
        type_keys(&mut editor, "x");
    }
    editor.key(Key::Home);
    assert_eq!(editor.key(Key::Char('y')), Edit::Ignored);
    assert!(!editor.as_str().contains('y'));
}

#[test_case]
fn replace_and_insert_put_the_cursor_after_the_new_text() {
    let mut editor = LineEditor::new();
    editor.replace("gdt 1");
    assert_eq!((editor.as_str(), editor.cursor()), ("gdt 1", 5));
    editor.key(Key::Home);
    editor.insert("x ");
    assert_eq!((editor.as_str(), editor.cursor()), ("x gdt 1", 2));
}

#[cfg(test)]
fn history_of(lines: &[&str]) -> History {
    let mut history = History::new();
    for line in lines {
        history.push(line);
    }
    history
}

#[test_case]
fn up_recalls_older_lines_and_down_newer_ones_then_the_draft() {
    let mut history = history_of(&["one", "two"]);
    assert_eq!(history.newer(), None);
    assert_eq!(history.older("dra"), Some("two"));
    assert_eq!(history.older("two"), Some("one"));
    assert_eq!(history.older("one"), None);
    assert_eq!(history.newer(), Some("two"));
    assert_eq!(history.newer(), Some("dra"));
    assert_eq!(history.newer(), None);
}

#[test_case]
fn blank_lines_and_repeats_of_the_newest_are_not_kept() {
    let mut history = history_of(&["a", "", "   ", "a", "b", "a"]);
    assert_eq!(history.older(""), Some("a"));
    assert_eq!(history.older(""), Some("b"));
    assert_eq!(history.older(""), Some("a"));
    assert_eq!(history.older(""), None);
}

#[test_case]
fn only_the_last_eight_lines_are_kept() {
    let mut history = history_of(&["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"]);
    for expected in ["9", "8", "7", "6", "5", "4", "3", "2"] {
        assert_eq!(history.older(""), Some(expected));
    }
    assert_eq!(history.older(""), None);
}

#[test_case]
fn running_a_line_starts_the_recall_from_the_newest_again() {
    let mut history = history_of(&["one", "two"]);
    history.older("");
    history.older("");
    history.push("one");
    assert_eq!(history.older("new draft"), Some("one"));
    assert_eq!(history.newer(), Some("new draft"));
}
