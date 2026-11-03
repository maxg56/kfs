use crate::drivers::vga::{Color, ColorCode};
use crate::terminal::set_color;
use crate::{kprint, kprintln};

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

const SWATCH: &str = "    ";

/// Prints the banner on the Active Terminal, leaving its colour back at the default.
pub fn show() {
    for (line, color) in ART {
        set_color(ColorCode::new(color, Color::Black));
        kprintln!("{}", line);
    }
    kprintln!();
    for color in Color::all() {
        set_color(ColorCode::new(Color::Black, color));
        kprint!("{}", SWATCH);
    }
    set_color(ColorCode::DEFAULT);
    kprintln!();
}

#[cfg(test)]
mod tests;
