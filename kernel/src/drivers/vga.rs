//! The VGA buffer: 80×25 text-mode cells at `0xB8000`, each a character byte plus a colour byte,
//! and the hardware cursor that blinks on it.

use crate::arch::x86::port::{inb, outb};

pub const WIDTH: usize = 80;
pub const HEIGHT: usize = 25;

const BUFFER: *mut u16 = 0xB8000 as *mut u16;

/// CRT controller: write a register index to `CRTC_INDEX`, then read or write it at `CRTC_DATA`.
const CRTC_INDEX: u16 = 0x3D4;
const CRTC_DATA: u16 = 0x3D5;
const CURSOR_START: u8 = 0x0A;
/// Bit of `CURSOR_START` that hides the cursor.
const CURSOR_DISABLE: u8 = 0x20;
const CURSOR_END: u8 = 0x0B;
const CURSOR_HIGH: u8 = 0x0E;
const CURSOR_LOW: u8 = 0x0F;

/// Attribute controller: one port takes an index then a value, alternately; reading
/// `INPUT_STATUS` resets it to expect an index.
const ATTRIBUTE: u16 = 0x3C0;
const ATTRIBUTE_READ: u16 = 0x3C1;
const INPUT_STATUS: u16 = 0x3DA;
/// Mode control register, with bit 5 set so display output stays on while we hold the index.
const MODE_CONTROL: u8 = 0x10 | 0x20;
/// Mode control bit that turns a background's bright bit into "blink" instead.
const BLINK: u8 = 0x08;

/// The 16 colours of the VGA text-mode palette.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Color {
    Black = 0,
    Blue = 1,
    Green = 2,
    Cyan = 3,
    Red = 4,
    Magenta = 5,
    Brown = 6,
    LightGrey = 7,
    DarkGrey = 8,
    LightBlue = 9,
    LightGreen = 10,
    LightCyan = 11,
    LightRed = 12,
    LightMagenta = 13,
    Yellow = 14,
    White = 15,
}

impl Color {
    /// Every colour in palette order, with its kebab-case name.
    const NAMES: [(Self, &'static str); 16] = [
        (Self::Black, "black"),
        (Self::Blue, "blue"),
        (Self::Green, "green"),
        (Self::Cyan, "cyan"),
        (Self::Red, "red"),
        (Self::Magenta, "magenta"),
        (Self::Brown, "brown"),
        (Self::LightGrey, "light-grey"),
        (Self::DarkGrey, "dark-grey"),
        (Self::LightBlue, "light-blue"),
        (Self::LightGreen, "light-green"),
        (Self::LightCyan, "light-cyan"),
        (Self::LightRed, "light-red"),
        (Self::LightMagenta, "light-magenta"),
        (Self::Yellow, "yellow"),
        (Self::White, "white"),
    ];

    /// The colour numbered `index` in the palette, 0 to 15.
    pub fn from_index(index: u32) -> Option<Self> {
        Self::NAMES.get(index as usize).map(|&(color, _)| color)
    }

    /// The colour named `name` in kebab-case, e.g. `light-grey`.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::NAMES
            .iter()
            .find(|&&(_, n)| n == name)
            .map(|&(color, _)| color)
    }
}

/// A foreground and background colour, packed as the VGA buffer stores them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ColorCode(u8);

impl ColorCode {
    /// Light grey on black, as the BIOS leaves text mode.
    pub const DEFAULT: Self = Self::new(Color::LightGrey, Color::Black);

    /// Background in the high nibble, foreground in the low one.
    pub const fn new(foreground: Color, background: Color) -> Self {
        Self((background as u8) << 4 | foreground as u8)
    }
}

/// One character as shown on the VGA buffer, with its colours.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    pub byte: u8,
    pub color: ColorCode,
}

impl Cell {
    pub const BLANK: Self = Self {
        byte: b' ',
        color: ColorCode::DEFAULT,
    };

    /// The cell's layout in VGA memory: colour in the high byte, character in the low one.
    const fn encode(self) -> u16 {
        (self.color.0 as u16) << 8 | self.byte as u16
    }

    #[cfg(test)]
    const fn decode(raw: u16) -> Self {
        Self {
            byte: raw as u8,
            color: ColorCode((raw >> 8) as u8),
        }
    }
}

fn crtc_read(register: u8) -> u8 {
    // SAFETY: the CRT controller's ports are always present in text mode; reading a
    // register only selects it.
    unsafe {
        outb(CRTC_INDEX, register);
        inb(CRTC_DATA)
    }
}

