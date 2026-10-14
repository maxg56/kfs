//! In-kernel test harness: runs every `#[test_case]` inside QEMU, reports over serial,
//! and exits QEMU through its `isa-debug-exit` device so `make test` passes or fails.

use core::any::type_name;
use core::panic::PanicInfo;
use core::sync::atomic::{AtomicBool, Ordering};

use crate::arch::x86::{halt_forever, port::outl};
use crate::drivers::serial::Serial;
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
pub trait Testable {
    fn run(&self);
}

impl<T: Fn()> Testable for T {
    fn run(&self) {
        serial_print!("{} ... ", type_name::<T>());
        self();
        serial_println!("ok");
    }
}

/// Called by the generated `test_main` with every `#[test_case]` in the crate.
pub fn runner(tests: &[&dyn Testable]) {
    Serial::init();
    serial_println!("running {} tests", tests.len());
    for test in tests {
        test.run();
    }
    serial_println!("test result: ok. {} passed", tests.len());
    exit_qemu(ExitCode::Success)
}

static PANICKING: AtomicBool = AtomicBool::new(false);

/// A panic during tests is a failed test: report it and stop.
pub fn panic(info: &PanicInfo) -> ! {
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

#[test_case]
fn trivial_assertion() {
    assert_eq!(1 + 1, 2);
}