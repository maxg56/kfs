//! The table and the writers: `schedule`, `schedule_every` and `cancel`.

use core::sync::atomic::Ordering;

use super::MAX_DELAY;
use super::slot::{ARMED, FREE, STATE_BITS, STATE_MASK, Slot, TimerId, WRITING};
use crate::signal::Signal;

/// How many timers there are at once.
pub const SLOTS: usize = 16;

/// The timer table; a `static` holds the Kernel's, tests make their own.
pub struct Timers {
    pub(super) slots: [Slot; SLOTS],
}

impl Timers {
    /// An empty table.
    pub const fn new() -> Self {
        Self {
            slots: [const { Slot::new() }; SLOTS],
        }
    }

    /// Raises `sig` once, `after` Ticks after `now`. `None` if the table is full or `after`
    /// is past [`MAX_DELAY`]. 0 is due at the next `fire_due`, like 1 would be.
    ///
    /// # Panics
    ///
    /// For a `User` Signal past `MAX_USER`.
    pub fn schedule(&self, now: u32, sig: Signal, after: u32) -> Option<TimerId> {
        self.arm(now, sig, after, 0)
    }

    /// Raises `sig` every `period` Ticks after `now`, the first time `period` Ticks from now.
    /// `None` if the table is full or `period` is 0 or past [`MAX_DELAY`].
    ///
    /// # Panics
    ///
    /// For a `User` Signal past `MAX_USER`.
    #[cfg_attr(not(test), allow(dead_code))] // only the tests use it so far
    pub fn schedule_every(&self, now: u32, sig: Signal, period: u32) -> Option<TimerId> {
        if period == 0 {
            return None;
        }
        self.arm(now, sig, period, period)
    }

    fn arm(&self, now: u32, sig: Signal, after: u32, period: u32) -> Option<TimerId> {
        if after > MAX_DELAY || period > MAX_DELAY {
            return None;
        }
        let number = sig.number();
        for (index, slot) in self.slots.iter().enumerate() {
            let word = slot.word.load(Ordering::Relaxed);
            if word & STATE_MASK != FREE {
                continue;
            }
            let generation_up = (word & !STATE_MASK).wrapping_add(1 << STATE_BITS);
            // Claim the slot; losing means another caller took it first, so try the next.
            if slot
                .word
                .compare_exchange(
                    word,
                    generation_up | WRITING,
                    Ordering::Acquire,
                    Ordering::Relaxed,
                )
                .is_err()
            {
                continue;
            }
            slot.due.store(now.wrapping_add(after), Ordering::Relaxed);
            slot.period.store(period, Ordering::Relaxed);
            slot.sig.store(number, Ordering::Relaxed);
            // Publishes the fields above to whoever loads `Armed` with `Acquire`.
            slot.word.store(generation_up | ARMED, Ordering::Release);
            return Some(TimerId {
                slot: index as u8,
                generation: generation_up >> STATE_BITS,
            });
        }
        None
    }

    /// Stops the timer: `true` if it was still armed. `false` if it had already ended (a
    /// one-shot that fired, whose Signal may still be pending) or was cancelled, or if its
    /// slot now holds another timer.
    #[cfg_attr(not(test), allow(dead_code))] // only the tests use it so far
    pub fn cancel(&self, id: TimerId) -> bool {
        let Some(slot) = self.slots.get(usize::from(id.slot)) else {
            return false;
        };
        let generation = id.generation << STATE_BITS;
        slot.word
            .compare_exchange(
                generation | ARMED,
                generation | FREE,
                Ordering::AcqRel,
                Ordering::Relaxed,
            )
            .is_ok()
    }
}
