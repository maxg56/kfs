mod context;

use core::fmt::{self, Write as _};
use core::panic::PanicInfo;

use crate::terminal::PanicWriter;

pub use context::Context;

/// A Kernel panic: shows `reason` and `ctx` (see [`show`]), then halts with interrupts
/// off. For exception handlers and internal errors; `panic!` comes here too.
#[cfg(not(test))]
pub fn fatal(reason: impl fmt::Display, ctx: &Context) -> ! {
    use crate::arch::x86;
    use core::sync::atomic::{AtomicBool, Ordering};

    static PANICKING: AtomicBool = AtomicBool::new(false);
    x86::disable_interrupts();
    // A panic while showing the panic would otherwise come back here until the stack overflows.
    if !PANICKING.swap(true, Ordering::Relaxed) {
        // SAFETY: the CPU halts right after, so nothing interrupted by the panic resumes.
        unsafe { show(reason, ctx) };
    }
    x86::halt_forever()
}

/// In a test build, a Kernel panic (from `panic!` or an exception alike) goes to the test
/// runner, which shows it the same way, then checks or fails the test.
#[cfg(test)]
pub use crate::testing::fatal;

/// Entry point of the Kernel's `#[panic_handler]`: reports the panic `info` through
/// [`fatal`] with the caller's registers, and never returns.
pub fn handle(info: &PanicInfo) -> ! {
    fatal(Reason(info), &Context::current())
}

/// A `panic!`'s message and where it was called: `<message> at <file:line:col>`.
pub struct Reason<'a>(pub &'a PanicInfo<'a>);

impl fmt::Display for Reason<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.0.message())?;
        match self.0.location() {
            Some(location) => write!(f, " at {location}"),
            None => Ok(()),
        }
    }
}

/// The panic screen, on Terminal 1: `kernel panic: <reason>` in red, the registers of
/// `ctx`, then the stack trace from its EBP, cut short to keep it all on the VGA buffer.
///
/// # Safety
///
/// Whatever was using the Terminals when the panic hit must never resume.
pub unsafe fn show(reason: impl fmt::Display, ctx: &Context) {
    // SAFETY: forwarded from the caller.
    let mut out = unsafe { PanicWriter::new(format_args!("kernel panic: {reason}")) };
    let _ = write!(out, "{ctx}")
        .and_then(|()| crate::stack::trace_from(ctx.regs.ebp as usize, &mut out));
}

/// Reports a Kernel error, like `println!`: prints `kernel error: ` and the message in
/// yellow on a line of its own of the Active Terminal, then carries on. Takes the
/// Terminals' lock, so it must not be called with it held (see the lock rule).
#[macro_export]
macro_rules! kernel_error {
    ($($arg:tt)*) => { $crate::terminal::print_error(format_args!($($arg)*)) };
}

#[cfg(test)]
mod tests;
