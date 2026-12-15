use core::fmt;

use super::{Usage, no_args};
use crate::arch::x86;
use crate::drivers::vga::{Color, ColorCode};
use crate::input::get_line;
use crate::shell::editor::LINE_MAX;
use crate::shell::parse::parse_number;
use crate::terminal;

/// Clears the Active Terminal and shows it.
///
/// # Errors
///
/// [`Usage`] if `args` is not empty.
pub fn clear(args: &str, _: &mut dyn fmt::Write) -> Result<(), Usage> {
    no_args(args)?;
    terminal::clear();
    Ok(())
}

/// Writes the words of `args` to `out`, separated by single spaces, then a newline.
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
///
/// # Errors
///
/// [`Usage`] if a colour is neither a name nor a number from 0 to 15, or if a third word
/// follows.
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

fn parse_color(word: &str) -> Option<Color> {
    Color::from_name(word).or_else(|| parse_number(word).and_then(Color::from_index))
}

/// Prompts with `read> `, waits for a line with [`get_line`] and prints it back.
///
/// # Errors
///
/// [`Usage`] if `args` is not empty.
pub fn read(args: &str, out: &mut dyn fmt::Write) -> Result<(), Usage> {
    no_args(args)?;
    print_line(out, |buf| get_line("read> ", buf));
    Ok(())
}

/// Prints `you typed: ` and the line `read_line` fills in; the part of [`read`] that needs
/// no keyboard.
fn print_line(out: &mut dyn fmt::Write, read_line: impl FnOnce(&mut [u8]) -> usize) {
    let mut buf = [0; LINE_MAX];
    let len = read_line(&mut buf).min(LINE_MAX);
    let line = core::str::from_utf8(&buf[..len]).unwrap_or_default();
    let _ = writeln!(out, "you typed: {line}");
}

/// Restarts the machine through the 8042 reset line.
///
/// # Errors
///
/// [`Usage`] if `args` is not empty.
pub fn reboot(args: &str, _: &mut dyn fmt::Write) -> Result<(), Usage> {
    no_args(args)?;
    x86::reboot()
}

/// Stops the CPU with interrupts off and the general registers cleared.
///
/// # Errors
///
/// [`Usage`] if `args` is not empty.
pub fn halt(args: &str, _: &mut dyn fmt::Write) -> Result<(), Usage> {
    no_args(args)?;
    x86::halt_clean()
}

#[cfg(test)]
mod tests;
