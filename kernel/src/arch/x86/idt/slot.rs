//! One IRQ callback's slot: a function pointer in an atomic word, so a handler reads it
//! without a lock.

use core::sync::atomic::{AtomicUsize, Ordering};

use super::handler::InterruptFrame;

/// An IRQ callback: runs inside the interrupt, on the interrupted code's stack, with the
/// frame the stub saved. It takes no lock and prints nothing (see the lock rule).
pub type Handler = fn(&mut InterruptFrame);

/// A [`Handler`] or nothing, in one `AtomicUsize` (a function address, or 0 for nothing).
pub struct HandlerSlot(AtomicUsize);

impl HandlerSlot {
    /// An empty slot; usable in a `static`.
    pub const fn new() -> Self {
        Self(AtomicUsize::new(0))
    }

    /// Puts `handler` (or nothing) in the slot; a `load` that sees it sees all that
    /// happened before (`Release`).
    pub fn store(&self, handler: Option<Handler>) {
        self.0
            .store(handler.map_or(0, |h| h as usize), Ordering::Release);
    }

    /// The handler in the slot, if any (`Acquire`).
    pub fn load(&self) -> Option<Handler> {
        match self.0.load(Ordering::Acquire) {
            0 => None,
            // SAFETY: `store` is the only writer, and it puts in either 0 or the address of
            // a `Handler`, which is never 0, so a non-zero word is a valid `Handler`.
            address => Some(unsafe { core::mem::transmute::<usize, Handler>(address) }),
        }
    }
}
