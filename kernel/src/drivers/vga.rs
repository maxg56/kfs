//! The VGA buffer: 80×25 text-mode cells at `0xB8000`, each a character byte plus a colour byte.

pub const WIDTH: usize = 80;
pub const HEIGHT: usize = 25;

const BUFFER: *mut u16 = 0xB8000 as *mut u16;

/// Light grey on black.
const DEFAULT_COLOR: u8 = 0x07;

/// The character shown at (`row`, `col`).
#[cfg(test)]
pub fn read_at(row: usize, col: usize) -> u8 {
    assert!(row < HEIGHT && col < WIDTH);
    // SAFETY: the index is within the 80×25 buffer, which is always mapped in text mode.
    unsafe { BUFFER.add(row * WIDTH + col).read_volatile() as u8 }
}

/// Writes `text` starting at (`row`, `col`), clipped to the end of that row.
pub fn write_at(row: usize, col: usize, text: &[u8]) {
    assert!(row < HEIGHT && col < WIDTH);
    for (i, &byte) in text.iter().take(WIDTH - col).enumerate() {
        let cell = (DEFAULT_COLOR as u16) << 8 | byte as u16;
        // SAFETY: the index is within the 80×25 buffer, which is always mapped in text mode.
        unsafe { BUFFER.add(row * WIDTH + col + i).write_volatile(cell) };
    }
}
