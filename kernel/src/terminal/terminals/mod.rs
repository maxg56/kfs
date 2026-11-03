use crate::sync::SpinLock;

use super::COUNT;
use super::lines::Terminal;

pub(super) struct Terminals {
    pub(super) all: [Terminal; COUNT],
    pub(super) active: usize,
}

impl Terminals {
    const fn new() -> Self {
        Self {
            all: [const { Terminal::new() }; COUNT],
            active: 0,
        }
    }

    pub(super) fn active(&mut self) -> &mut Terminal {
        &mut self.all[self.active]
    }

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
