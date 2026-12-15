use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicUsize, Ordering};

use super::Key;

/// How many keys the queue holds before [`KeyQueue::push`] drops them.
/// A power of two, so the wrapping counters below stay continuous `% QUEUE_SIZE`.
pub(super) const QUEUE_SIZE: usize = 16;
const _: () = assert!(QUEUE_SIZE.is_power_of_two());

/// A fixed-size ring of keys for one producer and one consumer, with no lock: the
/// producer may be an interrupt handler, which must never wait for the code it interrupted.
///
/// `head` and `tail` count pops and pushes since creation (wrapping); a slot is
/// `count % QUEUE_SIZE`. Only the producer writes `tail` and only the consumer `head`.
/// It isn't `Sync` (its slots are `UnsafeCell`s): sharing one between contexts is
/// [`Keyboard`](super::Keyboard)'s job, which states who produces and who consumes.
pub struct KeyQueue {
    slots: [UnsafeCell<Key>; QUEUE_SIZE],
    head: AtomicUsize,
    tail: AtomicUsize,
}

impl KeyQueue {
    /// An empty queue; `const`, so a `static` can hold it.
    pub const fn new() -> Self {
        Self {
            slots: [const { UnsafeCell::new(Key::Enter) }; QUEUE_SIZE],
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    /// Appends `key`; if the queue is full, drops it and returns `false`. Never blocks.
    /// Producer side only.
    pub fn push(&self, key: Key) -> bool {
        let tail = self.tail.load(Ordering::Relaxed); // only this side writes it
        if tail.wrapping_sub(self.head.load(Ordering::Acquire)) == QUEUE_SIZE {
            return false;
        }
        // SAFETY: the slot is free (the Acquire load of `head` saw the consumer move past
        // it) and stays the producer's until the Release store of `tail` below.
        unsafe { *self.slots[tail % QUEUE_SIZE].get() = key };
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        true
    }

    /// Removes and returns the oldest key, or `None` if the queue is empty. Never blocks.
    /// Consumer side only.
    pub fn pop(&self) -> Option<Key> {
        let head = self.head.load(Ordering::Relaxed); // only this side writes it
        if self.tail.load(Ordering::Acquire) == head {
            return None;
        }
        // SAFETY: the Acquire load of `tail` saw the producer publish this slot, and it
        // won't write it again until the Release store of `head` below frees it.
        let key = unsafe { *self.slots[head % QUEUE_SIZE].get() };
        self.head.store(head.wrapping_add(1), Ordering::Release);
        Some(key)
    }

    /// Whether [`KeyQueue::pop`] would return a key now. Consumer side only: the producer
    /// may push right after, which only makes the answer too pessimistic, never wrong.
    pub fn is_empty(&self) -> bool {
        self.tail.load(Ordering::Acquire) == self.head.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests;
