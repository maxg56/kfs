use core::any::type_name;
use core::fmt;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::arch::x86::{halt_forever, port::outl};
use crate::drivers::serial::Serial;
use crate::panic::Context;
use crate::sync::SpinLock;
use crate::{serial_print, serial_println};

mod buffer;

pub use buffer::Buffer;

/// Port of QEMU's `isa-debug-exit` device (see tools/qemu-runner.sh).
const DEBUG_EXIT_PORT: u16 = 0xF4;

/// QEMU exits with status `(code << 1) | 1`, so 0x10 → 33 and 0x11 → 35.
#[repr(u32)]
enum ExitCode {
    Success = 0x10,
    Failure = 0x11,
}

fn exit_qemu(code: ExitCode) -> ! {
    // SAFETY: the port belongs to QEMU's debug-exit device; writing it ends the VM.
    unsafe { outl(DEBUG_EXIT_PORT, code as u32) };
    // Only reached if the device is missing (e.g. a test build booted by hand).
    halt_forever()
}

/// Something the test runner can run: every `Fn()` (a `#[test_case]`) and [`ShouldPanic`].
pub trait Testable: Sync {
    /// Runs the test, writing its name and then its outcome to the serial port.
    fn run(&self);
}

impl<T: Fn() + Sync> Testable for T {
    fn run(&self) {
        serial_print!("{} ... ", type_name::<T>());
        self();
        serial_println!("ok");
    }
}

/// A `#[test_case]` that passes only if `test` panics; `check` then inspects what the
/// Kernel's panic path left behind (e.g. on the VGA buffer).
pub struct ShouldPanic {
    /// The name printed for the test, since a [`ShouldPanic`] isn't a named function.
    pub name: &'static str,
    /// The body, which must panic.
    pub test: fn(),
    /// Runs after the panic path has reported, to inspect what it left behind.
    pub check: fn(),
}

/// The `check` of the [`ShouldPanic`] test running now, if any.
static EXPECTED_PANIC: SpinLock<Option<fn()>> = SpinLock::new(None);

impl Testable for ShouldPanic {
    fn run(&self) {
        serial_print!("{} ... ", self.name);
        *EXPECTED_PANIC.lock() = Some(self.check);
        (self.test)();
        serial_println!("FAILED\n\ndid not panic");
        exit_qemu(ExitCode::Failure)
    }
}

type Tests = &'static [&'static dyn Testable];

/// Every test, and the index of the one after the test running now: a panic never
/// returns, so after an expected one the panic handler carries on from there. The
/// panicked test's frames stay on the stack, so each [`ShouldPanic`] costs some stack.
static TESTS: SpinLock<Tests> = SpinLock::new(&[]);
static NEXT: AtomicUsize = AtomicUsize::new(0);

/// The `#![test_runner]`: runs every test in `tests`, reports on the serial port, then
/// exits QEMU with success; a failing test exits with failure.
pub fn runner(tests: &[&dyn Testable]) -> ! {
    // SAFETY: `runner` never returns, so the caller's frame, and `tests` with it, is never freed.
    let tests: Tests = unsafe { core::mem::transmute(tests) };
    Serial::init();
    serial_println!("running {} tests", tests.len());
    *TESTS.lock() = tests;
    run_from(0)
}

fn run_from(first: usize) -> ! {
    let tests = *TESTS.lock();
    for (i, test) in tests.iter().enumerate().skip(first) {
        NEXT.store(i + 1, Ordering::Relaxed);
        test.run();
    }
    serial_println!("test result: ok. {} passed", tests.len());
    exit_qemu(ExitCode::Success)
}

static PANICKING: AtomicBool = AtomicBool::new(false);

/// `panic::fatal` in a test build, for `panic!` and CPU exceptions alike: a
/// [`ShouldPanic`] test's Kernel panic shows the panic screen, then goes through its
/// `check`; any other is a failed test: report it and stop.
pub fn fatal(reason: impl fmt::Display, ctx: &Context) -> ! {
    // Taken first, so a panic inside `check` counts as a failure.
    let expected = EXPECTED_PANIC.lock().take();
    if let Some(check) = expected {
        crate::stack::save();
        // SAFETY: the panicking test never resumes, so whatever it held stays unused.
        unsafe { crate::panic::show(reason, ctx) };
        check();
        serial_println!("ok");
        run_from(NEXT.load(Ordering::Relaxed));
    }
    // If reporting the panic panics too, don't recurse until the stack overflows.
    if PANICKING.swap(true, Ordering::Relaxed) {
        exit_qemu(ExitCode::Failure);
    }
    Serial::init(); // the panic may come before the runner initialised COM1
    serial_println!("FAILED\n\n{}", reason);
    exit_qemu(ExitCode::Failure)
}

/// Stops the test run now with `reason` on the serial port and a failing QEMU exit code.
pub fn abort(reason: &str) -> ! {
    Serial::init();
    serial_println!("test run aborted: {}", reason);
    exit_qemu(ExitCode::Failure)
}

#[cfg(test)]
mod tests;
