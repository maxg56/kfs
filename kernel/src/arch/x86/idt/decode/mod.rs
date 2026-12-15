//! A gate descriptor read back into its fields, and what a vector means. Plain functions
//! on integers, tested on fixed bytes.

use super::handler::NAMES;
use super::{EXCEPTIONS, SYSCALL_VECTOR, VECTORS};

/// The kind of a present gate: its type field (bits 3-0 of the attribute byte).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GateKind {
    /// 32-bit interrupt gate (0xE): IF is cleared on entry.
    Interrupt,
    /// 32-bit trap gate (0xF): IF is left as it was.
    Trap,
    /// Task gate (0x5).
    Task,
    /// Any other type (16-bit gates, reserved ones), with its value.
    Other(u8),
}

impl GateKind {
    /// The name the Shell shows.
    pub fn name(self) -> &'static str {
        match self {
            Self::Interrupt => "interrupt",
            Self::Trap => "trap",
            Self::Task => "task",
            Self::Other(_) => "other",
        }
    }
}

/// A present gate, decoded.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GateInfo {
    /// The handler's address (for a task gate, meaningless: the offset bits are unused).
    pub offset: u32,
    /// The code segment the handler runs in.
    pub selector: u16,
    pub kind: GateKind,
    /// The least privileged ring that may raise it with `int` (0-3).
    pub dpl: u8,
}

/// What a vector stands for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Vector {
    /// A CPU Exception, with its mnemonic and name.
    Exception(&'static str),
    /// An IRQ (0-15) of the PICs.
    Irq(u8),
    /// `int 0x80`, the syscalls.
    Syscall,
    /// Anything else.
    Other,
}

/// Decodes the 8 bytes of a gate descriptor; `None` when its P bit (attribute bit 7) is clear.
pub fn decode(raw: u64) -> Option<GateInfo> {
    // Layout: offset 15-0, selector 31-16, 8 reserved bits, attributes 47-40
    // (P, DPL(2), 0, type(4)), offset 31-16.
    let attributes = (raw >> 40) as u8;
    if attributes & 0x80 == 0 {
        return None;
    }
    Some(GateInfo {
        offset: (raw & 0xFFFF) as u32 | ((raw >> 48) as u32) << 16,
        selector: (raw >> 16) as u16,
        kind: match attributes & 0xF {
            0xE => GateKind::Interrupt,
            0xF => GateKind::Trap,
            0x5 => GateKind::Task,
            other => GateKind::Other(other),
        },
        dpl: attributes >> 5 & 3,
    })
}

/// Tells an Exception (0-31) from an IRQ (32-47), the syscalls (0x80) and the rest.
pub fn classify(vector: u8) -> Vector {
    let vector = usize::from(vector);
    if vector < EXCEPTIONS {
        Vector::Exception(NAMES[vector])
    } else if vector < VECTORS {
        Vector::Irq((vector - EXCEPTIONS) as u8)
    } else if vector == SYSCALL_VECTOR {
        Vector::Syscall
    } else {
        Vector::Other
    }
}

#[cfg(test)]
mod tests;
