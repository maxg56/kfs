//! A fake stack for the tests of the saved copy, its trace and its dump.

/// Where the fake stacks start.
pub const BOTTOM: usize = 0x0010_0000;

/// A fake stack of `len` words from [`BOTTOM`] to the returned top, and the `copy` that
/// reads it (the live stack's read, as `Saved::record` takes it): each word is its own address.
pub fn fake_stack(len: usize) -> (usize, impl Fn(usize, &mut [u32]) -> usize) {
    let top = BOTTOM + len * 4;
    let copy = move |addr: usize, buf: &mut [u32]| {
        let count = buf.len().min((top - addr) / 4);
        for (i, word) in buf[..count].iter_mut().enumerate() {
            *word = (addr + i * 4) as u32;
        }
        count
    };
    (top, copy)
}
