//! IRQ callbacks: the Kernel's API to run a function when a device raises an IRQ. The IDT's
//! IRQ stubs (in `arch::x86::idt`) call [`dispatch`]; drivers call [`register`].
//!
//! The table is 16 atomic slots a handler reads without a lock, so a callback follows the
//! lock rule: it takes no lock and prints nothing. It hands its work over through a
//! lock-free structure, like the keyboard's `KeyQueue`.

use core::sync::atomic::{AtomicU32, Ordering};

use crate::arch::x86::idt::{Handler, HandlerSlot, IRQS};
use crate::arch::x86::{self, pic};

pub use crate::arch::x86::idt::InterruptFrame;

/// The callback of each IRQ, if any.
static CALLBACKS: [HandlerSlot; IRQS] = [const { HandlerSlot::new() }; IRQS];
/// How many times each IRQ was dispatched (spurious ones aside), with or without a callback.
static COUNTS: [AtomicU32; IRQS] = [const { AtomicU32::new(0) }; IRQS];

/// Runs `handler` on every `irq` (0-15) from now on, replacing the one it had, and unmasks
/// the IRQ at the PIC. `handler` runs inside the interrupt: no lock, no print.
///
/// # Panics
///
/// If `irq` is not 0-15.
#[cfg_attr(not(test), allow(dead_code))] // the drivers that use IRQs (KFS-4) call it
pub fn register(irq: u8, handler: Handler) {
    CALLBACKS[usize::from(irq)].store(Some(handler));
    // After the store, so the first interrupt finds the callback.
    pic::unmask(irq);
}

/// Stops running a callback on `irq` (0-15) and masks the IRQ at the PIC.
///
/// # Panics
///
/// If `irq` is not 0-15.
#[cfg_attr(not(test), allow(dead_code))] // the drivers that use IRQs (KFS-4) call it
pub fn unregister(irq: u8) {
    // Before the store, so no interrupt of this IRQ finds the callback half gone.
    pic::mask(irq);
    CALLBACKS[usize::from(irq)].store(None);
}

/// How many times `irq` (0-15) was dispatched since boot.
///
/// # Panics
///
/// If `irq` is not 0-15.
#[cfg_attr(not(test), allow(dead_code))] // the drivers that use IRQs (KFS-4) call it
pub fn count(irq: u8) -> u32 {
    COUNTS[usize::from(irq)].load(Ordering::Relaxed)
}

/// Whether a callback runs on `irq` (0-15).
///
/// # Panics
///
/// If `irq` is not 0-15.
pub fn is_registered(irq: u8) -> bool {
    CALLBACKS[usize::from(irq)].load().is_some()
}

/// Lets the CPU take interrupts (`sti`). Call it once the PIC, the IDT and the callbacks
/// that must exist from the first interrupt are set; an IRQ stays masked until its driver
/// registers a callback.
pub fn enable() {
    x86::enable_interrupts();
}

/// What the IRQ stub does for `irq`: nothing for a spurious one, else the callback if there
/// is one, the count, then the EOI. Takes no lock and prints nothing.
pub fn dispatch(irq: u8, frame: &mut InterruptFrame) {
    if pic::is_spurious(irq) {
        pic::eoi_spurious(irq);
        return;
    }
    if let Some(callback) = CALLBACKS[usize::from(irq)].load() {
        callback(frame);
    }
    COUNTS[usize::from(irq)].fetch_add(1, Ordering::Relaxed);
    pic::eoi(irq);
}

#[cfg(test)]
mod tests;
