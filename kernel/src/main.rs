#![no_std]
#![no_main]

mod arch;
mod drivers;

use core::panic::PanicInfo;

/// The value a Multiboot (v1) loader leaves in EAX when it hands over control.
const MULTIBOOT_BOOTLOADER_MAGIC: u32 = 0x2BAD_B002;

/// Rust entry point, called by the Boot stub once a stack is set up.
///
/// `_info` is the physical address of the Multiboot information structure;
/// nothing reads it until memory management (KFS-3).
#[unsafe(no_mangle)]
pub extern "C" fn kmain(magic: u32, _info: u32) -> ! {
    drivers::vga::clear();
    if magic != MULTIBOOT_BOOTLOADER_MAGIC {
        drivers::vga::write_at(0, 0, b"kfs: not booted by a Multiboot loader");
        arch::x86::halt_forever();
    }
    drivers::vga::write_at(0, 0, b"42");
    arch::x86::halt_forever()
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    arch::x86::halt_forever()
}
