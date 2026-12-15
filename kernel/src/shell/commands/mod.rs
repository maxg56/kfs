mod debug;
mod layout;
mod memory;
mod signal;
mod system;

use core::fmt;

use super::parse::parse;

struct Usage;

/// `run` gets what follows the name, leading spaces trimmed.
struct Command {
    name: &'static str,
    usage: &'static str,
    help: &'static str,
    run: fn(args: &str, out: &mut dyn fmt::Write) -> Result<(), Usage>,
}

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
        name: "layout",
        usage: "[us|fr]",
        help: "show the keyboard layout, or switch to us (QWERTY) or fr (AZERTY)",
        run: layout::layout,
    },
    Command {
        name: "read",
        usage: "",
        help: "read a line, then print it back",
        run: system::read,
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
    Command {
        name: "idt",
        usage: "[vector]",
        help: "show the IDTR and each IDT gate, decoded, or only one",
        run: debug::idt,
    },
    Command {
        name: "irq",
        usage: "",
        help: "show each IRQ: masked or not, callback, interrupts received",
        run: debug::irq,
    },
    Command {
        name: "int",
        usage: "<0|3|4|6|13>",
        help: "raise that Exception by software",
        run: debug::int,
    },
    Command {
        name: "signal",
        usage: "list | raise <n> | in <ticks> <n>",
        help: "list the timers, raise User(n) (n: 0-29) now or after some Ticks",
        run: signal::signal,
    },
    Command {
        name: "panic",
        usage: "[warn]",
        help: "raise a Kernel panic, or with warn a Kernel error",
        run: debug::panic,
    },
    Command {
        name: "mem",
        usage: "",
        help: "show the Memory map and the Frame counts",
        run: memory::mem,
    },
    Command {
        name: "page",
        usage: "<addr>",
        help: "show what a virtual address maps to: physical address, flags, space",
        run: memory::page,
    },
    Command {
        name: "heap",
        usage: "[k|v]",
        help: "list the blocks of the Kernel heap (k) or the virtual heap (v)",
        run: memory::heap,
    },
    Command {
        name: "dump",
        usage: "<addr> [len]",
        help: "hex dump len bytes (default 128, at most 256) of mapped memory",
        run: memory::dump,
    },
];

fn no_args(args: &str) -> Result<(), Usage> {
    if args.is_empty() { Ok(()) } else { Err(Usage) }
}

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

/// Runs the command named by the first word of `line`, with the rest as its arguments, and writes its output to `out`.
///
/// A blank `line` does nothing, an unknown name writes `unknown command: <name>`, and a command
/// that rejects its arguments gets its usage line written instead.
///
/// # Examples
///
/// ```ignore
/// let mut out = Writer;
/// run("echo hello  world", &mut out); // writes "hello world"
/// ```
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

/// Whether the `signal` demo callback printed since the last call.
pub fn signal_printed() -> bool {
    signal::take_notice()
}

/// Names of all the commands, in the order `help` lists them: what Tab completes against.
pub fn names() -> impl Iterator<Item = &'static str> {
    COMMANDS.iter().map(|command| command.name)
}

#[cfg(test)]
mod tests;
