//! The CPU state a Kernel panic shows.

use core::fmt;

use crate::arch::x86::{self, Registers};

/// The registers when a Kernel panic was raised: an exception handler fills it from what
/// its stub saved, `panic!` from the registers as they are.
pub struct Context {
    pub regs: Registers,
    /// Where the faulting instruction is, when an exception handler knows it.
    pub eip: Option<u32>,
    pub eflags: u32,
    pub cr0: u32,
    pub cr2: u32,
    pub cr3: u32,
}

impl Context {
    /// The registers as the caller has them, its own ESP and EBP included, so a stack
    /// trace from that EBP starts at its frame.
    #[inline(always)]
    pub fn current() -> Self {
        Self {
            regs: x86::registers(),
            eip: None,
            eflags: x86::eflags(),
            cr0: x86::cr0(),
            cr2: x86::cr2(),
            cr3: x86::cr3(),
        }
    }
}

/// Three lines of 8-digit hex values, each under 80 columns; an unknown EIP shows as
/// `--------`.
impl fmt::Display for Context {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Registers {
            edi,
            esi,
            ebp,
            esp,
            ebx,
            edx,
            ecx,
            eax,
        } = self.regs;
        writeln!(
            f,
            "EAX={eax:08x} EBX={ebx:08x} ECX={ecx:08x} EDX={edx:08x} ESI={esi:08x} EDI={edi:08x}"
        )?;
        write!(f, "ESP={esp:08x} EBP={ebp:08x} EIP=")?;
        match self.eip {
            Some(eip) => write!(f, "{eip:08x}")?,
            None => f.write_str("--------")?,
        }
        writeln!(f, " EFLAGS={:08x}", self.eflags)?;
        writeln!(
            f,
            "CR0={:08x} CR2={:08x} CR3={:08x}",
            self.cr0, self.cr2, self.cr3
        )
    }
}

#[cfg(test)]
mod tests;
