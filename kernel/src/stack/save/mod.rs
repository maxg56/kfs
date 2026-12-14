//! The copy of the Kernel stack a Kernel panic takes before it shows anything.

use crate::arch::x86;
use crate::sync::SpinLock;

use super::ROW_BYTES;

/// Words the copy holds at most (4 KiB); the stack's words past them are only counted.
pub const SAVED_WORDS: usize = 1024;

/// Marks the copy for a debugger reading it from memory: `KSTK` in ASCII.
const MAGIC: u32 = u32::from_le_bytes(*b"KSTK");

/// A copy of the Kernel stack, from the 16-byte row holding ESP up to `stack_top`. Fixed
/// layout (`repr(C)`, every field 4 bytes) so a debugger can read it at [`SAVED_STACK`]
/// (the lock's own layout isn't fixed: look for [`MAGIC`] within its first bytes).
#[repr(C)]
pub struct Saved {
    magic: u32,
    esp: u32,
    ebp: u32,
    /// The stack's bounds, as `x86::stack_bounds` gave them.
    bottom: u32,
    top: u32,
    /// Address of `words[0]`: ESP rounded down to a 16-byte row.
    start: u32,
    /// Words copied into `words`.
    count: u32,
    /// Words between the copy's end and `top` that didn't fit.
    skipped: u32,
    words: [u32; SAVED_WORDS],
}

impl Saved {
    /// A copy of nothing: no words, and the Kernel stack as an empty range.
    pub const fn empty() -> Self {
        Self {
            magic: MAGIC,
            esp: 0,
            ebp: 0,
            bottom: 0,
            top: 0,
            start: 0,
            count: 0,
            skipped: 0,
            words: [0; SAVED_WORDS],
        }
    }

    /// Replaces the copy with the words from `esp`'s row up to `top`, as many as fit,
    /// which `copy(addr, buf)` fills from `addr` and counts; `stack` is the stack's
    /// `(bottom, top)`. `copy` is the live stack's read, or a fake in a test.
    pub fn record(
        &mut self,
        esp: usize,
        ebp: usize,
        stack: (usize, usize),
        copy: impl FnOnce(usize, &mut [u32]) -> usize,
    ) {
        let (bottom, top) = stack;
        let start = esp.clamp(bottom, top) & !(ROW_BYTES - 1);
        let count = copy(start, &mut self.words);
        self.esp = esp as u32;
        self.ebp = ebp as u32;
        self.bottom = bottom as u32;
        self.top = top as u32;
        self.start = start as u32;
        self.count = count as u32;
        self.skipped = ((top - start) / size_of::<u32>() - count) as u32;
    }

    /// ESP when the copy was taken.
    pub fn esp(&self) -> usize {
        self.esp as usize
    }

    /// EBP when the copy was taken.
    pub fn ebp(&self) -> usize {
        self.ebp as usize
    }

    /// The stack's `(bottom, top)`.
    pub fn bounds(&self) -> (usize, usize) {
        (self.bottom as usize, self.top as usize)
    }

    /// The address of the first copied word, 16-byte aligned.
    pub fn start(&self) -> usize {
        self.start as usize
    }

    /// The address just past the last copied word.
    pub fn end(&self) -> usize {
        self.start() + size_of_val(self.words())
    }

    /// The words copied, from [`start`](Self::start) up.
    pub fn words(&self) -> &[u32] {
        &self.words[..self.count as usize]
    }

    /// The copied word at `addr`, or `None` if it isn't a word-aligned address in the copy.
    pub fn word_at(&self, addr: usize) -> Option<u32> {
        let offset = addr.checked_sub(self.start())?;
        if !offset.is_multiple_of(size_of::<u32>()) {
            return None;
        }
        self.words().get(offset / size_of::<u32>()).copied()
    }
}

/// The one copy, kept in memory after the Kernel halts: a debugger finds it at this symbol.
#[unsafe(no_mangle)]
pub static SAVED_STACK: SpinLock<Saved> = SpinLock::new(Saved::empty());

/// Copies the Kernel stack from the caller's ESP up to its top into [`SAVED_STACK`],
/// replacing what was there. `panic::fatal` calls it first, before it shows anything;
/// its guard against a recursive panic is what keeps a second panic from overwriting
/// the first one's copy.
#[inline(never)]
pub fn save() {
    let (esp, ebp) = (x86::esp(), x86::ebp());
    SAVED_STACK
        .lock()
        .record(esp, ebp, x86::stack_bounds(), x86::copy_stack);
}

/// Runs `f` on the saved copy (all zero before the first [`save`]).
pub fn with_saved<R>(f: impl FnOnce(&Saved) -> R) -> R {
    f(&SAVED_STACK.lock())
}

#[cfg(test)]
mod tests;
