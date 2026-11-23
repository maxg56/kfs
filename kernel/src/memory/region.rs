//! What the Kernel heap and the virtual heap share: the move of their end, their
//! [`Region`] and the report of a refused `free`.

use core::ops::Range;
use core::ptr::NonNull;

use super::blocks::{FreeError, Region};
use super::{FRAME_SIZE, FrameError, MapError, Page, VirtAddr, free_page};
use crate::arch::x86::paging::kernel_bytes;
use crate::kernel_error;
use crate::sync::SpinLock;

/// Why a `brk` refused to move the end of a heap; none of these is fatal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HeapError {
    /// The increment isn't a multiple of [`FRAME_SIZE`].
    Unaligned,
    /// The end would leave `heap start..=limit`.
    Limit,
    /// The end would cut into the blocks of the allocator.
    InUse,
    /// The Frame after the heap's physical end can't be had (e.g. it is already used).
    Frame(FrameError),
    /// The Page can't be mapped, or RAM is exhausted.
    Map(MapError),
}

/// Moves the end of `brk` by `increment` bytes, within `brk.start..=limit`, and returns the
/// old end. `map_next` backs one new Page; on its first error the Pages added so far go back
/// and `brk` is unchanged. A shrink may not go below `used` bytes from the start, the part
/// the block allocator manages.
pub fn move_brk(
    brk: &mut Range<u32>,
    limit: u32,
    increment: isize,
    used: usize,
    map_next: impl Fn(u32) -> Result<(), HeapError>,
) -> Result<VirtAddr, HeapError> {
    let Range { start, end: old } = *brk;
    if increment % FRAME_SIZE as isize != 0 {
        return Err(HeapError::Unaligned);
    }
    let new = u32::try_from(i64::from(old) + increment as i64).map_err(|_| HeapError::Limit)?;
    if !(start..=limit).contains(&new) {
        return Err(HeapError::Limit);
    }
    if increment < 0 {
        if ((new - start) as usize) < used {
            return Err(HeapError::InUse);
        }
        release(new, old);
    }
    for page in (old..new).step_by(FRAME_SIZE as usize) {
        if let Err(error) = map_next(page) {
            release(old, page);
            return Err(error);
        }
    }
    brk.end = new;
    Ok(VirtAddr(old))
}

/// Unmaps the Pages from `from` up to `to` and frees their Frames.
fn release(from: u32, to: u32) {
    for addr in (from..to).step_by(FRAME_SIZE as usize) {
        if let Ok(page) = Page::at(VirtAddr(addr)) {
            let _ = free_page(page);
        }
    }
}

/// How a heap moves its end: [`move_brk`] with its own limit and Page source.
pub type Step = fn(&mut Range<u32>, isize, usize) -> Result<VirtAddr, HeapError>;

/// A heap as the block allocator's [`Region`]: its start up to the end its `brk` has reached.
pub struct Heap {
    bytes: &'static mut [u8],
    brk: &'static SpinLock<Range<u32>>,
    step: Step,
}

impl Heap {
    /// An empty heap whose end, in `brk`, moves with `step`.
    pub const fn new(brk: &'static SpinLock<Range<u32>>, step: Step) -> Self {
        Self {
            bytes: &mut [],
            brk,
            step,
        }
    }

    /// How many bytes the block allocator manages.
    pub fn used(&self) -> usize {
        self.bytes.len()
    }

    /// Moves the end by `increment` bytes and rebuilds the slice over the whole heap.
    /// Refuses while a `brk` caller holds Pages past the slice: the end isn't the heap's,
    /// and moving it would hand out, or unmap, the caller's Pages.
    fn resize(&mut self, increment: isize) -> bool {
        let mut brk = self.brk.lock();
        if brk.len() != self.bytes.len() {
            return false;
        }
        let used = self.bytes.len().saturating_add_signed(increment);
        // Dropped first, so the old and the new slice never live together, nor a slice over
        // Pages being unmapped.
        self.bytes = &mut [];
        let moved = (self.step)(&mut brk, increment, used).is_ok();
        let Range { start, end } = *brk;
        // SAFETY: the heap owns `start..end`: this is the only slice over it, and the range
        // is unmapped only by `step`, which refuses to cut into the slice that is rebuilt here.
        let bytes = unsafe { kernel_bytes(start, end - start) };
        // Pages of the heap that are not mapped writable mean the tables lie, and going on
        // with an empty slice would let the next block overwrite live ones.
        self.bytes = bytes.expect("the heap's Pages are not mapped");
        moved
    }
}

impl Region for Heap {
    fn bytes(&mut self) -> &mut [u8] {
        self.bytes
    }

    fn grow(&mut self, min: usize) -> bool {
        min.checked_next_multiple_of(FRAME_SIZE as usize)
            .and_then(|pages| isize::try_from(pages).ok())
            .is_some_and(|increment| self.resize(increment))
    }

    fn shrink(&mut self, max: usize) -> usize {
        let cut = max / FRAME_SIZE as usize * FRAME_SIZE as usize;
        if cut > 0 && isize::try_from(cut).is_ok_and(|cut| self.resize(-cut)) {
            cut
        } else {
            0
        }
    }
}

/// Reports a refused `free` of `ptr` as a Kernel error, then carries on.
pub fn report_free(name: &str, ptr: NonNull<u8>, freed: Result<(), FreeError>) {
    if let Err(error) = freed {
        kernel_error!("{name}({ptr:p}): {error:?}");
    }
}
