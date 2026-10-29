//! The debug Shell: reads lines from the Active Terminal and runs built-in commands.
//!
//! The `kmain` loop owns the [`Shell`] and hands it keys with no lock held; commands
//! print through a `fmt::Write` sink that takes the Terminals' lock per write.

mod commands;
mod line_editor;
mod parse;

use core::fmt::Write as _;

use crate::drivers::keyboard::Key;
use crate::terminal::{self, Writer};
use commands::run;
use line_editor::{Edit, History, LineEditor};

const PROMPT: &str = "kfs> ";

/// Per Terminal: the pending line, the Command history and whether it has shown its
/// first prompt.
pub struct Shell {
    editors: [LineEditor; terminal::COUNT],
    histories: [History; terminal::COUNT],
    prompted: [bool; terminal::COUNT],
    /// Index of the Active Terminal, followed from the F1-F4 keys the Shell passes on,
    /// so an editing key takes the Terminals' lock only once, to show the change.
    active: usize,
}

impl Shell {
    pub const fn new() -> Self {
        Self {
            editors: [const { LineEditor::new() }; terminal::COUNT],
            histories: [const { History::new() }; terminal::COUNT],
            prompted: [false; terminal::COUNT],
            active: 0,
        }
    }

    /// Prints the prompt on the Active Terminal if it never showed one.
    pub fn prompt_once(&mut self) {
        if !core::mem::replace(&mut self.prompted[self.active], true) {
            let _ = Writer.write_str(PROMPT);
        }
    }

    /// Edits the Active Terminal's line and shows the change: Up and Down recall the
    /// Command history, Tab completes a command name, Enter runs the line and prints the
    /// prompt again. PgUp, PgDn and function keys go to [`terminal::echo`].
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

    /// Prints the prompt and the Active Terminal's pending line, e.g. after output
    /// that didn't come from the Shell.
    pub fn redraw(&self) {
        terminal::fresh_line(); // the input is rewritten from the prompt's end, column 5
        let _ = Writer.write_str(PROMPT);
        self.show_input();
    }

    /// Rewrites the Active Terminal's line after the prompt, the cursor in place.
    fn show_input(&self) {
        let editor = &self.editors[self.active];
        terminal::rewrite_input(PROMPT.len(), editor.as_str(), editor.cursor());
    }
}

/// What Tab adds at the cursor: the rest of the longest prefix shared by the `names`
/// that start with the word before it, and whether only one name does. `None` if no
/// name does, or if the cursor isn't at the end of the line's first word.
fn complete<'n>(
    line: &str,
    cursor: usize,
    names: impl Iterator<Item = &'n str>,
) -> Option<(&'n str, bool)> {
    let (word, after) = line.split_at(cursor);
    if word.contains(' ') || after.starts_with(|c| c != ' ') {
        return None;
    }
    let mut matches = names.filter(|name| name.starts_with(word));
    let mut common = &matches.next()?[word.len()..];
    let mut unique = true;
    for name in matches {
        unique = false;
        let shared = common
            .bytes()
            .zip(name[word.len()..].bytes())
            .take_while(|(a, b)| a == b)
            .count();
        common = &common[..shared];
    }
    Some((common, unique))
}

/// Prints, on a line of its own, the command names that start with `word`.
fn list(word: &str) {
    let mut out = Writer;
    let _ = out.write_char('\n');
    for name in commands::names().filter(|name| name.starts_with(word)) {
        let _ = write!(out, "{name}  ");
    }
    let _ = out.write_char('\n');
}

#[cfg(test)]
mod tests;