/// # Safety
/// The register and value must leave text mode usable (e.g. cursor registers only).
unsafe fn crtc_write(register: u8, value: u8) {
    // SAFETY: forwarded from the caller.
    unsafe {
        outb(CRTC_INDEX, register);
        outb(CRTC_DATA, value);
    }
}

fn read_mode_control() -> u8 {
    // SAFETY: the standard attribute controller ports; reading 0x3DA only resets its
    // index/value flip-flop. Writing the value back leaves it expecting an index again.
    unsafe {
        inb(INPUT_STATUS);
        outb(ATTRIBUTE, MODE_CONTROL);
        let mode = inb(ATTRIBUTE_READ);
        outb(ATTRIBUTE, mode);
        mode
    }
}

/// # Safety
/// `mode` must be the current mode control value with only harmless bits changed.
unsafe fn write_mode_control(mode: u8) {
    // SAFETY: as in `read_mode_control`; the caller vouches for `mode`.
    unsafe {
        inb(INPUT_STATUS);
        outb(ATTRIBUTE, MODE_CONTROL);
        outb(ATTRIBUTE, mode);
    }
}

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
        unsafe {
            BUFFER
                .add(row * WIDTH + col + i)
                .write_volatile(cell.encode())
        };
    }
}

/// Moves the hardware cursor to (`row`, `col`).
pub fn move_cursor(row: usize, col: usize) {
    assert!(row < HEIGHT && col < WIDTH);
    let position = (row * WIDTH + col) as u16;
    // SAFETY: the cursor location registers only move the cursor.
    unsafe {
        crtc_write(CURSOR_LOW, position as u8);
        crtc_write(CURSOR_HIGH, (position >> 8) as u8);
    }
}

/// Shows or hides the hardware cursor, wherever it is.
pub fn set_cursor_visible(visible: bool) {
    let start = crtc_read(CURSOR_START);
    let start = if visible {
        start & !CURSOR_DISABLE
    } else {
        start | CURSOR_DISABLE
    };
    // SAFETY: only the cursor disable bit changes; the other bits are kept.
    unsafe { crtc_write(CURSOR_START, start) };
}

/// Whether the hardware cursor is shown.
#[cfg(test)]
pub fn cursor_visible() -> bool {
    crtc_read(CURSOR_START) & CURSOR_DISABLE == 0
}

/// Where the hardware cursor is, as (row, column).
#[cfg(test)]
pub fn hardware_cursor() -> (usize, usize) {
    let position = (crtc_read(CURSOR_HIGH) as usize) << 8 | crtc_read(CURSOR_LOW) as usize;
    (position / WIDTH, position % WIDTH)
}

#[test_case]
fn a_color_code_packs_background_high_and_foreground_low() {
    assert_eq!(ColorCode::new(Color::Yellow, Color::Blue).0, 0x1E);
    assert_eq!(ColorCode::new(Color::Black, Color::White).0, 0xF0);
    assert_eq!(ColorCode::DEFAULT.0, 0x07);
}

#[test_case]
fn a_color_is_found_by_its_index_or_its_name() {
    for index in 0..16 {
        let color = Color::from_index(index).unwrap();
        assert_eq!(color as u32, index);
        assert_eq!(
            Color::from_name(Color::NAMES[index as usize].1),
            Some(color)
        );
    }
    assert_eq!(Color::from_index(16), None);
    assert_eq!(Color::from_name("light-grey"), Some(Color::LightGrey));
    assert_eq!(Color::from_name("yellow"), Some(Color::Yellow));
    for name in ["", "LightGrey", "Yellow", "light grey", "grey"] {
        assert_eq!(Color::from_name(name), None, "{name}");
    }
}

#[test_case]
fn a_cell_round_trips_through_its_vga_encoding() {
    let cell = Cell {
        byte: b'A',
        color: ColorCode::new(Color::Red, Color::LightCyan),
    };
    assert_eq!(cell.encode(), 0xB441);
    assert_eq!(Cell::decode(cell.encode()), cell);
}

#[test_case]
fn move_cursor_sets_the_hardware_cursor() {
    move_cursor(24, 79);
    assert_eq!(hardware_cursor(), (24, 79));
    move_cursor(3, 7);
    assert_eq!(hardware_cursor(), (3, 7));
}

#[test_case]
fn the_hardware_cursor_can_be_hidden_and_shown() {
    set_cursor_visible(false);
    assert!(!cursor_visible());
    set_cursor_visible(true);
    assert!(cursor_visible());
}

#[test_case]
fn bright_backgrounds_do_not_blink() {
    // kmain called `init` (through `terminal::init`) before the tests ran.
    assert_eq!(read_mode_control() & BLINK, 0);
}
