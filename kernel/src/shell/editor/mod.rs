//! The Shell's line editor: builds a line from keys and keeps the Command history.
//! Knows nothing about commands or Terminals.

mod history;
mod line;
mod line_editor;

pub use history::History;
pub use line_editor::LineEditor;

/// Characters a line holds at most: with the 5-column prompt, 79 columns, so the cursor
/// stays on the input row even after a full line.
pub const LINE_MAX: usize = 74;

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
