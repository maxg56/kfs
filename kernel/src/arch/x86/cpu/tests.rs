use super::*;
use crate::arch::x86::port::{inb, outb};

const PIC1_DATA: u16 = 0x21;
const PIC2_DATA: u16 = 0xA1;

/// Runs `f` with every IRQ masked at the PICs, then restores their masks and leaves
/// interrupts off. The PICs aren't remapped in a test build, so an IRQ0 that got through
/// `sti` would land on vector 8 (#DF).
pub fn with_irqs_masked(f: impl FnOnce()) {
    // SAFETY: the PICs' data ports only hold the IRQ masks; they are put back below.
    let (master, slave) = unsafe { (inb(PIC1_DATA), inb(PIC2_DATA)) };
    // SAFETY: masking every IRQ stops no code from running, it only holds devices back.
    unsafe {
        outb(PIC1_DATA, 0xFF);
        outb(PIC2_DATA, 0xFF);
    }
    f();
    disable_interrupts();
    // SAFETY: restores the masks read above.
    unsafe {
        outb(PIC1_DATA, master);
        outb(PIC2_DATA, slave);
    }
}

#[test_case]
fn interrupts_enabled_follows_cli_and_sti() {
    with_irqs_masked(|| {
        enable_interrupts();
        assert!(interrupts_enabled());
        disable_interrupts();
        assert!(!interrupts_enabled());
    });
}

#[test_case]
fn without_interrupts_runs_with_if_clear_and_restores_it_set() {
    with_irqs_masked(|| {
        enable_interrupts();
        let inside = without_interrupts(interrupts_enabled);
        assert!(!inside);
        assert!(interrupts_enabled());
    });
}

#[test_case]
fn without_interrupts_restores_it_clear() {
    with_irqs_masked(|| {
        disable_interrupts();
        let inside = without_interrupts(interrupts_enabled);
        assert!(!inside);
        assert!(!interrupts_enabled());
    });
}

#[test_case]
fn nested_without_interrupts_enable_only_at_the_outermost_exit() {
    with_irqs_masked(|| {
        enable_interrupts();
        without_interrupts(|| {
            without_interrupts(|| {});
            assert!(!interrupts_enabled());
        });
        assert!(interrupts_enabled());
    });
}

#[test_case]
fn without_interrupts_returns_the_closures_value() {
    assert_eq!(without_interrupts(|| 7), 7);
}
