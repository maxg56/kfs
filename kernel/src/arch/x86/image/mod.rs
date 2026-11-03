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
    // Bracket the Symbol table (boot/symbols.asm).
    static symbol_table_start: u8;
    static symbol_table_end: u8;
}

/// The image's physical bounds, .bss included.
pub fn kernel_image() -> Range<u32> {
    &raw const kernel_start as u32..&raw const kernel_end as u32
}

/// The Symbol table's bytes: empty in a build made without symbols (see `symbols`).
pub fn symbol_table() -> &'static [u8] {
    let start = &raw const symbol_table_start;
    let len = &raw const symbol_table_end as usize - start as usize;
    // SAFETY: the linker places `start..start + len` in .rodata, inside the image: mapped
    // for the Kernel's whole run, read-only and fully initialised (the bytes of the file
    // boot/symbols.asm includes), and any bits are valid bytes.
    unsafe { core::slice::from_raw_parts(start, len) }
}

/// Physical address of the Boot stub's Page Directory.
#[cfg_attr(not(test), allow(dead_code))] // read by the tests
pub fn boot_directory() -> u32 {
    &raw const boot_page_directory as u32 - KERNEL_VMA
}

/// End of conventional memory: the VGA buffer and the BIOS follow, up to 1 MiB.
pub const CONVENTIONAL_END: u32 = 0xA_0000;

/// Calls `f` on the `len` physical bytes at `addr`, or returns `None` if they aren't all
/// in conventional memory (`0x1..CONVENTIONAL_END`), where the loader leaves its data.
pub fn with_identity<R>(addr: u32, len: u32, f: impl FnOnce(&[u8]) -> R) -> Option<R> {
    let end = addr.checked_add(len)?;
    if addr == 0 || end > CONVENTIONAL_END {
        return None;
    }
    // SAFETY: `addr..end` is non-null and in the identity-mapped first MiB, so its virtual
    // address is its physical one. Conventional memory holds the BIOS data, the GDT (written
    // once, before anything reads here) and the loader's data: nothing writes it while the
    // slice lives (during `f`), and any bits are valid bytes.
    Some(f(unsafe {
        core::slice::from_raw_parts(addr as *const u8, len as usize)
    }))
}

#[cfg(test)]
mod tests;
