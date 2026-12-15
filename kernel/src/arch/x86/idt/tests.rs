use core::fmt::Write as _;

use super::decode::GateKind;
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
fn the_exceptions_and_the_irqs_have_gates_to_their_stubs() {
    let idt = IDT.lock();
    for (gate, &stub) in idt.iter().zip(stubs::addresses()) {
        assert_eq!(*gate, Gate::new(stub, KERNEL_CODE, INTERRUPT_GATE));
    }
    assert!(
        (VECTORS..GATES)
            .filter(|&vector| vector != SYSCALL_VECTOR)
            .all(|vector| idt[vector] == Gate::ABSENT)
    );
}

#[test_case]
fn the_irq_gates_read_back_from_the_idtr_as_0x8e_kernel_code_gates() {
    let base = sidt().base as *const u64;
    for vector in EXCEPTIONS..VECTORS {
        // SAFETY: the IDTR points at the 256-gate table, and `vector` is inside it.
        let raw = unsafe { base.add(vector).read_volatile() };
        assert_eq!(raw >> 40 & 0xFF, 0x8E, "vector {vector}");
        assert_eq!(raw >> 16 & 0xFFFF, KERNEL_CODE as u64, "vector {vector}");
        let stub = (raw & 0xFFFF | raw >> 48 << 16) as u32;
        assert_eq!(stub, stubs::addresses()[vector], "vector {vector}");
    }
}

#[test_case]
fn an_empty_slot_loads_nothing_and_a_stored_handler_loads_back() {
    fn handler(_: &mut InterruptFrame) {}
    let slot = HandlerSlot::new();
    assert!(slot.load().is_none());
    slot.store(Some(handler));
    assert!(
        slot.load()
            .is_some_and(|h| core::ptr::fn_addr_eq(h, handler as Handler))
    );
    slot.store(None);
    assert!(slot.load().is_none());
}

#[test_case]
fn an_irq_callback_returns_with_the_registers_kept() {
    fn nothing(_: &mut InterruptFrame) {}
    crate::interrupts::register(6, nothing);
    let values = [0x1111_1111, 0x2222_2222, 0x3333_3333];
    let [mut eax, mut ecx, mut edx] = values;
    let moved: u32;
    // SAFETY: `int 0x26` goes to IRQ 6's stub, which restores every register and returns
    // right after it; the stack is as it was.
    unsafe {
        asm!(
            "mov {moved}, esp",
            "int 0x26",
            "sub {moved}, esp",
            moved = out(reg) moved,
            inout("eax") eax,
            inout("ecx") ecx,
            inout("edx") edx,
        )
    };
    crate::interrupts::unregister(6);
    assert_eq!([eax, ecx, edx], values);
    assert_eq!(moved, 0);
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

#[test_case]
fn the_syscall_gate_is_a_0xee_kernel_code_gate_and_the_vectors_between_stay_absent() {
    let base = sidt().base as *const u64;
    // SAFETY: the IDTR points at the 256-gate table, and the vector is inside it.
    let raw = unsafe { base.add(SYSCALL_VECTOR).read_volatile() };
    assert_eq!(raw >> 40 & 0xFF, 0xEE);
    assert_eq!(raw >> 45 & 3, 3, "DPL");
    assert_eq!(raw >> 16 & 0xFFFF, KERNEL_CODE as u64);
    assert_eq!((raw & 0xFFFF | raw >> 48 << 16) as u32, stubs::syscall());
    let idt = IDT.lock();
    assert_eq!(
        idt[SYSCALL_VECTOR],
        Gate::new(stubs::syscall(), KERNEL_CODE, SYSCALL_GATE)
    );
}

#[test_case]
fn gate_reads_the_live_table_and_the_absent_vectors_are_none() {
    let gate = gate(33).unwrap();
    assert_eq!(gate.offset, stubs::addresses()[33]);
    assert_eq!(gate.selector, KERNEL_CODE);
    assert_eq!((gate.kind, gate.dpl), (GateKind::Interrupt, 0));
    assert_eq!(super::gate(255), None);
}

unsafe extern "C" {
    // Labels of the stubs, which the Symbol table names the gates' handlers by.
    static interrupt_stub_0: u8;
    static interrupt_stub_14: u8;
    static interrupt_stub_33: u8;
    static interrupt_stub_47: u8;
    static interrupt_common: u8;
}

#[test_case]
fn each_stub_has_a_named_label_at_its_gate_address() {
    // Only the labels' addresses are taken, never their contents.
    let labels = [
        (0, &raw const interrupt_stub_0),
        (14, &raw const interrupt_stub_14),
        (33, &raw const interrupt_stub_33),
        (47, &raw const interrupt_stub_47),
    ];
    for (vector, label) in labels {
        assert_eq!(
            gate(vector).unwrap().offset,
            label as u32,
            "vector {vector}"
        );
    }
    // The common stub follows the last one, so a trace through it is named too.
    assert!(&raw const interrupt_common as u32 > labels[3].1 as u32);
}
