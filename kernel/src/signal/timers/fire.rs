//! The readers of the table: the IRQ0 side (`fire_due`) and the Shell's listing.

use core::sync::atomic::Ordering;

use super::due::is_due;
use super::slot::{ARMED, FREE, STATE_BITS, STATE_MASK, TimerId, TimerInfo};
use super::table::Timers;
use crate::signal::{Signal, raise};

impl Timers {
    /// Raises the Signal of every armed timer due at Tick `now`. A one-shot is freed; a
    /// periodic one is due again one period after the Tick it was due at, not after `now`,
    /// so a late call does not push the following ones back. The IRQ0 callback calls it
    /// with interrupts off, so it is the only caller at a time.
    pub fn fire_due(&self, now: u32) {
        for slot in &self.slots {
            let word = slot.word.load(Ordering::Acquire);
            if word & STATE_MASK != ARMED {
                continue;
            }
            let due = slot.due.load(Ordering::Relaxed);
            if !is_due(now, due) {
                continue;
            }
            raise(Signal::from_number(slot.sig.load(Ordering::Relaxed)));
            let period = slot.period.load(Ordering::Relaxed);
            if period == 0 {
                let _ = slot.word.compare_exchange(
                    word,
                    word & !STATE_MASK | FREE,
                    Ordering::Release,
                    Ordering::Relaxed,
                );
            } else {
                slot.due.store(due.wrapping_add(period), Ordering::Relaxed);
            }
        }
    }

    /// Calls `f` for each armed timer. Runs in normal code with the IRQ live: it reads the
    /// word before and after the fields and skips a slot that changed in between.
    pub fn for_each(&self, mut f: impl FnMut(TimerInfo)) {
        for (index, slot) in self.slots.iter().enumerate() {
            let word = slot.word.load(Ordering::Acquire);
            if word & STATE_MASK != ARMED {
                continue;
            }
            let due = slot.due.load(Ordering::Relaxed);
            let period = slot.period.load(Ordering::Relaxed);
            let sig = slot.sig.load(Ordering::Relaxed);
            if slot.word.load(Ordering::Acquire) != word {
                continue;
            }
            f(TimerInfo {
                id: TimerId {
                    slot: index as u8,
                    generation: word >> STATE_BITS,
                },
                sig: Signal::from_number(sig),
                due,
                period,
            });
        }
    }
}
