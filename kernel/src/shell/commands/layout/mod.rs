use core::fmt;

use super::{Usage, optional_arg};
use crate::drivers::keyboard;

/// `layout [us|fr]`: with no argument prints the active keyboard layout, with a name makes it the active one and prints it.
///
/// # Errors
///
/// [`Usage`] if the name is neither `us` nor `fr`, or if a second word follows.
pub fn layout(args: &str, out: &mut dyn fmt::Write) -> Result<(), Usage> {
    if let Some(name) = optional_arg(args)?
        && !keyboard::set_layout(name)
    {
        return Err(Usage);
    }
    let _ = writeln!(out, "layout: {}", keyboard::layout_name());
    Ok(())
}

#[cfg(test)]
mod tests;
