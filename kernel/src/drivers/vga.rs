//! The VGA buffer: 80×25 text-mode cells at `0xB8000`, each a character byte plus a colour byte.

pub const WIDTH: usize = 80;
pub const HEIGHT: usize = 25;

const BUFFER: *mut u16 = 0xB8000 as *mut u16;

/// Light grey on black.
pub const DEFAULT_COLOR: u8 = 0x07;
/// Red on black.
pub const RED: u8 = 0x04;

/// One character as shown on the VGA buffer, with its colour byte.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    pub byte: u8,
    pub color: u8,
}

impl Cell {
    pub const BLANK: Self = Self { byte: b' ', color: DEFAULT_COLOR };

    /// The cell's layout in VGA memory: colour in the high byte, character in the low one.
    const fn encode(self) -> u16 {
        (self.color as u16) << 8 | self.byte as u16
    }

    #[cfg(test)]
    const fn decode(raw: u16) -> Self {
        Self { byte: raw as u8, color: (raw >> 8) as u8 }
    }
}

/// The cell shown at (`row`, `col`).
#[cfg(test)]
pub fn read_at(row: usize, col: usize) -> Cell {
    assert!(row < HEIGHT && col < WIDTH);
    // SAFETY: the index is within the 80×25 buffer, which is always mapped in text mode.
    Cell::decode(unsafe { BUFFER.add(row * WIDTH + col).read_volatile() })
}

/// Writes `cells` starting at (`row`, `col`), clipped to the end of that row.
pub fn write_at(row: usize, col: usize, cells: &[Cell]) {
    assert!(row < HEIGHT && col < WIDTH);
    for (i, &cell) in cells.iter().take(WIDTH - col).enumerate() {
        // SAFETY: the index is within the 80×25 buffer, which is always mapped in text mode.
        unsafe { BUFFER.add(row * WIDTH + col + i).write_volatile(cell.encode()) };
    }
}

#[test_case]
fn a_cell_round_trips_through_its_vga_encoding() {
    let cell = Cell { byte: b'A', color: RED };
    assert_eq!(cell.encode(), 0x0441);
    assert_eq!(Cell::decode(cell.encode()), cell);
}
