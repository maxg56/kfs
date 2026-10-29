//! The Shell's built-in commands. Adding one is a function in the right file and a
//! row in [`COMMANDS`].

mod debug;
mod system;

use core::fmt;

use super::parse::parse;

/// A built-in command: `run` gets what follows the name, leading spaces trimmed.
struct Command {
    name: &'static str,
    help: &'static str,
    run: fn(args: &str, out: &mut dyn fmt::Write),
}

/// Every command.
static COMMANDS: &[Command] = &[
    Command {
        name: "help",
        help: "list the commands",
        run: help,
    },
    Command {
        name: "clear",
        help: "clear the Terminal",
        run: system::clear,
    },
    Command {
        name: "reboot",
        help: "restart the machine",
        run: system::reboot,
    },
    Command {
        name: "halt",
        help: "stop the CPU",
        run: system::halt,
    },
    Command {
        name: "stack",
        help: "dump and trace the Kernel stack, as F12 does",
        run: debug::stack,
    },
    Command {
        name: "gdt",
        help: "show the GDTR and each GDT descriptor",
        run: debug::gdt,
    },
];

/// Lists every command with its help.
fn help(_: &str, out: &mut dyn fmt::Write) {
    for command in COMMANDS {
        let _ = writeln!(out, "{:<7} {}", command.name, command.help);
    }
}

/// Runs `line`: an empty one does nothing, an unknown command name is reported on `out`.
pub fn run(line: &str, out: &mut dyn fmt::Write) {
    let Some((name, args)) = parse(line) else {
        return;
    };
    match COMMANDS.iter().find(|command| command.name == name) {
        Some(command) => (command.run)(args, out),
        None => {
            let _ = writeln!(out, "unknown command: {name}");
        }
    }
}

#[cfg(test)]
use crate::testing::Buffer;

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
