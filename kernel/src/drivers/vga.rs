//! The VGA buffer: 80×25 text-mode cells at `0xB8000`, each a character byte plus a colour byte.

pub const WIDTH: usize = 80;
pub const HEIGHT: usize = 25;

const BUFFER: *mut u16 = 0xB8000 as *mut u16;

/// Light grey on black.
const DEFAULT_COLOR: u8 = 0x07;

/// Blanks every cell, wiping whatever the BIOS and GRUB left on screen.
pub fn clear() {
    let blank = (DEFAULT_COLOR as u16) << 8 | b' ' as u16;
    for i in 0..WIDTH * HEIGHT {
        // SAFETY: `i` is within the 80×25 buffer, which is always mapped in text mode.
        unsafe { BUFFER.add(i).write_volatile(blank) };
    }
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
