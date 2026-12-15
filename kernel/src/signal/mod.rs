//! Signals: numbered events that any code, an interrupt callback included, raises and that
//! the Kernel delivers later, outside the interrupt, to the callbacks registered for them.
//!
//! `raise` is one lock-free `fetch_or` on a pending mask, so it follows the lock rule of the
//! `interrupts` callbacks: no lock, no print. `deliver` runs from the `kmain` loop, never
//! from a handler. A Signal raised several times before a delivery is delivered once
//! (coalescing, like the standard Unix signals); one raised by a callback waits for the next
//! `deliver`, so a callback that raises itself cannot loop.

use core::sync::atomic::{AtomicU32, Ordering};

mod timers;

pub use timers::{MAX_DELAY, fire_due, list, schedule};
// The periodic timers, `cancel` and `TimerId` are the interface; only the tests use them so far.
#[allow(unused_imports)]
pub use timers::{TimerId, cancel, schedule_every};

use crate::sync::SpinLock;

/// How many Signals there are at most: one bit of the pending mask each.
const SIGNALS: usize = 32;
/// Numbers 0 and 1 are `Tick` and `Key`; the `User` Signals take the rest.
const FIRST_USER: u32 = 2;
/// The highest `n` of `Signal::User(n)`.
pub const MAX_USER: u8 = (SIGNALS as u32 - FIRST_USER - 1) as u8;

/// A Signal. Its number (`number`) is its bit in the pending mask and its place in the
/// delivery order: lower first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// A PIT Tick happened.
    Tick,
    /// A Key is waiting in the keyboard's queue.
    Key,
    /// A Signal for the Shell or a test to use; `n` is at most `MAX_USER`.
    User(u8),
}

impl Signal {
    /// The Signal's number, 0-31.
    ///
    /// # Panics
    ///
    /// For `User(n)` with `n` past `MAX_USER`.
    pub fn number(self) -> u32 {
        match self {
            Self::Tick => 0,
            Self::Key => 1,
            Self::User(n) => {
                assert!(n <= MAX_USER, "no such Signal: User({n})");
                FIRST_USER + u32::from(n)
            }
        }
    }

    /// The Signal with number `number` (0-31).
    fn from_number(number: u32) -> Self {
        match number {
            0 => Self::Tick,
            1 => Self::Key,
            n => Self::User((n - FIRST_USER) as u8),
        }
    }
}

type Callback = fn(Signal);

/// The callback of each Signal, if any. Locked only to read or change a slot, never while a
/// callback runs.
static CALLBACKS: SpinLock<[Option<Callback>; SIGNALS]> = SpinLock::new([None; SIGNALS]);
/// The Signals raised and not delivered yet, bit `number` for each.
static PENDING: AtomicU32 = AtomicU32::new(0);

/// Runs `callback` when `sig` is delivered from now on, replacing the one it had.
///
/// # Panics
///
/// For a `User` Signal past `MAX_USER`.
pub fn register(sig: Signal, callback: Callback) {
    CALLBACKS.lock()[sig.number() as usize] = Some(callback);
}

/// Stops running a callback for `sig`: it is ignored when delivered.
///
/// # Panics
///
/// For a `User` Signal past `MAX_USER`.
#[cfg_attr(not(test), allow(dead_code))] // only the tests unregister so far
pub fn unregister(sig: Signal) {
    CALLBACKS.lock()[sig.number() as usize] = None;
}

/// Marks `sig` pending. Takes no lock and prints nothing, so an interrupt callback may call
/// it. Raising a Signal that is already pending changes nothing: both raises give one call.
///
/// # Panics
///
/// For a `User` Signal past `MAX_USER`.
pub fn raise(sig: Signal) {
    PENDING.fetch_or(1 << sig.number(), Ordering::AcqRel);
}

/// Whether a Signal waits for [`deliver`]: what the `kmain` loop checks, with interrupts off,
/// before it sleeps, so a Signal raised since the last `deliver` isn't left waiting.
pub fn pending() -> bool {
    PENDING.load(Ordering::Acquire) != 0
}

/// Takes every pending Signal and calls the callback of each, lowest number first. A
/// Signal without a callback is dropped. The table is copied first, so no lock is held
/// during a call and a callback may register, unregister or raise; what it raises waits for
/// the next `deliver`. Call it from the `kmain` loop, never from an interrupt callback.
pub fn deliver() {
    let mut pending = PENDING.swap(0, Ordering::AcqRel);
    if pending == 0 {
        return;
    }
    let callbacks = *CALLBACKS.lock();
    while pending != 0 {
        let number = pending.trailing_zeros();
        pending &= pending - 1;
        if let Some(callback) = callbacks[number as usize] {
            callback(Signal::from_number(number));
        }
    }
}

#[cfg(test)]
mod tests;
