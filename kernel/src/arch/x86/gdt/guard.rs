//! The guard that keeps the table off the Multiboot information and the Kernel.

use core::ops::Range;

/// Bytes of the Multiboot v1 information structure, through its last (framebuffer) field.
const MULTIBOOT_INFO_SIZE: u32 = 0x74;

/// Where GRUB loads the Kernel image (linker.ld); it runs up from there.
const KERNEL_START: u32 = 0x10_0000;

/// What a table at `gdt` would overwrite, if anything, given the Multiboot information
/// structure's address.
pub(super) fn conflict(gdt: Range<u32>, multiboot_info: u32) -> Option<&'static str> {
    let info = multiboot_info..multiboot_info.saturating_add(MULTIBOOT_INFO_SIZE);
    if overlaps(&gdt, &info) {
        Some("kfs: the GDT at 0x800 would overwrite the Multiboot info")
    } else if overlaps(&gdt, &(KERNEL_START..u32::MAX)) {
        Some("kfs: the GDT at 0x800 would overwrite the Kernel")
    } else {
        None
    }
}

fn overlaps(a: &Range<u32>, b: &Range<u32>) -> bool {
    a.start < b.end && b.start < a.end
}

#[cfg(test)]
mod tests;
