#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(crate::testing::runner)]
#![reexport_test_harness_main = "test_main"]

mod arch;
mod banner;
mod drivers;
mod panic;
mod shell;
mod stack;
mod sync;
mod terminal;
#[cfg(test)]
mod testing;

use core::panic::PanicInfo;

use drivers::keyboard::Key;
use shell::Shell;

/// The value a Multiboot (v1) loader leaves in EAX when it hands over control.
const MULTIBOOT_BOOTLOADER_MAGIC: u32 = 0x2BAD_B002;

/// Rust entry point, called by the Boot stub once a stack is set up.
///
/// `info` is the physical address of the Multiboot information structure; only the
/// GDT's placement check uses it until memory management (KFS-3).
#[unsafe(no_mangle)]
pub extern "C" fn kmain(magic: u32, info: u32) -> ! {
    if magic != MULTIBOOT_BOOTLOADER_MAGIC {
        refuse("kfs: not booted by a Multiboot loader");
    }
    // Before anything that could fault, leave GRUB's GDT for ours.
    if let Err(reason) = arch::x86::gdt::init(info) {
        refuse(reason);
    }
    terminal::init();

    // The test harness never returns, so test builds don't reach the loop below.
    #[cfg(test)]
    test_main();

    banner::show();
    let mut shell = Shell::new();
    shell.prompt_once();
    // Until interrupts exist (KFS-4), poll the keyboard and act on what is typed.
    loop {
        match drivers::keyboard::next_key() {
            Some(key) => dispatch(&mut shell, key),
            None => core::hint::spin_loop(),
        }
    }
}

/// Stops the boot: shows why on the Terminal, or fails the test run.
fn refuse(reason: &str) -> ! {
    terminal::init();
    kprintln!("{}", reason);
    #[cfg(test)]
    testing::abort(reason);
    #[cfg(not(test))]
    arch::x86::halt_forever();
}

/// Acts on a key press: F12 dumps and traces the Kernel stack, then the Shell shows its
/// prompt again; every other key goes to the Shell. Runs with no lock held, so what it
/// calls may print.
fn dispatch(shell: &mut Shell, key: Key) {
    match key {
        Key::Function(12) => {
            // On a fresh line, so the output fits the VGA buffer; a Terminal never fails a write.
            use core::fmt::Write as _;
            let mut out = terminal::Writer;
            let _ = out
                .write_str("\n")
                .and_then(|()| stack::dump(&mut out))
                .and_then(|()| stack::trace(&mut out));
            drop(out);
            shell.redraw();
        }
        _ => shell.key(key),
    }
}

#[test_case]
fn f12_prints_the_stack_dump_and_trace_then_the_prompt() {
    use drivers::vga::{HEIGHT, hardware_cursor, read_at};
    dispatch(&mut Shell::new(), Key::Function(12)); // a deadlock would hang here until KFS_TEST_TIMEOUT
    let shown = |text: &[u8]| {
        (0..HEIGHT).any(|row| (0..text.len()).all(|col| read_at(row, col).byte == text[col]))
    };
    assert!(shown(b"ESP 0x"), "no dump header on the VGA buffer");
    assert!(shown(b"#0 ret=0x"), "no trace on the VGA buffer");
    let (row, col) = hardware_cursor();
    assert_eq!(col, 5);
    assert!((0..col).map(|col| read_at(row, col).byte).eq(*b"kfs> "));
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
