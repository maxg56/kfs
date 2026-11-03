//! Debug commands over the Kernel's own structures.

use core::fmt;

use super::{Usage, no_args, optional_arg};
use crate::arch::x86;
use crate::kernel_error;
use crate::shell::parse::parse_number;

/// The stack dump then the stack trace, as F12 prints them.
pub fn stack(args: &str, out: &mut dyn fmt::Write) -> Result<(), Usage> {
    no_args(args)?;
    let _ = crate::stack::dump(out).and_then(|()| crate::stack::trace(out));
    Ok(())
}

/// A Kernel panic, or with `warn` a Kernel error, to see what each looks like.
pub fn panic(args: &str, _: &mut dyn fmt::Write) -> Result<(), Usage> {
    match optional_arg(args)? {
        None => panic!("requested from the Shell"),
        Some("warn") => kernel_error!("requested from the Shell"),
        Some(_) => return Err(Usage),
    }
    Ok(())
}

/// The whole GDT, or only the descriptor at the index given.
pub fn gdt(args: &str, out: &mut dyn fmt::Write) -> Result<(), Usage> {
    let only = match optional_arg(args)? {
        Some(word) => Some(parse_number(word).ok_or(Usage)? as usize),
        None => None,
    };
    let _ = write_gdt(only, out);
    Ok(())
}

/// Writes the GDTR, then one line per descriptor of the live GDT (or only the one at
/// index `only`), decoded: `1 0x08 base=0x00000000 limit=0xfffff G=4K DPL=0 code r-x`.
fn write_gdt(only: Option<usize>, out: &mut dyn fmt::Write) -> fmt::Result {
    if let Some(index) = only {
        let count = x86::gdt::entries().count();
        if index >= count {
            return writeln!(out, "gdt: no descriptor {index} (0-{})", count - 1);
        }
    }
    let x86::gdt::Gdtr { limit, base } = x86::gdt::sgdt();
    writeln!(out, "GDTR base={base:#010x} limit={limit:#06x}")?;
    let shown = |&(index, _): &(usize, _)| only.is_none_or(|only| only == index);
    for (index, d) in x86::gdt::entries().enumerate().filter(shown) {
        let access = d.access();
        // Access byte: an absent descriptor (P clear) is unusable whatever its type; S(4)
        // tells code/data from system; E(3) code from data; RW(1) is readable for code,
        // writable for data.
        let (kind, rights) = match (
            d.present(),
            access & 1 << 4 != 0,
            access & 1 << 3 != 0,
            access & 1 << 1 != 0,
        ) {
            (false, _, _, _) => ("absent", "---"),
            (true, false, _, _) => ("system", "---"),
            (true, true, true, readable) => ("code", if readable { "r-x" } else { "--x" }),
            (true, true, false, writable) => ("data", if writable { "rw-" } else { "r--" }),
        };
        writeln!(
            out,
            "{index} {:#04x} base={:#010x} limit={:#07x} G={} DPL={} {kind} {rights}",
            index << 3 | usize::from(d.dpl()), // as exported: RPL = DPL
            d.base(),
            d.limit(),
            if d.flags() & 1 << 3 != 0 { "4K" } else { "1B" },
            d.dpl(),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
