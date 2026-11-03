//! The VGA buffer: 80×25 text-mode cells at `0xB8000`, each a character byte plus a colour byte,
//! and the hardware cursor that blinks on it.

mod attribute;
mod color;
mod cursor;

use attribute::{BLINK, read_mode_control, write_mode_control};
pub use color::{Cell, Color, ColorCode};
use cursor::{CURSOR_END, CURSOR_START, crtc_read, crtc_write};
#[cfg(test)]
pub use cursor::{cursor_visible, hardware_cursor};
pub use cursor::{move_cursor, set_cursor_visible};

/// Columns of the text mode.
pub const WIDTH: usize = 80;
/// Rows of the text mode.
pub const HEIGHT: usize = 25;

const BUFFER: *mut u16 = 0xB8000 as *mut u16;

/// Makes all 16 colours usable as backgrounds and shows the hardware cursor as an underline.
pub fn init() {
    // SAFETY: only blinking and the cursor's shape change; reserved bits are kept.
    unsafe {
        write_mode_control(read_mode_control() & !BLINK);
        // Scanlines 14–15 of the 16-line character cell; bit 5 of CURSOR_START clear = shown.
        crtc_write(CURSOR_START, crtc_read(CURSOR_START) & 0xC0 | 14);
        crtc_write(CURSOR_END, crtc_read(CURSOR_END) & 0xE0 | 15);
    }
}

/// The [`Cell`] at `row` and `col`, read back from the VGA buffer.
///
/// # Panics
///
/// If `row` is not below [`HEIGHT`] or `col` is not below [`WIDTH`].
#[cfg(test)]
pub fn read_at(row: usize, col: usize) -> Cell {
    assert!(row < HEIGHT && col < WIDTH);
    // SAFETY: the index is within the 80×25 buffer, which is always mapped in text mode.
    Cell::decode(unsafe { BUFFER.add(row * WIDTH + col).read_volatile() })
}

/// Writes `cells` starting at (`row`, `col`), clipped to the end of that row.
///
/// # Panics
///
/// If `row` is not below [`HEIGHT`] or `col` is not below [`WIDTH`].
pub fn write_at(row: usize, col: usize, cells: &[Cell]) {
    assert!(row < HEIGHT && col < WIDTH);
    for (i, &cell) in cells.iter().take(WIDTH - col).enumerate() {
        // SAFETY: the index is within the 80×25 buffer, which is always mapped in text mode.
        unsafe {
            BUFFER
                .add(row * WIDTH + col + i)
                .write_volatile(cell.encode())
        };
    }
}
