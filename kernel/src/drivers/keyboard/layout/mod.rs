use core::sync::atomic::{AtomicUsize, Ordering};

mod tables;

pub use tables::{FR_AZERTY, US_QWERTY};

/// A layout: for each scancode below its length, the character without modifier, with Shift
/// and with AltGr, or `'\0'` for a key that types none. A table can be shorter than another
/// (the AltGr one is empty for US QWERTY); a scancode past it types nothing. Dead keys are
/// not modelled: the key gives its plain character (`^` and `¨` in AZERTY).
pub struct Layout {
    /// Short name the Shell's `layout` command takes and prints.
    pub name: &'static str,
    plain: &'static [char],
    shifted: &'static [char],
    altgr: &'static [char],
}

impl Layout {
    /// The character `scancode` types, or `None` for a key that types none or a scancode past
    /// the table. AltGr wins over Shift: AltGr+Shift gives the AltGr character.
    pub(super) fn translate(&self, scancode: u8, shift: bool, altgr: bool) -> Option<char> {
        let table = match (altgr, shift) {
            (true, _) => self.altgr,
            (false, true) => self.shifted,
            (false, false) => self.plain,
        };
        match table.get(scancode as usize) {
            Some(&c) if c != '\0' => Some(c),
            _ => None,
        }
    }
}

/// Every layout the Shell can choose; the active one is an index into it.
pub static LAYOUTS: [&Layout; 2] = [&US_QWERTY, &FR_AZERTY];

/// Index in [`LAYOUTS`] of the layout the Decoder types through. An atomic, so the `kmain`
/// loop changes it and the IRQ1 context reads it for each scancode with no lock and no
/// write to the Decoder.
static ACTIVE: AtomicUsize = AtomicUsize::new(0);

/// The layout the keyboard types through now.
pub fn active() -> &'static Layout {
    LAYOUTS[ACTIVE.load(Ordering::Relaxed)]
}

/// Makes the layout called `name` (`us`, `fr`) the active one from the next scancode on, and
/// returns `false`, changing nothing, for any other name.
pub fn set_active(name: &str) -> bool {
    match LAYOUTS.iter().position(|layout| layout.name == name) {
        Some(index) => {
            ACTIVE.store(index, Ordering::Relaxed);
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests;
