mod history;
mod line;
mod line_editor;

pub use history::History;
pub use line_editor::LineEditor;

/// Characters a line holds at most: with the 5-column prompt, 79 columns, so the cursor
/// stays on the input row even after a full line.
pub const LINE_MAX: usize = 74;

#[derive(Debug, PartialEq, Eq)]
/// What a key did to a [`LineEditor`].
pub enum Edit<'a> {
    /// Nothing: not an editing key, the line is full, or the cursor can't move that way.
    Ignored,
    /// The line or the cursor changed, so the input needs redrawing.
    Changed,
    /// Enter was pressed: the finished line, which the editor has emptied.
    Line(&'a str),
}
