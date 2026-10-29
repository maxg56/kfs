//! The debug Shell: reads lines from the Active Terminal and runs built-in commands.
//!
//! The `kmain` loop owns the [`Shell`] and hands it keys with no lock held; commands
//! print through a `fmt::Write` sink that takes the Terminals' lock per write.

use core::fmt::{self, Write as _};

use crate::arch::x86;
use crate::drivers::keyboard::Key;
use crate::stack;
use crate::terminal::{self, Writer};

/// Characters a line holds at most: with the prompt, one VGA buffer row.
const LINE_MAX: usize = 75;

const PROMPT: &str = "kfs> ";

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

/// A built-in command: `run` gets what follows the name, leading spaces trimmed.
pub struct Command {
    pub name: &'static str,
    pub help: &'static str,
    pub run: fn(args: &str, out: &mut dyn fmt::Write),
}

/// Every command; adding one is adding a row.
pub static COMMANDS: &[Command] = &[
    Command {
        name: "help",
        help: "list the commands",
        run: |_, out| {
            for command in COMMANDS {
                let _ = writeln!(out, "{:<7} {}", command.name, command.help);
            }
        },
    },
    Command {
        name: "clear",
        help: "clear the Terminal",
        run: |_, _| terminal::clear(),
    },
    Command {
        name: "reboot",
        help: "restart the machine",
        run: |_, _| x86::reboot(),
    },
    Command {
        name: "halt",
        help: "stop the CPU",
        run: |_, _| x86::halt_forever(),
    },
    Command {
        name: "stack",
        help: "dump and trace the Kernel stack, as F12 does",
        run: |_, out| {
            let _ = stack::dump(out).and_then(|()| stack::trace(out));
        },
    },
    Command {
        name: "gdt",
        help: "show the GDTR and each GDT descriptor",
        run: |_, out| {
            let _ = gdt(out);
        },
    },
];

/// Writes the GDTR, then one line per descriptor of the live GDT, decoded:
/// `1 0x08 base=0x00000000 limit=0xfffff G=4K DPL=0 code r-x`.
fn gdt(out: &mut dyn fmt::Write) -> fmt::Result {
    let x86::gdt::Gdtr { limit, base } = x86::gdt::sgdt();
    writeln!(out, "GDTR base={base:#010x} limit={limit:#06x}")?;
    for (index, d) in x86::gdt::entries().enumerate() {
        let access = d.access();
        // Access byte: S(4) tells code/data from system; E(3) code from data; RW(1) is
        // readable for code, writable for data.
        let (kind, rights) = match (
            access & 1 << 4 != 0,
            access & 1 << 3 != 0,
            access & 1 << 1 != 0,
        ) {
            (false, _, _) => ("system", "---"),
            (true, true, readable) => ("code", if readable { "r-x" } else { "--x" }),
            (true, false, writable) => ("data", if writable { "rw-" } else { "r--" }),
        };
        writeln!(
            out,
            "{index} {:#04x} base={:#010x} limit={:#07x} G={} DPL={} {kind} {rights}",
            index << 3 | usize::from(d.dpl()), // as exported: RPL = DPL
            d.base(),
            d.limit(),
            if d.flags() & 1 << 3 != 0 { "4K" } else { "1B" },
            d.dpl(),
        )?;
    }
    Ok(())
}

/// Runs `line`: an empty one does nothing, an unknown command name is reported on `out`.
pub fn run(line: &str, out: &mut dyn fmt::Write) {
    let line = line.trim();
    if line.is_empty() {
        return;
    }
    let (name, args) = line.split_once(' ').unwrap_or((line, ""));
    match COMMANDS.iter().find(|command| command.name == name) {
        Some(command) => (command.run)(args.trim_start(), out),
        None => {
            let _ = writeln!(out, "unknown command: {name}");
        }
    }
}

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

#[test_case]
fn the_command_table_has_every_command_once() {
    for name in ["help", "clear", "reboot", "halt", "stack", "gdt"] {
        let rows = COMMANDS.iter().filter(|c| c.name == name).count();
        assert_eq!(rows, 1, "{name}");
    }
    assert!(COMMANDS.iter().all(|c| !c.help.is_empty()));
}

#[test_case]
fn help_lists_every_command_with_its_help() {
    let mut out = Buffer::<512>::default();
    run("help", &mut out);
    let mut lines = out.as_str().lines();
    for command in COMMANDS {
        let line = lines.next().unwrap();
        assert!(line.starts_with(command.name) && line.ends_with(command.help));
    }
    assert_eq!(lines.next(), None);
}

#[test_case]
fn spaces_around_a_command_are_trimmed() {
    let mut out = Buffer::<512>::default();
    run("   help  extra args  ", &mut out);
    assert!(out.as_str().starts_with("help"));
}

#[test_case]
fn gdt_shows_the_gdtr_and_each_descriptor_decoded() {
    let mut out = Buffer::<1024>::default();
    run("gdt", &mut out);
    let expected = [
        "GDTR base=0x00000800 limit=0x0037",
        "0 0x00 base=0x00000000 limit=0x00000 G=1B DPL=0 system ---",
        "1 0x08 base=0x00000000 limit=0xfffff G=4K DPL=0 code r-x",
        "2 0x10 base=0x00000000 limit=0xfffff G=4K DPL=0 data rw-",
        "3 0x18 base=0x00000000 limit=0xfffff G=4K DPL=0 data rw-",
        "4 0x23 base=0x00000000 limit=0xfffff G=4K DPL=3 code r-x",
        "5 0x2b base=0x00000000 limit=0xfffff G=4K DPL=3 data rw-",
        "6 0x33 base=0x00000000 limit=0xfffff G=4K DPL=3 data rw-",
    ];
    assert!(out.as_str().lines().eq(expected));
    // The selectors shown are the exported ones.
    use x86::gdt::{KERNEL_CODE, KERNEL_DATA, KERNEL_STACK, USER_CODE, USER_DATA, USER_STACK};
    for (line, selector) in expected[2..].iter().zip([
        KERNEL_CODE,
        KERNEL_DATA,
        KERNEL_STACK,
        USER_CODE,
        USER_DATA,
        USER_STACK,
    ]) {
        assert_eq!(u16::from_str_radix(&line[4..6], 16), Ok(selector));
    }
}

#[test_case]
fn stack_prints_the_dump_then_the_trace() {
    let mut out = Buffer::<2048>::default();
    run("stack", &mut out);
    let text = out.as_str();
    assert!(text.starts_with("ESP 0x"));
    assert!(text.lines().any(|line| line.starts_with("#0 ret=0x")));
}

#[test_case]
fn an_empty_line_prints_nothing() {
    let mut out = Buffer::<64>::default();
    run("    ", &mut out);
    assert_eq!(out.as_str(), "");
}

#[test_case]
fn an_unknown_command_is_named() {
    let mut out = Buffer::<64>::default();
    run(" frob  1 2", &mut out);
    assert_eq!(out.as_str(), "unknown command: frob\n");
}

#[test_case]
fn clear_blanks_the_active_terminal() {
    use crate::drivers::vga::{WIDTH, hardware_cursor, read_at};
    crate::kprint!("stale");
    run("clear", &mut Buffer::<0>::default());
    assert!((0..WIDTH).all(|col| read_at(0, col).byte == b' '));
    assert_eq!(hardware_cursor(), (0, 0));
}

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
