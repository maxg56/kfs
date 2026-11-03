use crate::sync::SpinLock;

use super::COUNT;
use super::lines::Terminal;

/// Every Terminal and which one is the Active Terminal; reached only through [`TERMINALS`].
pub(super) struct Terminals {
    /// The Terminals, indexed from 0 (F1) to `COUNT - 1`.
    pub(super) all: [Terminal; COUNT],
    /// Index in `all` of the Active Terminal.
    pub(super) active: usize,
}

impl Terminals {
    const fn new() -> Self {
        Self {
            all: [const { Terminal::new() }; COUNT],
            active: 0,
        }
    }

    /// The Active Terminal.
    pub(super) fn active(&mut self) -> &mut Terminal {
        &mut self.all[self.active]
    }

    /// Makes the Terminal at `index` the Active Terminal and shows it on the VGA buffer.
    ///
    /// # Panics
    ///
    /// If `index` is not below `COUNT`, from the array indexing.
    pub(super) fn switch_to(&mut self, index: usize) {
        self.active = index;
        self.all[index].show();
    }
}

/// One lock for the lot rather than one per Terminal: every operation either touches
/// only the Active Terminal or changes which one that is, and a switch must not
/// interleave with a print (the print would land on one Terminal and be shown as
/// another). The lock is the only way to reach any Terminal.
///
/// The lock isn't reentrant: printing while it is held spins forever. A panic inside
/// `_print` still prints, because [`PanicWriter::new`] force-unlocks it.
///
/// [`PanicWriter::new`]: super::PanicWriter::new
pub(super) static TERMINALS: SpinLock<Terminals> = SpinLock::new(Terminals::new());

#[cfg(test)]
mod tests;
