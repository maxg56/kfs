use super::{Key, Layout, layout};

/// The scancode prefix of extended keys such as PgUp, PgDn and the arrows; without it,
/// the same codes are the numeric keypad's, which types nothing.
const EXTENDED: u8 = 0xE0;
const RELEASE_BIT: u8 = 0x80;
const LEFT_SHIFT: u8 = 0x2A;
/// With the `0xE0` prefix, the right Alt key, AltGr; without it, Left Alt, which types nothing.
const ALT: u8 = 0x38;
const RIGHT_SHIFT: u8 = 0x36;
const ENTER: u8 = 0x1C;
const BACKSPACE: u8 = 0x0E;
const TAB: u8 = 0x0F;
const F1: u8 = 0x3B;
const F4: u8 = 0x3E;
const F12: u8 = 0x58;
const PAGE_UP: u8 = 0x49;
const PAGE_DOWN: u8 = 0x51;
const HOME: u8 = 0x47;
const UP: u8 = 0x48;
const LEFT: u8 = 0x4B;
const RIGHT: u8 = 0x4D;
const END: u8 = 0x4F;
const DOWN: u8 = 0x50;
const DELETE: u8 = 0x53;

/// Turns the keyboard's scancode stream into [`Key`]s, keeping Shift, AltGr and the `0xE0` prefix between bytes.
pub struct Decoder {
    /// A fixed layout, or `None` to follow the active one, loaded afresh for each scancode.
    layout: Option<&'static Layout>,
    left_shift: bool,
    right_shift: bool,
    altgr: bool,
    extended: bool,
}

impl Decoder {
    /// A decoder with no key held that types characters through `layout`, whatever the active layout: for tests.
    #[cfg(test)]
    pub const fn new(layout: &'static Layout) -> Self {
        Self::with(Some(layout))
    }

    /// A decoder with no key held that types through whichever layout is active when each
    /// scancode arrives (`layout::set_active`): changing the layout never writes to it, so
    /// the modifiers it holds stay right.
    pub const fn following_active() -> Self {
        Self::with(None)
    }

    const fn with(layout: Option<&'static Layout>) -> Self {
        Self {
            layout,
            left_shift: false,
            right_shift: false,
            altgr: false,
            extended: false,
        }
    }

    /// Consumes one `scancode` and returns the [`Key`] it completes, if any.
    ///
    /// Prefix bytes, key releases and Shift itself return `None`.
    pub fn feed(&mut self, scancode: u8) -> Option<Key> {
        if scancode == EXTENDED {
            self.extended = true;
            return None;
        }
        let extended = core::mem::replace(&mut self.extended, false);
        let released = scancode & RELEASE_BIT != 0;
        let code = scancode & !RELEASE_BIT;
        if extended {
            // Extended keys never touch Shift: the `E0 2A` of some keys is not Shift.
            if code == ALT {
                self.altgr = !released;
                return None;
            }
            if released {
                return None;
            }
            return match code {
                PAGE_UP => Some(Key::PageUp),
                PAGE_DOWN => Some(Key::PageDown),
                HOME => Some(Key::Home),
                UP => Some(Key::Up),
                LEFT => Some(Key::Left),
                RIGHT => Some(Key::Right),
                END => Some(Key::End),
                DOWN => Some(Key::Down),
                DELETE => Some(Key::Delete),
                _ => None,
            };
        }
        match code {
            LEFT_SHIFT => self.left_shift = !released,
            RIGHT_SHIFT => self.right_shift = !released,
            _ if released => {}
            ENTER => return Some(Key::Enter),
            BACKSPACE => return Some(Key::Backspace),
            TAB => return Some(Key::Tab),
            F1..=F4 => return Some(Key::Function(code - F1 + 1)),
            F12 => return Some(Key::Function(12)),
            _ => {
                let layout = self.layout.unwrap_or_else(layout::active);
                return layout
                    .translate(code, self.left_shift || self.right_shift, self.altgr)
                    .map(Key::Char);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests;
