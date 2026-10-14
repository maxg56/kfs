//! The only module allowed to contain inline assembly.

pub mod port;

use core::arch::asm;

/// Disables interrupts and halts the CPU for good.
pub fn halt_forever() -> ! {
    loop {
        // SAFETY: `cli; hlt` only stops this CPU; nothing is left to run.
        unsafe { asm!("cli", "hlt", options(nomem, nostack)) };
    }
}
