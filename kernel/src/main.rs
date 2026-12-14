//! kfs: a 32-bit x86 Kernel booted by GRUB (Multiboot), with its own GDT, paging and a debug Shell.
//!
//! See `docs/overview.md` for the module map and `docs/adr/` for the decisions.

#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(crate::testing::runner)]
#![reexport_test_harness_main = "test_main"]
#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]

extern crate alloc;

mod arch;
mod banner;
mod drivers;
mod input;
mod interrupts;
mod memory;
mod multiboot;
mod panic;
mod shell;
mod stack;
mod symbols;
mod sync;
mod terminal;
#[cfg(test)]
mod testing;

use core::panic::PanicInfo;

use shell::Shell;

const MULTIBOOT_BOOTLOADER_MAGIC: u32 = 0x2BAD_B002;

/// `info` is the physical address of the Multiboot information structure: the GDT's
/// placement check and the Memory map read it.
#[unsafe(no_mangle)]
pub extern "C" fn kmain(magic: u32, info: u32) -> ! {
    if magic != MULTIBOOT_BOOTLOADER_MAGIC {
        refuse("kfs: not booted by a Multiboot loader");
    }
    // Before anything that could fault, leave GRUB's GDT for ours.
    if let Err(reason) = arch::x86::gdt::init(info) {
        refuse(reason);
    }
    // From here a CPU exception is a Kernel panic, not a silent reboot.
    arch::x86::idt::init();
    // Move the IRQs off the Exception vectors before any `sti`; they stay masked until a
    // callback is registered.
    arch::x86::pic::init();
    if let Err(reason) = multiboot::read(info).and_then(|map| memory::init(&map)) {
        refuse(reason);
    }
    terminal::init();

    // The test harness never returns, so test builds don't reach the loop below.
    #[cfg(test)]
    test_main();

    banner::show();
    let mut shell = Shell::new();
    shell.prompt_once();
    // The PIC, the IDT and the terminals are set. Every IRQ is still masked: nobody has
    // registered a callback yet, the keyboard (IRQ1) least of all.
    interrupts::enable();
    // The loop is still the keyboard's producer: it polls, then acts on every queued key.
    // A later change moves `poll` to IRQ1 and waits with `hlt`.
    loop {
        drivers::keyboard::poll();
        while let Some(key) = drivers::keyboard::next_key() {
            input::dispatch(&mut shell, key);
        }
        core::hint::spin_loop();
    }
}

fn refuse(reason: &str) -> ! {
    terminal::init();
    kprintln!("{}", reason);
    #[cfg(test)]
    testing::abort(reason);
    #[cfg(not(test))]
    arch::x86::halt_forever();
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    panic::handle(info)
}
