//! A readable dump of the Kernel stack, from ESP up to the top the Boot stub set, and a
//! trace of its frames by walking the EBP chain.

use crate::drivers::vga::HEIGHT;

mod dump;
mod trace;

pub use dump::dump;
pub use trace::trace;
#[allow(unused_imports)] // used once faults are handled (KFS-4)
pub use trace::trace_from;

const ROW_WORDS: usize = 4;
const ROW_BYTES: usize = ROW_WORDS * size_of::<u32>();

/// Frames traced at most, so a corrupted chain can't loop.
const MAX_FRAMES: usize = 12;

/// Rows dumped at most, nearest ESP first: with a blank line before it, the header, the
/// skipped line and a full trace, F12's output fits the VGA buffer and leaves the
/// cursor's line free; the Terminal's Scrollback isn't needed to read it.
const MAX_ROWS: usize = HEIGHT - 4 - MAX_FRAMES;
