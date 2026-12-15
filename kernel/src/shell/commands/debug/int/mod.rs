//! The Shell's `int`: raise an Exception by software.

use core::fmt;

use super::super::{Usage, optional_arg};
use super::idt::vector;
use crate::arch::x86;

/// Raises the Exception in `args` by software: a Kernel panic for most, a Kernel error for 3.
///
/// # Errors
///
/// [`Usage`] if `args` is not one of the vectors `idt::raise_exception` takes.
pub fn int(args: &str, _: &mut dyn fmt::Write) -> Result<(), Usage> {
    let vector = vector(optional_arg(args)?.ok_or(Usage)?)?;
    if x86::idt::raise_exception(vector) {
        Ok(())
    } else {
        Err(Usage)
    }
}

#[cfg(test)]
mod tests;
