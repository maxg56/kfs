//! A byte slice over mapped Kernel space, for the Kernel heap.

use super::{KERNEL_SPACE, WRITABLE, check, lookup};

/// The `len` bytes of Kernel space at `start`, if every Page they touch is mapped writable.
///
/// # Safety
///
/// The caller is the range's one owner: no other slice or reference to `start..start + len`
/// lives while the returned one does, and the range isn't unmapped meanwhile (ADR 0011).
pub unsafe fn kernel_bytes(start: u32, len: u32) -> Option<&'static mut [u8]> {
    let end = start.checked_add(len)?;
    let writable =
        |page| check(page).is_ok() && lookup(page).is_some_and(|e| e.flags() & WRITABLE != 0);
    if !KERNEL_SPACE.contains(&start)
        || end > KERNEL_SPACE.end
        || !(start & !0xFFF..end).step_by(4096).all(writable)
    {
        return None;
    }
    // SAFETY: every Page of `start..end` is mapped writable Kernel memory, outside the image
    // (`check`), and any bits are valid bytes; the caller owns the range, by its contract.
    Some(unsafe { core::slice::from_raw_parts_mut(start as *mut u8, len as usize) })
}

/// Fills `buf` with the bytes at `start`, or returns `false` and reads nothing if the range
/// wraps past 4 GiB or any Page it touches is not mapped, so it never faults.
pub fn read_mapped(start: u32, buf: &mut [u8]) -> bool {
    let Some(end) = u32::try_from(buf.len())
        .ok()
        .and_then(|n| start.checked_add(n))
    else {
        return false;
    };
    if !(start & !0xFFF..end)
        .step_by(4096)
        .all(|page| lookup(page).is_some())
    {
        return false;
    }
    for (addr, byte) in (start..end).zip(buf) {
        // SAFETY: the Page holding `addr` is mapped (checked above; no interrupt
        // handler unmaps a Page: nothing can unmap it between the check and the read) and any bits are
        // a valid u8. Volatile, as the memory may be a device's or change under us.
        *byte = unsafe { (addr as *const u8).read_volatile() };
    }
    true
}
