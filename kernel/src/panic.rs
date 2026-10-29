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
mod tests;
