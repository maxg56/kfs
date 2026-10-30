use super::*;
use crate::drivers::vga::HEIGHT;
use crate::terminal::{last_printed_line, vga_bytes_of_row};
use crate::testing::{Buffer, ShouldPanic};

#[test_case]
fn gdt_shows_the_gdtr_and_each_descriptor_decoded() {
    let mut out = Buffer::<1024>::default();
    super::super::run("gdt", &mut out);
    let expected = [
        "GDTR base=0x00000800 limit=0x0037",
        "0 0x00 base=0x00000000 limit=0x00000 G=1B DPL=0 absent ---",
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
    super::super::run("stack", &mut out);
    let text = out.as_str();
    assert!(text.starts_with("ESP 0x"));
    assert!(text.lines().any(|line| line.starts_with("#0 ret=0x")));
}

#[test_case]
fn gdt_with_an_index_shows_the_gdtr_and_that_descriptor() {
    for line in ["gdt 4", "gdt 0x4", "gdt 0X4"] {
        let mut out = Buffer::<256>::default();
        super::super::run(line, &mut out);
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
    super::super::run(line.as_str(), &mut out);
    let mut expected = Buffer::<64>::default();
    let _ = writeln!(expected, "gdt: no descriptor {count} (0-{})", count - 1);
    assert_eq!(out.as_str(), expected.as_str());
    let mut out = Buffer::<64>::default();
    super::super::run("gdt 0x1000", &mut out);
    assert!(out.as_str().starts_with("gdt: no descriptor 4096 (0-"));
}

#[test_case]
fn gdt_refuses_a_bad_index_or_two() {
    for line in ["gdt x", "gdt -1", "gdt 0x", "gdt 1 2"] {
        let mut out = Buffer::<64>::default();
        super::super::run(line, &mut out);
        assert_eq!(out.as_str(), "usage: gdt [index]\n", "{line}");
    }
}

#[test_case]
fn panic_warn_reports_a_kernel_error_and_returns() {
    let mut out = Buffer::<64>::default();
    super::super::run("panic warn", &mut out);
    assert_eq!(out.as_str(), "");
    let line = last_printed_line().map(|cell| cell.byte);
    assert!(line.starts_with(b"kernel error: requested from the Shell "));
    for line in ["panic x", "panic warn x"] {
        let mut out = Buffer::<64>::default();
        super::super::run(line, &mut out);
        assert_eq!(out.as_str(), "usage: panic [warn]\n", "{line}");
    }
}

#[test_case]
static PANIC_RAISES_A_KERNEL_PANIC: ShouldPanic = ShouldPanic {
    name: "kernel::shell::commands::debug::panic_raises_a_kernel_panic",
    test: || super::super::run("panic", &mut Buffer::<64>::default()),
    check: || {
        let message = b"kernel panic: requested from the Shell at ";
        assert!((0..HEIGHT).any(|row| vga_bytes_of_row(row).starts_with(message)));
    },
};
