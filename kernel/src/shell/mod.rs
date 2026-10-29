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
use line_editor::{Edit, LineEditor};

const PROMPT: &str = "kfs> ";

/// One pending line per Terminal, and whether that Terminal has shown its first prompt.
pub struct Shell {
    editors: [LineEditor; terminal::COUNT],
    prompted: [bool; terminal::COUNT],
}

impl Shell {
    pub const fn new() -> Self {
        Self {
            editors: [const { LineEditor::new() }; terminal::COUNT],
            prompted: [false; terminal::COUNT],
        }
    }

    /// Prints the prompt on the Active Terminal if it never showed one.
    pub fn prompt_once(&mut self) {
        let index = terminal::active();
        if !core::mem::replace(&mut self.prompted[index], true) {
            let _ = Writer.write_str(PROMPT);
        }
    }

    /// Edits the Active Terminal's line and echoes the change; Enter runs the line and
    /// prints the prompt again. Other keys go to [`terminal::echo`].
    pub fn key(&mut self, key: Key) {
        if !matches!(key, Key::Char(_) | Key::Backspace | Key::Enter) {
            terminal::echo(key);
            self.prompt_once();
            return;
        }
        match self.editors[terminal::active()].key(key) {
            Edit::Ignored => {}
            Edit::Changed => terminal::echo(key),
            Edit::Line(line) => {
                terminal::echo(key);
                run(line, &mut Writer);
                self.redraw();
            }
        }
    }

    /// Prints the prompt and the Active Terminal's pending line, e.g. after output
    /// that didn't come from the Shell.
    pub fn redraw(&self) {
        let mut out = Writer;
        let pending = self.editors[terminal::active()].as_str();
        let _ = out.write_str(PROMPT).and_then(|()| out.write_str(pending));
    }
}

#[cfg(test)]
use crate::testing::Buffer;

/// The VGA buffer's characters on the hardware cursor's row, up to the cursor.
#[cfg(test)]
fn before_cursor() -> Buffer<80> {
    use crate::drivers::vga::{hardware_cursor, read_at};
    let (row, col) = hardware_cursor();
    let mut text = Buffer::default();
    for col in 0..col {
        let _ = text.write_char(read_at(row, col).byte as char);
    }
    text
}

#[test_case]
fn backspace_never_erases_the_prompt() {
    let mut shell = Shell::new();
    shell.key(Key::Function(2));
    shell.key(Key::Enter); // a fresh prompt, whatever earlier tests left on Terminal 2
    for key in [
        Key::Char('a'),
        Key::Backspace,
        Key::Backspace,
        Key::Backspace,
    ] {
        shell.key(key);
    }
    assert_eq!(before_cursor().as_str(), PROMPT);
    shell.key(Key::Function(1));
}

#[test_case]
fn each_terminal_keeps_its_own_pending_line() {
    let mut shell = Shell::new();
    shell.key(Key::Function(3));
    shell.key(Key::Enter);
    for c in "cl".chars() {
        shell.key(Key::Char(c));
    }
    shell.key(Key::Function(4));
    shell.key(Key::Char('z'));
    shell.key(Key::Function(3));
    for c in "ear".chars() {
        shell.key(Key::Char(c));
    }
    shell.key(Key::Enter);
    assert_eq!(crate::drivers::vga::hardware_cursor(), (0, PROMPT.len()));
    assert_eq!(before_cursor().as_str(), PROMPT);
    shell.key(Key::Function(1));
}
