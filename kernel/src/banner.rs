//! What the Kernel shows at boot: "42" in large coloured letters, and the 16 VGA colours
//! as backgrounds, so colour support is visible at a glance.

use crate::drivers::vga::{Color, ColorCode};
use crate::terminal::set_color;
use crate::{kprint, kprintln};

/// "42", one colour per line.
const ART: [(&str, Color); 8] = [
    (r" /$$   /$$  /$$$$$$ ", Color::LightRed),
    (r"| $$  | $$ /$$__  $$", Color::Yellow),
    (r"| $$  | $$|__/  \ $$", Color::LightGreen),
    (r"| $$$$$$$$  /$$$$$$/", Color::LightCyan),
    (r"|_____  $$ /$$____/ ", Color::LightBlue),
    (r"      | $$| $$      ", Color::LightMagenta),
    (r"      | $$| $$$$$$$$", Color::White),
    (r"      |__/|________/", Color::LightGrey),
];

/// Every VGA colour, in palette order.
const PALETTE: [Color; 16] = [
    Color::Black,
    Color::Blue,
    Color::Green,
    Color::Cyan,
    Color::Red,
    Color::Magenta,
    Color::Brown,
    Color::LightGrey,
    Color::DarkGrey,
    Color::LightBlue,
    Color::LightGreen,
    Color::LightCyan,
    Color::LightRed,
    Color::LightMagenta,
    Color::Yellow,
    Color::White,
];

/// Columns each palette colour takes.
const SWATCH: &str = "    ";

/// Prints the banner on the Active Terminal, leaving its colour back at the default.
pub fn show() {
    for (line, color) in ART {
        set_color(ColorCode::new(color, Color::Black));
        kprintln!("{}", line);
    }
    kprintln!();
    for color in PALETTE {
        set_color(ColorCode::new(Color::Black, color));
        kprint!("{}", SWATCH);
    }
    set_color(ColorCode::DEFAULT);
    kprintln!();
}

#[cfg(test)]
mod tests;
