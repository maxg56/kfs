//! A lock-free byte queue: the `write` syscall fills it from inside the interrupt, `drain`
//! empties it outside.

use core::sync::atomic::{AtomicU8, AtomicUsize, Ordering};

/// A single-producer, single-consumer ring of `N` bytes. The producer is the syscall
/// handler (interrupts off, so never two at once, on one CPU); the consumer is `drain`,
/// which an interrupt can cut short but never runs twice at once.
pub struct OutQueue<const N: usize> {
    bytes: [AtomicU8; N],
    /// Bytes ever pushed; written by the producer only.
    head: AtomicUsize,
    /// Bytes ever popped; written by the consumer only.
    tail: AtomicUsize,
}

impl<const N: usize> OutQueue<N> {
    /// An empty queue; usable in a `static`.
    pub const fn new() -> Self {
        Self {
            bytes: [const { AtomicU8::new(0) }; N],
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    /// Queues as much of `src` as fits and returns how many bytes that is.
    pub fn push(&self, src: &[u8]) -> usize {
        let head = self.head.load(Ordering::Relaxed);
        let free = N - head.wrapping_sub(self.tail.load(Ordering::Acquire));
        let n = src.len().min(free);
        for (i, &byte) in src[..n].iter().enumerate() {
            self.bytes[head.wrapping_add(i) % N].store(byte, Ordering::Relaxed);
        }
        // After the bytes, so the consumer that sees the new head sees them.
        self.head.store(head.wrapping_add(n), Ordering::Release);
        n
    }

    /// Moves up to `dst.len()` queued bytes, oldest first, into `dst` and returns how many.
    pub fn pop(&self, dst: &mut [u8]) -> usize {
        let tail = self.tail.load(Ordering::Relaxed);
        let queued = self.head.load(Ordering::Acquire).wrapping_sub(tail);
        let n = dst.len().min(queued);
        for (i, byte) in dst[..n].iter_mut().enumerate() {
            *byte = self.bytes[tail.wrapping_add(i) % N].load(Ordering::Relaxed);
        }
        self.tail.store(tail.wrapping_add(n), Ordering::Release);
        n
    }

    /// Whether `pop` would return nothing now. Consumer side only.
    pub fn is_empty(&self) -> bool {
        self.head.load(Ordering::Acquire) == self.tail.load(Ordering::Relaxed)
    }
}
