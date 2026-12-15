use super::*;
use crate::testing::Buffer;

#[test_case]
fn the_command_table_has_every_command_once() {
    for name in [
        "help", "clear", "echo", "color", "layout", "read", "reboot", "halt", "stack", "gdt",
        "idt", "irq", "int", "signal", "panic",
    ] {
        let rows = COMMANDS.iter().filter(|c| c.name == name).count();
        assert_eq!(rows, 1, "{name}");
    }
    assert!(COMMANDS.iter().all(|c| !c.help.is_empty()));
}

#[test_case]
fn help_lists_every_command_with_its_help() {
    let mut out = Buffer::<1024>::default();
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
