/// One of the 16 colours of the VGA text-mode palette; the discriminant is its hardware number.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Color {
    /// Palette index 0.
    Black = 0,
    /// Palette index 1.
    Blue = 1,
    /// Palette index 2.
    Green = 2,
    /// Palette index 3.
    Cyan = 3,
    /// Palette index 4.
    Red = 4,
    /// Palette index 5.
    Magenta = 5,
    /// Palette index 6.
    Brown = 6,
    /// Palette index 7. The BIOS's default foreground.
    LightGrey = 7,
    /// Palette index 8.
    DarkGrey = 8,
    /// Palette index 9.
    LightBlue = 9,
    /// Palette index 10.
    LightGreen = 10,
    /// Palette index 11.
    LightCyan = 11,
    /// Palette index 12.
    LightRed = 12,
    /// Palette index 13.
    LightMagenta = 13,
    /// Palette index 14.
    Yellow = 14,
    /// Palette index 15.
    White = 15,
}

impl Color {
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

    /// Every colour, in palette order (0 to 15).
    pub fn all() -> impl Iterator<Item = Self> {
        Self::NAMES.into_iter().map(|(color, _)| color)
    }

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

/// A cell's colour byte: background in the high nibble, foreground in the low one.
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

/// One text-mode cell: a character byte and its colours.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    /// The character, as a glyph index of the VGA font.
    pub byte: u8,
    /// The cell's foreground and background.
    pub color: ColorCode,
}

impl Cell {
    /// A space in the default colours.
    pub const BLANK: Self = Self {
        byte: b' ',
        color: ColorCode::DEFAULT,
    };

    /// The cell's layout in VGA memory: colour in the high byte, character in the low one.
    pub(super) const fn encode(self) -> u16 {
        (self.color.0 as u16) << 8 | self.byte as u16
    }

    /// The inverse of [`Self::encode`]: the cell stored as the VGA word `raw`.
    #[cfg(test)]
    pub(super) const fn decode(raw: u16) -> Self {
        Self {
            byte: raw as u8,
            color: ColorCode((raw >> 8) as u8),
        }
    }
}

#[cfg(test)]
mod tests;
