use crate::drivers::vga::HEIGHT;

mod dump;
#[cfg(test)]
mod fake;
mod save;
mod trace;

pub use dump::{dump, dump_saved};
pub use save::{Saved, save, with_saved};
pub use trace::{trace, trace_saved};

const ROW_WORDS: usize = 4;
const ROW_BYTES: usize = ROW_WORDS * size_of::<u32>();

/// Frames traced at most, so a corrupted chain can't loop.
const MAX_FRAMES: usize = 12;

/// Rows dumped at most, nearest ESP first: with a blank line before it, the header, the
/// skipped line and a full trace, F12's output fits the VGA buffer and leaves the
/// cursor's line free; the Terminal's Scrollback isn't needed to read it.
const MAX_ROWS: usize = HEIGHT - 4 - MAX_FRAMES;
