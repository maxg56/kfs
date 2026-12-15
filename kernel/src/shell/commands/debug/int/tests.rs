use crate::drivers::vga::HEIGHT;
use crate::terminal::{last_printed_line, vga_bytes_of_row};
use crate::testing::{Buffer, ShouldPanic};

fn run(line: &str) -> Buffer<256> {
    let mut out = Buffer::default();
    super::super::super::run(line, &mut out);
    out
}

#[test_case]
fn int_3_reports_a_breakpoint_and_returns() {
    let out = run("int 3");
    assert_eq!(out.as_str(), "");
    let line = last_printed_line().map(|cell| cell.byte);
    assert!(line.starts_with(b"kernel error: #BP breakpoint at 0x"));
}

#[test_case]
fn int_refuses_a_vector_outside_its_list() {
    for line in [
        "int", "int 1", "int 14", "int 33", "int 0x80", "int x", "int 3 3",
    ] {
        assert_eq!(run(line).as_str(), "usage: int <0|3|4|6|13>\n", "{line}");
    }
}

fn shows_a_panic(message: &[u8]) {
    let shown = |row| {
        let bytes = vga_bytes_of_row(row);
        bytes.starts_with(b"kernel panic: ") && bytes[14..].starts_with(message)
    };
    assert!((0..HEIGHT).any(shown));
}

#[test_case]
static INT_0_IS_A_DIVIDE_ERROR_PANIC: ShouldPanic = ShouldPanic {
    name: "kernel::shell::commands::debug::int::int_0_is_a_divide_error_panic",
    test: || super::super::super::run("int 0", &mut Buffer::<64>::default()),
    check: || shows_a_panic(b"#DE divide error"),
};

#[test_case]
static INT_6_IS_AN_INVALID_OPCODE_PANIC: ShouldPanic = ShouldPanic {
    name: "kernel::shell::commands::debug::int::int_6_is_an_invalid_opcode_panic",
    test: || super::super::super::run("int 6", &mut Buffer::<64>::default()),
    check: || shows_a_panic(b"#UD invalid opcode"),
};

#[test_case]
static INT_13_IS_A_GENERAL_PROTECTION_PANIC: ShouldPanic = ShouldPanic {
    name: "kernel::shell::commands::debug::int::int_13_is_a_general_protection_panic",
    test: || super::super::super::run("int 13", &mut Buffer::<64>::default()),
    check: || shows_a_panic(b"#GP general protection"),
};
