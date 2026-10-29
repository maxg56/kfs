//! Debug commands over the Kernel's own structures.

use core::fmt;

use super::{Usage, no_args, optional_arg};
use crate::arch::x86;
use crate::shell::parse::parse_number;

/// The stack dump then the stack trace, as F12 prints them.
pub fn stack(args: &str, out: &mut dyn fmt::Write) -> Result<(), Usage> {
    no_args(args)?;
    let _ = crate::stack::dump(out).and_then(|()| crate::stack::trace(out));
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
        // Access byte: S(4) tells code/data from system; E(3) code from data; RW(1) is
        // readable for code, writable for data.
        let (kind, rights) = match (
            access & 1 << 4 != 0,
            access & 1 << 3 != 0,
            access & 1 << 1 != 0,
        ) {
            (false, _, _) => ("system", "---"),
            (true, true, readable) => ("code", if readable { "r-x" } else { "--x" }),
            (true, false, writable) => ("data", if writable { "rw-" } else { "r--" }),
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
use crate::testing::Buffer;

#[test_case]
fn gdt_shows_the_gdtr_and_each_descriptor_decoded() {
    let mut out = Buffer::<1024>::default();
    super::run("gdt", &mut out);
    let expected = [
        "GDTR base=0x00000800 limit=0x0037",
        "0 0x00 base=0x00000000 limit=0x00000 G=1B DPL=0 system ---",
        "1 0x08 base=0x00000000 limit=0xfffff G=4K DPL=0 code r-x",
        "2 0x10 base=0x00000000 limit=0xfffff G=4K DPL=0 data rw-",
        "3 0x18 base=0x00000000 limit=0xfffff G=4K DPL=0 data rw-",
        "4 0x23 base=0x00000000 limit=0xfffff G=4K DPL=3 code r-x",
        "5 0x2b base=0x00000000 limit=0xfffff G=4K DPL=3 data rw-",
        "6 0x33 base=0x00000000 limit=0xfffff G=4K DPL=3 data rw-",
    ];
    assert!(out.as_str().lines().eq(expected));
    // The selectors shown are the exported ones.
    use x86::gdt::{KERNEL_CODE, KERNEL_DATA, KERNEL_STACK, USER_CODE, USER_DATA, USER_STACK};
    for (line, selector) in expected[2..].iter().zip([
        KERNEL_CODE,
        KERNEL_DATA,
        KERNEL_STACK,
        USER_CODE,
        USER_DATA,
        USER_STACK,
    ]) {
        assert_eq!(u16::from_str_radix(&line[4..6], 16), Ok(selector));
    }
}

#[test_case]
fn stack_prints_the_dump_then_the_trace() {
    let mut out = Buffer::<2048>::default();
    super::run("stack", &mut out);
    let text = out.as_str();
    assert!(text.starts_with("ESP 0x"));
    assert!(text.lines().any(|line| line.starts_with("#0 ret=0x")));
}

#[test_case]
fn gdt_with_an_index_shows_the_gdtr_and_that_descriptor() {
    for line in ["gdt 4", "gdt 0x4", "gdt 0X4"] {
        let mut out = Buffer::<256>::default();
        super::run(line, &mut out);
        let expected = [
            "GDTR base=0x00000800 limit=0x0037",
            "4 0x23 base=0x00000000 limit=0xfffff G=4K DPL=3 code r-x",
        ];
        assert!(out.as_str().lines().eq(expected), "{line}");
    }
}

#[test_case]
fn gdt_bounds_the_index_with_the_real_descriptor_count() {
    use fmt::Write as _;
    let count = x86::gdt::entries().count();
    let mut line = Buffer::<16>::default();
    let _ = write!(line, "gdt {count}");
    let mut out = Buffer::<64>::default();
    super::run(line.as_str(), &mut out);
    let mut expected = Buffer::<64>::default();
    let _ = writeln!(expected, "gdt: no descriptor {count} (0-{})", count - 1);
    assert_eq!(out.as_str(), expected.as_str());
    let mut out = Buffer::<64>::default();
    super::run("gdt 0x1000", &mut out);
    assert!(out.as_str().starts_with("gdt: no descriptor 4096 (0-"));
}

#[test_case]
fn gdt_refuses_a_bad_index_or_two() {
    for line in ["gdt x", "gdt -1", "gdt 0x", "gdt 1 2"] {
        let mut out = Buffer::<64>::default();
        super::run(line, &mut out);
        assert_eq!(out.as_str(), "usage: gdt [index]\n", "{line}");
    }
}
