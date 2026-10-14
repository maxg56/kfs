//! Kernel panics: what the Kernel shows before it stops for good.

use core::panic::PanicInfo;
#[cfg(not(test))]
use core::sync::atomic::{AtomicBool, Ordering};

use crate::terminal;

#[cfg(not(test))]
static PANICKING: AtomicBool = AtomicBool::new(false);

/// The Kernel's panic handler: shows the panic, then halts with interrupts off.
#[cfg(not(test))]
pub fn handle(info: &PanicInfo) -> ! {
    crate::arch::x86::disable_interrupts();
    // A panic while showing the panic would otherwise come back here until the stack overflows.
    if !PANICKING.swap(true, Ordering::Relaxed) {
        // SAFETY: the CPU halts right after, so nothing interrupted by the panic resumes.
        unsafe { show(info) };
    }
    crate::arch::x86::halt_forever()
}

/// Prints the panic's message and source location in red on the Active Terminal.
///
/// # Safety
///
/// Whatever was using the Active Terminal when the panic hit must never resume.
pub unsafe fn show(info: &PanicInfo) {
    let message = info.message();
    // SAFETY: forwarded from the caller.
    unsafe {
        match info.location() {
            Some(location) => {
                terminal::print_panic(format_args!("kernel panic at {location}: {message}"))
            }
            None => terminal::print_panic(format_args!("kernel panic: {message}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::terminal;
    use crate::testing::ShouldPanic;

    /// The last line printed on the VGA buffer is the panic, in red, naming this file.
    fn shows_in_red(message: &[u8]) {
        let line = terminal::last_printed_line();
        let text = line.map(|cell| cell.byte);
        let prefix = b"kernel panic at ";
        let location = file!().as_bytes();
        assert!(text.starts_with(prefix), "no panic on the last line");
        assert!(text[prefix.len()..].starts_with(location), "wrong location");
        assert!(
            text.windows(message.len()).any(|w| w == message),
            "message missing"
        );
        let red = terminal::PANIC_COLOR;
        assert!(
            line.iter()
                .all(|cell| cell.color == red || cell.byte == b' ')
        );
        assert_eq!(line[0].color, red);
    }

    #[test_case]
    static A_DELIBERATE_PANIC_IS_SHOWN_IN_RED: ShouldPanic = ShouldPanic {
        name: "kernel::panic::a_deliberate_panic_is_shown_in_red",
        test: || panic!("deliberate panic {}", 42),
        check: || shows_in_red(b": deliberate panic 42"),
    };

    #[test_case]
    static A_PANIC_HOLDING_THE_TERMINAL_LOCK_STILL_SHOWS: ShouldPanic = ShouldPanic {
        name: "kernel::panic::a_panic_holding_the_terminal_lock_still_shows",
        test: || terminal::with_lock_held(|| panic!("panic under the lock")),
        check: || shows_in_red(b": panic under the lock"),
    };
}
