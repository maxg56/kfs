//! Where the Kernel image lives: linker.ld relates its physical and virtual addresses.

use core::ops::Range;

/// Virtual address of physical 0: the image runs at its physical address plus this (ADR 0006).
#[cfg_attr(not(test), allow(dead_code))]
pub const KERNEL_VMA: u32 = 0xC000_0000;

unsafe extern "C" {
    // Set by linker.ld and the Boot stub; only their addresses mean anything.
    static kernel_start: u8;
    static kernel_end: u8;
    static boot_page_directory: u8;
}

/// The image's physical bounds, .bss included.
pub fn kernel_image() -> Range<u32> {
    &raw const kernel_start as u32..&raw const kernel_end as u32
}

/// Physical address of the Boot stub's Page Directory.
#[cfg_attr(not(test), allow(dead_code))] // read by the tests until the Kernel builds its own
pub fn boot_directory() -> u32 {
    &raw const boot_page_directory as u32 - KERNEL_VMA
}

#[cfg(test)]
mod tests;
