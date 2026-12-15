//! The Shell's view of the interrupt machinery: `idt`, `irq` and `int`.

use core::fmt;

use super::super::{Usage, no_args, optional_arg};
use crate::arch::x86::idt::{self as gates, GateInfo, Idtr, Vector};
use crate::arch::x86::pic;
use crate::drivers::vga::HEIGHT;
use crate::interrupts;
use crate::shell::parse::parse_number;
use crate::symbols;

/// Present gates listed at most: a longer list is cut and the rest counted, like `stack`. The
/// IDTR line, the rest, the absent count, the prompt and the few gates wrapping onto two rows
/// (a long Exception name) take the other rows.
const MAX_GATES: usize = HEIGHT - 8;

/// A vector from `word`: a number from 0 to 255.
pub(super) fn vector(word: &str) -> Result<u8, Usage> {
    u8::try_from(parse_number(word).ok_or(Usage)?).map_err(|_| Usage)
}

/// Writes the IDTR and the present gates of the IDT, decoded, or only the gate of the vector
/// in `args`.
///
/// # Errors
///
/// [`Usage`] if `args` holds more than one word, or one that is not a vector (0-255).
pub fn idt(args: &str, out: &mut dyn fmt::Write) -> Result<(), Usage> {
    let only = optional_arg(args)?.map(vector).transpose()?;
    let _ = write_idt(only, out);
    Ok(())
}

/// Writes the IDTR, then the gates: `33 IRQ1 0xc0105678 name+0x1c sel=0x08 interrupt DPL=0`.
fn write_idt(only: Option<u8>, out: &mut dyn fmt::Write) -> fmt::Result {
    let Idtr { limit, base } = gates::sidt();
    writeln!(out, "IDTR base={base:#010x} limit={limit:#06x}")?;
    if let Some(vector) = only {
        return match gates::gate(vector) {
            Some(gate) => write_gate(vector, gate, false, out),
            None => writeln!(out, "idt: no gate at vector {vector}"),
        };
    }
    let present = || (0..=u8::MAX).filter_map(|v| Some((v, gates::gate(v)?)));
    for (vector, gate) in present().take(MAX_GATES) {
        write_gate(vector, gate, true, out)?;
    }
    let total = present().count();
    if total > MAX_GATES {
        writeln!(out, "... {} more gates", total - MAX_GATES)?;
    }
    writeln!(out, "{} absent gates", 256 - total)
}

/// Writes one gate's line. In the list (`short`) an Exception shows its mnemonic only (`#GP`),
/// so a line fits in the 80 columns; alone it gets its whole name.
fn write_gate(vector: u8, gate: GateInfo, short: bool, out: &mut dyn fmt::Write) -> fmt::Result {
    write!(out, "{vector} ")?;
    match gates::classify(vector) {
        Vector::Exception(name) if short && name.starts_with('#') => {
            write!(out, "{}", name.split(' ').next().unwrap_or(name))?;
        }
        Vector::Exception(name) => write!(out, "{name}")?,
        Vector::Irq(irq) => write!(out, "IRQ{irq}")?,
        Vector::Syscall => write!(out, "syscall")?,
        Vector::Other => write!(out, "-")?,
    }
    write!(out, " {:#010x} ", gate.offset)?;
    match symbols::table().lookup(gate.offset) {
        // Only the function's own name: the whole path would wrap every line.
        Some((name, offset)) => write!(
            out,
            "{}+{offset:#x}",
            name.rsplit("::").next().unwrap_or(name)
        )?,
        None => write!(out, "?")?,
    }
    writeln!(
        out,
        " sel={:#04x} {} DPL={}",
        gate.selector,
        gate.kind.name(),
        gate.dpl
    )
}

/// Writes one line per IRQ: masked at the PIC or not, callback or not, interrupts counted.
///
/// # Errors
///
/// [`Usage`] if `args` is not empty.
pub fn irq(args: &str, out: &mut dyn fmt::Write) -> Result<(), Usage> {
    no_args(args)?;
    for irq in 0..gates::IRQS as u8 {
        let _ = writeln!(
            out,
            "IRQ{irq:<2} {} callback={} count={}",
            if pic::is_masked(irq) {
                "masked"
            } else {
                "unmasked"
            },
            if interrupts::is_registered(irq) {
                "yes"
            } else {
                "no"
            },
            interrupts::count(irq),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests;
