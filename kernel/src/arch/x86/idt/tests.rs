use core::fmt::Write as _;

use super::*;
use crate::arch::x86::eflags;
use crate::terminal::{self, last_printed_line};
use crate::testing::Buffer;

/// EFLAGS' Interrupt Flag.
const IF: u32 = 1 << 9;

#[test_case]
fn gates_encode_to_their_known_descriptors() {
    assert_eq!(Gate::ABSENT.0, 0);
    assert_eq!(Gate::new(0x1234_5678, 0x08, 0x8E).0, 0x1234_8E00_0008_5678);
    assert_eq!(
        Gate::new(0xC010_0ABC, KERNEL_CODE, INTERRUPT_GATE).0,
        0xC010_8E00_0008_0ABC
    );
}

#[test_case]
fn the_idtr_points_at_the_table() {
    // kmain called `init` before the tests ran.
    let Idtr { limit, base } = sidt();
    assert_eq!(base, IDT.lock().as_ptr() as u32);
    assert_eq!(limit, 256 * 8 - 1);
}

#[test_case]
fn only_the_exceptions_have_gates_to_their_stubs() {
    let idt = IDT.lock();
    for (gate, &stub) in idt.iter().zip(stubs::addresses()) {
        assert_eq!(*gate, Gate::new(stub, KERNEL_CODE, INTERRUPT_GATE));
    }
    assert!(idt[EXCEPTIONS..].iter().all(|&gate| gate == Gate::ABSENT));
}

#[test_case]
fn interrupts_stay_off() {
    assert_eq!(eflags() & IF, 0);
}

#[test_case]
fn int3_is_a_kernel_error_and_resumes_with_the_registers_kept() {
    let values = [0x1111_1111, 0x2222_2222, 0x3333_3333];
    let [mut eax, mut ecx, mut edx] = values;
    let (moved, next): (u32, u32);
    // SAFETY: `int3` goes to the #BP stub, which restores every register and returns
    // right after it; the stack is as it was.
    unsafe {
        asm!(
            "mov {moved}, esp",
            "lea {next}, [2f]",
            "int3",
            "2:",
            "sub {moved}, esp",
            moved = out(reg) moved,
            next = out(reg) next,
            inout("eax") eax,
            inout("ecx") ecx,
            inout("edx") edx,
        )
    };
    // The two registers left hold ESP and the resume address across the `int3`.
    assert_eq!([eax, ecx, edx], values);
    assert_eq!(moved, 0);
    let mut expected = Buffer::<80>::default();
    let _ = write!(
        expected,
        "kernel error: #BP breakpoint at {:#010x} ",
        next - 1
    );
    let line = last_printed_line();
    assert!(
        line.map(|cell| cell.byte)
            .starts_with(expected.as_str().as_bytes())
    );
    assert_eq!(line[0].color, terminal::ERROR_COLOR);
}
