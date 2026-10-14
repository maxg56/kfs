#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(crate::testing::runner)]
#![reexport_test_harness_main = "test_main"]

mod arch;
mod drivers;
#[cfg(test)]
mod testing;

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
        const MESSAGE: &str = "kfs: not booted by a Multiboot loader";
        drivers::vga::write_at(0, 0, MESSAGE.as_bytes());
        #[cfg(test)]
        testing::abort(MESSAGE);
        #[cfg(not(test))]
        arch::x86::halt_forever();
    }

    #[cfg(test)]
    test_main();

    drivers::vga::write_at(0, 0, b"42");
    arch::x86::halt_forever()
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    arch::x86::halt_forever()
}

#[cfg(test)]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    testing::panic(info)
}
