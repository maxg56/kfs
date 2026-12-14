//! Which PIC and bit serve an IRQ, and which ports get its EOI: plain functions, no hardware.

use super::{MASTER_COMMAND, SLAVE_COMMAND};

/// Which PIC serves an IRQ, and which of its lines it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Line {
    /// The PIC's command port.
    pub command: u16,
    /// The line, 0-7, on that PIC; its bit in the mask and ISR registers.
    pub bit: u8,
}

impl Line {
    pub const fn of(irq: u8) -> Self {
        assert!(irq < 16, "the two PICs serve IRQs 0-15");
        Self {
            command: if irq < 8 {
                MASTER_COMMAND
            } else {
                SLAVE_COMMAND
            },
            bit: irq % 8,
        }
    }

    /// The mask register's port.
    pub const fn data(self) -> u16 {
        self.command + 1
    }
}

/// The command ports that get an EOI for `irq`, in order: the slave (if it is a slave IRQ)
/// then the master, since the slave's interrupt came through the master's cascade line.
/// `None` ends the list.
pub(super) const fn eoi_ports(irq: u8) -> [Option<u16>; 2] {
    let line = Line::of(irq);
    if line.command == SLAVE_COMMAND {
        [Some(SLAVE_COMMAND), Some(MASTER_COMMAND)]
    } else {
        [Some(MASTER_COMMAND), None]
    }
}

/// The command ports that get an EOI when `irq` (7 or 15) was spurious: none for IRQ7, as
/// the master never set its ISR bit; the master only for IRQ15, since the master did
/// take the cascade interrupt but the slave did not.
pub(super) const fn spurious_eoi_ports(irq: u8) -> [Option<u16>; 2] {
    if irq == 15 {
        [Some(MASTER_COMMAND), None]
    } else {
        [None, None]
    }
}
