use core::arch::asm;
use core::fmt::Write as _;
use core::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::drivers::vga::HEIGHT;
use crate::terminal::vga_bytes_of_row;
use crate::testing::{Buffer, ShouldPanic};

/// Kernel space no test maps.
const UNMAPPED: u32 = 0xD800_0000;
/// In `.rodata`, which the Kernel maps read-only.
static READ_ONLY: u32 = 42;

/// `read_unmapped`'s EBP, and the address of its faulting instruction.
static FAULT_EBP: AtomicU32 = AtomicU32::new(0);
static FAULT_EIP: AtomicU32 = AtomicU32::new(0);

fn message(error_code: u32) -> Buffer<80> {
    let mut out = Buffer::default();
    let _ = write!(out, "{}", PageFault(0x0020_0000, error_code));
    out
}

#[test_case]
fn a_page_fault_names_its_address_and_decodes_its_error_code() {
    let cases = [
        (0b00000, "read, not present, supervisor"),
        (0b00011, "write, present, supervisor"),
        (0b00101, "read, present, user"),
        (0b01001, "read, present, supervisor, reserved bit"),
        (0b10100, "fetch, not present, user"),
    ];
    for (code, decoded) in cases {
        let text = message(code);
        let text = text.as_str();
        assert_eq!(&text[..26], "page fault at 0x00200000: ");
        assert_eq!(&text[26..], decoded);
    }
}

/// The lowest row of the VGA buffer showing a Kernel panic's message.
fn panic_row() -> usize {
    (0..HEIGHT)
        .rev()
        .find(|&row| vga_bytes_of_row(row).starts_with(b"kernel panic: "))
        .expect("no panic on the VGA buffer")
}

/// Row `row` of the VGA buffer, from column `col`, starts with `expected`.
fn shows_at(row: usize, col: usize, expected: fmt::Arguments) {
    let mut text = Buffer::<80>::default();
    let _ = text.write_fmt(expected);
    assert!(vga_bytes_of_row(row)[col..].starts_with(text.as_str().as_bytes()));
}

/// Reads [`UNMAPPED`], first saving its EBP and the faulting instruction's address.
#[inline(never)]
fn read_unmapped() {
    FAULT_EBP.store(x86::ebp() as u32, Ordering::Relaxed);
    // SAFETY: the read faults; the #PF handler never resumes it (a Kernel panic).
    unsafe {
        asm!(
            "lea {tmp}, [2f]",
            "mov [{eip}], {tmp}",
            "2:",
            "mov {tmp}, [{addr}]",
            tmp = out(reg) _,
            eip = in(reg) FAULT_EIP.as_ptr(),
            addr = in(reg) UNMAPPED,
        )
    };
}

#[test_case]
static READING_AN_UNMAPPED_PAGE_IS_A_KERNEL_PANIC: ShouldPanic = ShouldPanic {
    name: "kernel::arch::x86::idt::handler::reading_an_unmapped_page_is_a_kernel_panic",
    test: read_unmapped,
    check: || {
        let row = panic_row();
        let (ebp, eip) = (
            FAULT_EBP.load(Ordering::Relaxed),
            FAULT_EIP.load(Ordering::Relaxed),
        );
        shows_at(
            row,
            14,
            format_args!("page fault at {UNMAPPED:#010x}: read, not present, supervisor"),
        );
        shows_at(row + 2, 13, format_args!("EBP={ebp:08x} EIP={eip:08x}"));
        shows_at(row + 3, 13, format_args!("CR2={UNMAPPED:08x}"));
        // The trace starts in the function that faulted, not in the stub or the handler.
        shows_at(row + 4, 18, format_args!("ebp={ebp:#010x}"));
    },
};

#[test_case]
static WRITING_TO_RODATA_IS_A_KERNEL_PANIC: ShouldPanic = ShouldPanic {
    name: "kernel::arch::x86::idt::handler::writing_to_rodata_is_a_kernel_panic",
    // SAFETY: the write faults (CR0.WP) and the #PF handler never resumes it.
    test: || unsafe {
        asm!("mov dword ptr [{}], 0", in(reg) &raw const READ_ONLY);
    },
    check: || {
        let row = panic_row();
        let address = &raw const READ_ONLY as u32;
        shows_at(
            row,
            14,
            format_args!("page fault at {address:#010x}: write, present, supervisor"),
        );
        shows_at(row + 3, 13, format_args!("CR2={address:08x}"));
    },
};
