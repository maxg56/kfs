//! The `kmain` loop owns the [`Shell`] and hands it keys with no lock held; commands
//! print through a `fmt::Write` sink that takes the Terminals' lock per write.

mod commands;
mod completion;
pub mod editor;
mod parse;

use core::fmt::Write as _;

use crate::drivers::keyboard::Key;
use crate::terminal::{self, Writer};
pub use commands::{run, signal_printed};
use completion::{complete, list};
use editor::{Edit, History, LineEditor};

const PROMPT: &str = "kfs> ";

/// The command line of every Terminal: one line editor, one history and one prompt state each.
pub struct Shell {
    editors: [LineEditor; terminal::COUNT],
    histories: [History; terminal::COUNT],
    prompted: [bool; terminal::COUNT],
    /// Index of the Active Terminal, followed from the F1-F4 keys the Shell passes on,
    /// so an editing key takes the Terminals' lock only once, to show the change.
    active: usize,
}

impl Shell {
    /// A Shell with empty lines and no prompt shown yet; `const` so it can live in a `static`.
    pub const fn new() -> Self {
        Self {
            editors: [const { LineEditor::new() }; terminal::COUNT],
            histories: [const { History::new() }; terminal::COUNT],
            prompted: [false; terminal::COUNT],
            active: 0,
        }
    }

    /// Shows the prompt on the Active Terminal unless it has been shown there already.
    pub fn prompt_once(&mut self) {
        if !core::mem::replace(&mut self.prompted[self.active], true) {
            let _ = Writer.write_str(PROMPT);
        }
    }

    /// Handles one key press: edits the Active Terminal's line, recalls history (Up, Down), completes a command name (Tab), switches Terminals or scrolls (F1-F4, PgUp, PgDn), and runs the line on Enter.
    pub fn key(&mut self, key: Key) {
        let editor = &mut self.editors[self.active];
        let history = &mut self.histories[self.active];
        match key {
            Key::Up | Key::Down => {
                let recalled = if key == Key::Up {
                    history.older(editor.as_str())
                } else {
                    history.newer()
                };
                match recalled {
                    Some(line) => editor.replace(line),
                    None => return,
                }
            }
            Key::Tab => match complete(editor.as_str(), editor.cursor(), commands::names()) {
                Some(("", false)) => {
                    list(&editor.as_str()[..editor.cursor()]);
                    self.redraw();
                    return;
                }
                Some((rest, unique)) => {
                    editor.insert(rest);
                    if unique && !editor.as_str()[editor.cursor()..].starts_with(' ') {
                        editor.insert(" ");
                    }
                }
                None => return,
            },
            Key::PageUp | Key::PageDown | Key::Function(_) => {
                self.active = terminal::echo(key);
                self.prompt_once();
                return;
            }
            _ => match editor.key(key) {
                Edit::Ignored => return,
                Edit::Changed => {}
                Edit::Line(line) => {
                    history.push(line);
                    terminal::echo(Key::Enter);
                    run(line, &mut Writer);
                    self.redraw();
                    return;
                }
            },
        }
        self.show_input();
    }

    /// Starts a fresh line on the Active Terminal and redraws the prompt and the line being edited.
    pub fn redraw(&self) {
        terminal::fresh_line(); // the input is rewritten from the prompt's end, column 5
        let _ = Writer.write_str(PROMPT);
        self.show_input();
    }

    fn show_input(&self) {
        let editor = &self.editors[self.active];
        terminal::rewrite_input(PROMPT.len(), editor.as_str(), editor.cursor());
    }
}

#[cfg(test)]
mod tests;
