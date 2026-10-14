#![no_std]
#![no_main]

mod arch;
mod drivers;

use core::panic::PanicInfo;

/// Rust entry point, called by the Boot stub once a stack is set up.
#[unsafe(no_mangle)]
pub extern "C" fn kmain() -> ! {
    drivers::vga::write_at(0, 0, b"42");
    arch::x86::halt_forever()
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    arch::x86::halt_forever()
}
