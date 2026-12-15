//! Scheduled Signals: a fixed table of 16 timers that raise a Signal once, or every
//! period, counted in PIT Ticks. The IRQ0 callback calls [`fire_due`] on each Tick; it takes
//! no lock, prints nothing and never panics. `schedule`, `schedule_every` and `cancel` run
//! in normal code, which that IRQ may interrupt at any instruction.
//!
//! # A slot's state word
//!
//! Each slot has one atomic word: the state (`Free`, `Writing`, `Armed`) in its low 2 bits
//! and a generation number in the other 30. `schedule` claims a `Free` slot with one
//! compare-and-swap to `Writing` (generation + 1), writes the fields (`due`, `period`,
//! `sig`), then stores `Armed` with `Release`. The IRQ reads the word with `Acquire` and
//! looks at the fields only if it says `Armed`, so it sees either a whole timer or none:
//! while `schedule` is between its two steps the slot is `Writing`, which the IRQ skips.
//! `cancel` is one compare-and-swap from `Armed` to `Free` at the id's generation, so
//! either it comes before the IRQ's read (the timer never fires) or after the IRQ ran
//! (a one-shot already ended, `cancel` finds `Free` and says `false`; a Signal it raised
//! stays pending). The IRQ ends a one-shot with the same compare-and-swap and only it
//! writes `due` of an `Armed` slot, so no step of one side can be seen half done by the
//! other. A [`TimerId`] holds the generation it was given: once the slot is reused, the
//! old id no longer matches (the generation wraps after 2^30 reuses of one slot).

mod due;
mod fire;
mod slot;
mod table;

use super::Signal;
use crate::drivers::pit;

pub use due::MAX_DELAY;
#[cfg(test)]
use due::is_due;
#[cfg(test)]
use slot::WRITING;
pub use slot::{TimerId, TimerInfo};
#[cfg(test)]
use table::SLOTS;
pub use table::Timers;

static TABLE: Timers = Timers::new();

/// Raises `sig` once, `after` Ticks from now (within one Tick: the Tick count is read, then
/// the slot written). `None` if the table is full or `after` is past [`MAX_DELAY`].
///
/// # Panics
///
/// For a `User` Signal past `MAX_USER`.
pub fn schedule(sig: Signal, after: u32) -> Option<TimerId> {
    TABLE.schedule(pit::ticks(), sig, after)
}

/// Raises `sig` every `period` Ticks. `None` if the table is full or `period` is 0 or past
/// [`MAX_DELAY`].
///
/// # Panics
///
/// For a `User` Signal past `MAX_USER`.
#[cfg_attr(not(test), allow(dead_code))] // only the tests use it so far
pub fn schedule_every(sig: Signal, period: u32) -> Option<TimerId> {
    TABLE.schedule_every(pit::ticks(), sig, period)
}

/// Stops a timer; see [`Timers::cancel`].
#[cfg_attr(not(test), allow(dead_code))] // only the tests use it so far
pub fn cancel(id: TimerId) -> bool {
    TABLE.cancel(id)
}

/// What the IRQ0 callback runs on each Tick; see [`Timers::fire_due`].
pub fn fire_due(now: u32) {
    TABLE.fire_due(now);
}

/// Calls `f` for each armed timer; see [`Timers::for_each`].
pub fn list(f: impl FnMut(TimerInfo)) {
    TABLE.for_each(f);
}

#[cfg(test)]
mod tests;
