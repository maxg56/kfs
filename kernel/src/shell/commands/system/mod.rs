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
mod tests;
