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
mod signal;
mod stack;
mod symbols;
mod sync;
mod syscall;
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
    // The PIC, the IDT and the terminals are set: the PIT's callback (IRQ0) counts the Ticks
    // and the keyboard's (IRQ1) queues the keys, then interrupts go on. Every other IRQ
    // stays masked.
    drivers::pit::init();
    drivers::keyboard::init();
    interrupts::enable();
    // IRQ1 produces the keys; the loop only consumes them. It drains the queue, then waits
    // for the next interrupt. The check and the wait are one step with interrupts off in
    // between (`sti; hlt`), so a key that lands after the check isn't missed.
    loop {
        while let Some(key) = drivers::keyboard::next_key() {
            input::dispatch(&mut shell, key);
        }
        // After the keys, which may raise Signals; before the wait, which a pending one skips.
        signal::deliver();
        // Last: a command or a Signal's callback may have called `write`.
        syscall::drain();
        arch::x86::wait_for_interrupt_unless(work_pending);
    }
}

/// Whether the `kmain` loop still has something to do: it runs with interrupts off, right
/// before the loop would sleep, so whatever an interrupt left for the loop must show here.
fn work_pending() -> bool {
    drivers::keyboard::has_key() || signal::pending() || syscall::output_pending()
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
