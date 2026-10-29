//! Commands acting on the Terminal or the machine.

use core::fmt;

use super::{Usage, no_args};
use crate::arch::x86;
use crate::drivers::vga::{Color, ColorCode};
use crate::shell::parse::parse_number;
use crate::terminal;

/// Clears the Active Terminal.
pub fn clear(args: &str, _: &mut dyn fmt::Write) -> Result<(), Usage> {
    no_args(args)?;
    terminal::clear();
    Ok(())
}

/// Prints the arguments separated by one space, then a newline.
pub fn echo(args: &str, out: &mut dyn fmt::Write) -> Result<(), Usage> {
    let mut space = "";
    for word in args.split_ascii_whitespace() {
        let _ = write!(out, "{space}{word}");
        space = " ";
    }
    let _ = writeln!(out);
    Ok(())
}

/// Sets the colours of what the Active Terminal prints next; the background is black if
/// omitted.
pub fn color(args: &str, _: &mut dyn fmt::Write) -> Result<(), Usage> {
    let mut words = args.split_ascii_whitespace();
    let foreground = words.next().and_then(parse_color).ok_or(Usage)?;
    let background = words
        .next()
        .map_or(Some(Color::Black), parse_color)
        .ok_or(Usage)?;
    if words.next().is_some() {
        return Err(Usage);
    }
    terminal::set_color(ColorCode::new(foreground, background));
    Ok(())
}

/// A colour by its number (0-15, decimal or hex) or its name.
fn parse_color(word: &str) -> Option<Color> {
    Color::from_name(word).or_else(|| parse_number(word).and_then(Color::from_index))
}

/// Restarts the machine.
pub fn reboot(args: &str, _: &mut dyn fmt::Write) -> Result<(), Usage> {
    no_args(args)?;
    x86::reboot()
}

/// Stops the CPU with interrupts off.
pub fn halt(args: &str, _: &mut dyn fmt::Write) -> Result<(), Usage> {
    no_args(args)?;
    x86::halt_forever()
}

#[cfg(test)]
use crate::testing::Buffer;

#[test_case]
fn clear_blanks_the_active_terminal() {
    use crate::drivers::vga::{WIDTH, hardware_cursor, read_at};
    crate::kprint!("stale");
    super::run("clear", &mut Buffer::<0>::default());
    assert!((0..WIDTH).all(|col| read_at(0, col).byte == b' '));
    assert_eq!(hardware_cursor(), (0, 0));
}

#[test_case]
fn echo_prints_its_arguments_one_space_apart() {
    for (line, expected) in [("echo a  b   c", "a b c\n"), ("echo", "\n")] {
        let mut out = Buffer::<64>::default();
        super::run(line, &mut out);
        assert_eq!(out.as_str(), expected, "{line}");
    }
}

#[test_case]
fn color_applies_to_what_the_active_terminal_prints_next() {
    use crate::drivers::vga::Cell;
    for (line, expected) in [
        (
            "color yellow blue",
            ColorCode::new(Color::Yellow, Color::Blue),
        ),
        ("color 14 0x1", ColorCode::new(Color::Yellow, Color::Blue)),
        (
            "color light-red",
            ColorCode::new(Color::LightRed, Color::Black),
        ),
        (
            "color 0xf dark-grey",
            ColorCode::new(Color::White, Color::DarkGrey),
        ),
    ] {
        let mut out = Buffer::<0>::default();
        super::run(line, &mut out);
        crate::kprintln!("x");
        let printed = terminal::last_printed_line()[0];
        terminal::set_color(ColorCode::DEFAULT);
        let expected = Cell {
            byte: b'x',
            color: expected,
        };
        assert_eq!(printed, expected, "{line}");
    }
}

#[test_case]
fn color_refuses_unknown_colours_and_extra_arguments() {
    for line in [
        "color",
        "color 16",
        "color pink",
        "color yellow 0x10",
        "color yellow pink",
        "color -1",
        "color Yellow",
        "color 1 2 3",
    ] {
        let mut out = Buffer::<64>::default();
        super::run(line, &mut out);
        assert_eq!(out.as_str(), "usage: color <fg> [bg]\n", "{line}");
    }
    crate::kprintln!("x");
    assert_eq!(terminal::last_printed_line()[0].color, ColorCode::DEFAULT);
}
