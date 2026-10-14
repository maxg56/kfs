#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(crate::testing::runner)]
#![reexport_test_harness_main = "test_main"]

mod arch;
mod banner;
mod drivers;
mod panic;
mod sync;
mod terminal;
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
    terminal::init();
    if magic != MULTIBOOT_BOOTLOADER_MAGIC {
        const MESSAGE: &str = "kfs: not booted by a Multiboot loader";
        kprintln!("{}", MESSAGE);
        #[cfg(test)]
        testing::abort(MESSAGE);
        #[cfg(not(test))]
        arch::x86::halt_forever();
    }

    // The test harness never returns, so test builds don't reach the loop below.
    #[cfg(test)]
    test_main();

    banner::show();
    // Until interrupts exist (KFS-4), poll the keyboard and echo what is typed.
    loop {
        match drivers::keyboard::next_key() {
            Some(key) => terminal::echo(key),
            None => core::hint::spin_loop(),
        }
    }
}

#[cfg(not(test))]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    panic::handle(info)
}

#[cfg(test)]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    testing::panic(info)
}
