//! The Shell's built-in commands. Adding one is a function in the right file and a
//! row in [`COMMANDS`].

mod debug;
mod system;

use core::fmt;

use super::parse::parse;

/// What a command returns when its arguments are wrong: [`run`] then prints its usage.
struct Usage;

/// A built-in command: `run` gets what follows the name, leading spaces trimmed; `usage`
/// describes its arguments, e.g. `[index]`, empty if it takes none.
struct Command {
    name: &'static str,
    usage: &'static str,
    help: &'static str,
    run: fn(args: &str, out: &mut dyn fmt::Write) -> Result<(), Usage>,
}

/// Every command.
static COMMANDS: &[Command] = &[
    Command {
        name: "help",
        usage: "[command]",
        help: "list the commands, or show how to use one",
        run: help,
    },
    Command {
        name: "clear",
        usage: "",
        help: "clear the Terminal",
        run: system::clear,
    },
    Command {
        name: "echo",
        usage: "[text...]",
        help: "print the text",
        run: system::echo,
    },
    Command {
        name: "color",
        usage: "<fg> [bg]",
        help: "set the colours of what follows: 0-15 or a name like light-grey",
        run: system::color,
    },
    Command {
        name: "reboot",
        usage: "",
        help: "restart the machine",
        run: system::reboot,
    },
    Command {
        name: "halt",
        usage: "",
        help: "stop the CPU",
        run: system::halt,
    },
    Command {
        name: "stack",
        usage: "",
        help: "dump and trace the Kernel stack, as F12 does",
        run: debug::stack,
    },
    Command {
        name: "gdt",
        usage: "[index]",
        help: "show the GDTR and each GDT descriptor, or only one",
        run: debug::gdt,
    },
];

/// `Err(Usage)` unless `args` is empty, for commands that take no argument.
fn no_args(args: &str) -> Result<(), Usage> {
    if args.is_empty() { Ok(()) } else { Err(Usage) }
}

/// The only argument, if any; `Err(Usage)` if there are more.
fn optional_arg(args: &str) -> Result<Option<&str>, Usage> {
    let mut words = args.split_ascii_whitespace();
    match (words.next(), words.next()) {
        (word, None) => Ok(word),
        _ => Err(Usage),
    }
}

fn find(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|command| command.name == name)
}

fn write_usage(command: &Command, out: &mut dyn fmt::Write) -> fmt::Result {
    let space = if command.usage.is_empty() { "" } else { " " };
    writeln!(out, "usage: {}{space}{}", command.name, command.usage)
}

/// Lists every command with its help, or shows one command's usage and help.
fn help(args: &str, out: &mut dyn fmt::Write) -> Result<(), Usage> {
    let _ = match optional_arg(args)? {
        None => COMMANDS
            .iter()
            .try_for_each(|command| writeln!(out, "{:<7} {}", command.name, command.help)),
        Some(name) => match find(name) {
            Some(command) => {
                write_usage(command, out).and_then(|()| writeln!(out, "{}", command.help))
            }
            None => writeln!(out, "unknown command: {name}"),
        },
    };
    Ok(())
}

/// Runs `line`: an empty one does nothing, an unknown command name is reported on `out`,
/// and so is the command's usage if it refuses its arguments.
pub fn run(line: &str, out: &mut dyn fmt::Write) {
    let Some((name, args)) = parse(line) else {
        return;
    };
    let _ = match find(name) {
        Some(command) => match (command.run)(args, out) {
            Ok(()) => Ok(()),
            Err(Usage) => write_usage(command, out),
        },
        None => writeln!(out, "unknown command: {name}"),
    };
}

/// Every command's name, for Tab completion.
pub fn names() -> impl Iterator<Item = &'static str> {
    COMMANDS.iter().map(|command| command.name)
}

#[cfg(test)]
use crate::testing::Buffer;

#[test_case]
fn the_command_table_has_every_command_once() {
    for name in [
        "help", "clear", "echo", "color", "reboot", "halt", "stack", "gdt",
    ] {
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
    run("   help  gdt  ", &mut out);
    assert!(out.as_str().starts_with("usage: gdt [index]\n"));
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
fn help_with_a_name_shows_its_usage_and_help() {
    let mut out = Buffer::<128>::default();
    run("help gdt", &mut out);
    assert_eq!(
        out.as_str(),
        "usage: gdt [index]\nshow the GDTR and each GDT descriptor, or only one\n"
    );
    let mut out = Buffer::<128>::default();
    run("help reboot", &mut out);
    assert_eq!(out.as_str(), "usage: reboot\nrestart the machine\n");
}

#[test_case]
fn help_with_an_unknown_name_or_two_names_refuses() {
    let mut out = Buffer::<64>::default();
    run("help frob", &mut out);
    assert_eq!(out.as_str(), "unknown command: frob\n");
    let mut out = Buffer::<64>::default();
    run("help gdt stack", &mut out);
    assert_eq!(out.as_str(), "usage: help [command]\n");
}

#[test_case]
fn a_command_without_arguments_refuses_any() {
    for (line, usage) in [
        ("clear x", "usage: clear\n"),
        ("reboot now", "usage: reboot\n"),
        ("halt 0", "usage: halt\n"),
        ("stack 1 2", "usage: stack\n"),
    ] {
        let mut out = Buffer::<64>::default();
        run(line, &mut out);
        assert_eq!(out.as_str(), usage, "{line}");
    }
}
