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

/// The VGA buffer's characters on the hardware cursor's row, and the cursor's column.
#[cfg(test)]
fn input_row() -> (Buffer<80>, usize) {
    use crate::drivers::vga::{WIDTH, hardware_cursor, read_at};
    let (row, col) = hardware_cursor();
    let mut text = Buffer::default();
    for col in 0..WIDTH {
        let _ = text.write_char(read_at(row, col).byte as char);
    }
    (text, col)
}

/// Gives `shell` a fresh prompt on Terminal `n`, whatever earlier tests left there.
#[cfg(test)]
fn fresh_prompt(shell: &mut Shell, n: u8) {
    shell.key(Key::Function(n));
    shell.key(Key::Enter);
}

#[cfg(test)]
fn type_text(shell: &mut Shell, text: &str) {
    for c in text.chars() {
        shell.key(Key::Char(c));
    }
}

#[test_case]
fn an_edit_in_the_middle_of_the_line_is_shown_with_the_cursor_in_place() {
    let mut shell = Shell::new();
    fresh_prompt(&mut shell, 2);
    type_text(&mut shell, "hlp");
    shell.key(Key::Left);
    shell.key(Key::Left);
    shell.key(Key::Char('e'));
    let (row, col) = input_row();
    assert_eq!(row.as_str().trim_end(), "kfs> help");
    assert_eq!(col, PROMPT.len() + 2);
    shell.key(Key::Delete);
    shell.key(Key::End);
    let (row, col) = input_row();
    assert_eq!(row.as_str().trim_end(), "kfs> hep");
    assert_eq!(col, PROMPT.len() + 3);
    shell.key(Key::Function(1));
}

#[test_case]
fn a_full_line_keeps_the_cursor_on_the_input_row() {
    use crate::drivers::vga::{WIDTH, hardware_cursor};
    let mut shell = Shell::new();
    fresh_prompt(&mut shell, 2);
    let (row, _) = hardware_cursor();
    for _ in 0..WIDTH {
        shell.key(Key::Char('x'));
    }
    assert_eq!(hardware_cursor(), (row, WIDTH - 1));
    shell.key(Key::Function(1));
}

#[test_case]
fn each_terminal_recalls_its_own_command_history() {
    let mut shell = Shell::new();
    fresh_prompt(&mut shell, 3);
    type_text(&mut shell, "abc");
    shell.key(Key::Enter);
    fresh_prompt(&mut shell, 4);
    type_text(&mut shell, "zz");
    shell.key(Key::Enter);
    type_text(&mut shell, "dr");
    shell.key(Key::Up);
    assert_eq!(input_row().0.as_str().trim_end(), "kfs> zz");
    shell.key(Key::Function(3));
    shell.key(Key::Up);
    assert_eq!(input_row().0.as_str().trim_end(), "kfs> abc");
    shell.key(Key::Function(4));
    shell.key(Key::Down);
    let (row, col) = input_row();
    assert_eq!(row.as_str().trim_end(), "kfs> dr");
    assert_eq!(col, PROMPT.len() + 2);
    shell.key(Key::Function(1));
}

#[test_case]
fn tab_completes_a_unique_name_and_lists_ambiguous_ones() {
    let mut shell = Shell::new();
    fresh_prompt(&mut shell, 2);
    type_text(&mut shell, "he");
    shell.key(Key::Tab);
    let (row, col) = input_row();
    assert_eq!(row.as_str().trim_end(), "kfs> help");
    assert_eq!(col, "kfs> help ".len());
    fresh_prompt(&mut shell, 2);
    type_text(&mut shell, "h");
    shell.key(Key::Tab);
    let (row, col) = input_row();
    assert_eq!((row.as_str().trim_end(), col), ("kfs> h", 6));
    let listed = crate::drivers::vga::hardware_cursor().0 - 1;
    let shown: [u8; 10] =
        core::array::from_fn(|col| crate::drivers::vga::read_at(listed, col).byte);
    assert_eq!(&shown, b"help  halt");
    shell.key(Key::Function(1));
}

#[test_case]
fn tab_completes_a_unique_name_with_a_space() {
    assert_eq!(
        complete("he", 2, ["help", "halt"].into_iter()),
        Some(("lp", true))
    );
    assert_eq!(
        complete("help", 4, ["help", "halt"].into_iter()),
        Some(("", true))
    );
}

#[test_case]
fn tab_completes_up_to_the_longest_common_prefix() {
    let names = ["gdt", "gdtr", "help"];
    assert_eq!(complete("g", 1, names.into_iter()), Some(("dt", false)));
    assert_eq!(complete("gdt", 3, names.into_iter()), Some(("", false)));
    assert_eq!(complete("", 0, names.into_iter()), Some(("", false)));
}

#[test_case]
fn tab_does_nothing_without_a_match_or_outside_the_first_word() {
    let names = ["help", "halt"];
    assert_eq!(complete("x", 1, names.into_iter()), None);
    assert_eq!(complete("help h", 6, names.into_iter()), None);
    assert_eq!(complete("hlp", 1, names.into_iter()), None);
    assert_eq!(complete("h lp", 1, names.into_iter()), Some(("", false)));
}

#[test_case]
fn redraw_starts_the_prompt_on_a_fresh_line() {
    let mut shell = Shell::new();
    fresh_prompt(&mut shell, 2);
    crate::kprint!("no newline");
    shell.redraw();
    shell.key(Key::Char('h'));
    let (row, col) = input_row();
    assert!(row.as_str().starts_with("kfs> h "));
    assert_eq!(col, 6);
    shell.key(Key::Function(1));
}

#[test_case]
fn tab_adds_no_second_space_before_a_space() {
    let mut shell = Shell::new();
    fresh_prompt(&mut shell, 2);
    type_text(&mut shell, "he lp");
    for key in [Key::Left, Key::Left, Key::Left, Key::Tab] {
        shell.key(key);
    }
    assert!(input_row().0.as_str().starts_with("kfs> help lp "));
    shell.key(Key::Function(1));
}
