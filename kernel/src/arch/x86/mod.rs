//! The only module allowed to contain inline assembly.

pub mod gdt;
pub mod port;

use core::arch::asm;

/// Masks maskable interrupts on this CPU.
#[cfg_attr(test, allow(dead_code))]
pub fn disable_interrupts() {
    // SAFETY: `cli` only stops this CPU from taking maskable interrupts.
    unsafe { asm!("cli", options(nomem, nostack)) };
}

/// Disables interrupts and halts the CPU for good.
pub fn halt_forever() -> ! {
    loop {
        // SAFETY: `cli; hlt` only stops this CPU; nothing is left to run.
        unsafe { asm!("cli", "hlt", options(nomem, nostack)) };
    }
}
