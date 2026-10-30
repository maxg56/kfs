//! In-kernel test harness: runs every `#[test_case]` inside QEMU, reports over serial,
//! and exits QEMU through its `isa-debug-exit` device so `make test` passes or fails.

use core::any::type_name;
use core::fmt;
use core::panic::PanicInfo;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::arch::x86::{halt_forever, port::outl};
use crate::drivers::serial::Serial;
use crate::panic::{Context, Reason};
use crate::sync::SpinLock;
use crate::{serial_print, serial_println};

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

/// A test the runner can name and run.
pub trait Testable: Sync {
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
    pub name: &'static str,
    pub test: fn(),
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

/// Called by the generated `test_main` with every `#[test_case]` in the crate.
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

/// A [`ShouldPanic`] test's panic goes through the Kernel's panic path and its
/// `check`; any other panic is a failed test: report it and stop.
pub fn panic(info: &PanicInfo) -> ! {
    // Taken first, so a panic inside `check` counts as a failure.
    let expected = EXPECTED_PANIC.lock().take();
    if let Some(check) = expected {
        // SAFETY: the panicking test never resumes, so whatever it held stays unused.
        unsafe { crate::panic::show(Reason(info), &Context::current()) };
        check();
        serial_println!("ok");
        run_from(NEXT.load(Ordering::Relaxed));
    }
    // If reporting the panic panics too, don't recurse until the stack overflows.
    if PANICKING.swap(true, Ordering::Relaxed) {
        exit_qemu(ExitCode::Failure);
    }
    Serial::init(); // the panic may come before the runner initialised COM1
    serial_println!("FAILED\n\n{}", info);
    exit_qemu(ExitCode::Failure)
}

/// Fails the test run before any test starts, e.g. when the Kernel wasn't booted properly.
pub fn abort(reason: &str) -> ! {
    Serial::init();
    serial_println!("test run aborted: {}", reason);
    exit_qemu(ExitCode::Failure)
}

/// A fixed-size text sink for testing code that writes to a `fmt::Write`; a write
/// that doesn't fit fails.
pub struct Buffer<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> Buffer<N> {
    pub fn as_str(&self) -> &str {
        // Only whole `&str`s are ever copied in.
        core::str::from_utf8(&self.bytes[..self.len]).unwrap()
    }
}

impl<const N: usize> Default for Buffer<N> {
    fn default() -> Self {
        Self {
            bytes: [0; N],
            len: 0,
        }
    }
}

impl<const N: usize> fmt::Write for Buffer<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let end = self.len + s.len();
        let free = self.bytes.get_mut(self.len..end).ok_or(fmt::Error)?;
        free.copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
