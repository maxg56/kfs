//! Raising an IRQ's vector by software, for tests: `int` takes an immediate, so one arm
//! per IRQ.

use core::arch::asm;

/// Runs `int 0x20 + irq` as the CPU would for an IRQ the PIC forwarded: the stub, the
/// callbacks and the EOI, with the PIC's mask register left out of it.
pub fn raise_irq(irq: u8) {
    macro_rules! arms {
        ($($irq:literal => $vector:literal),*) => {
            match irq {
                // SAFETY: the vector has a gate to a stub that saves and restores every
                // register and returns right after the `int`.
                $($irq => unsafe { asm!(concat!("int ", $vector)) },)*
                _ => panic!("no IRQ {irq}"),
            }
        };
    }
    arms!(0 => 32, 1 => 33, 2 => 34, 3 => 35, 4 => 36, 5 => 37, 6 => 38, 7 => 39,
        8 => 40, 9 => 41, 10 => 42, 11 => 43, 12 => 44, 13 => 45, 14 => 46, 15 => 47);
}
