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
    pub(super) const fn encode(self) -> u16 {
        (self.color.0 as u16) << 8 | self.byte as u16
    }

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
