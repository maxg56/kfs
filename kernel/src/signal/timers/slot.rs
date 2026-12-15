//! A timer slot: one atomic state word and the fields it guards; see the module doc of
//! [`super`] for the protocol.

use core::sync::atomic::AtomicU32;

use crate::signal::Signal;

pub(super) const FREE: u32 = 0;
pub(super) const WRITING: u32 = 1;
pub(super) const ARMED: u32 = 2;
pub(super) const STATE_BITS: u32 = 2;
pub(super) const STATE_MASK: u32 = (1 << STATE_BITS) - 1;

/// What `schedule` gives back: the slot and the generation it held, to [`super::cancel`] it later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimerId {
    pub(super) slot: u8,
    pub(super) generation: u32,
}

/// An armed timer as `for_each` shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimerInfo {
    /// Its id.
    pub id: TimerId,
    /// The Signal it raises.
    pub sig: Signal,
    /// The Tick it fires at next.
    pub due: u32,
    /// Ticks between two firings; 0 for a one-shot.
    pub period: u32,
}

pub(super) struct Slot {
    /// State and generation, see the module doc.
    pub(super) word: AtomicU32,
    pub(super) due: AtomicU32,
    pub(super) period: AtomicU32,
    /// The Signal's number.
    pub(super) sig: AtomicU32,
}

impl Slot {
    pub(super) const fn new() -> Self {
        Self {
            word: AtomicU32::new(FREE),
            due: AtomicU32::new(0),
            period: AtomicU32::new(0),
            sig: AtomicU32::new(0),
        }
    }
}
