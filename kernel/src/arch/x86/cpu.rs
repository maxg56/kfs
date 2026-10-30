//! CPU instructions: masking interrupts, halting and reading control registers.

use core::arch::asm;

/// CR0's Write Protect bit: ring 0 honours read-only pages too.
#[cfg_attr(not(test), allow(dead_code))]
pub const CR0_WP: u32 = 1 << 16;
/// CR0's Paging bit.
#[cfg_attr(not(test), allow(dead_code))]
pub const CR0_PG: u32 = 1 << 31;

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

/// CR0: protection, paging and write-protect bits.
#[cfg_attr(not(test), allow(dead_code))]
pub fn cr0() -> u32 {
    let cr0;
    // SAFETY: reading CR0 has no side effect.
    unsafe { asm!("mov {}, cr0", out(reg) cr0, options(nomem, nostack, preserves_flags)) };
    cr0
}

/// CR3: the physical address of the Page Directory in use.
#[cfg_attr(not(test), allow(dead_code))]
pub fn cr3() -> u32 {
    let cr3;
    // SAFETY: reading CR3 has no side effect.
    unsafe { asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack, preserves_flags)) };
    cr3
}
