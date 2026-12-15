//! The Kernel's IDT: the 32 CPU Exceptions, each turned into a Kernel panic (a Kernel
//! error for `int3`), then the 16 IRQs, each handed to the `interrupts` callbacks
//! (ADR 0010), and the syscall gate `0x80` (ADR 0015).

#[cfg(test)]
mod call;
mod decode;
mod handler;
#[cfg(test)]
mod raise;
mod slot;
mod software;
mod stubs;

#[cfg(test)]
pub use call::int80;
pub use decode::{GateInfo, Vector, classify};
pub use handler::InterruptFrame;
#[cfg(test)]
pub use raise::raise_irq;
pub use slot::{Handler, HandlerSlot};
pub use software::raise_exception;

use core::arch::asm;

use super::gdt::KERNEL_CODE;
use super::pic;
use crate::sync::SpinLock;

/// Gates in the table: every vector the CPU can raise.
const GATES: usize = 256;
/// Vectors 0-31 are the CPU Exceptions.
const EXCEPTIONS: usize = 32;
/// The PIC's IRQs, on the 16 vectors after the Exceptions (see `pic::init`).
pub const IRQS: usize = 16;
/// Vectors with a gate: the Exceptions and the IRQs. The rest stay absent.
const VECTORS: usize = EXCEPTIONS + IRQS;
const _: () = assert!(EXCEPTIONS == pic::MASTER_OFFSET as usize);
/// Gate attributes: P(7) DPL(6-5) 0(4) type(3-0).
/// 1000_1110: present, ring 0, 32-bit interrupt gate (IF cleared on entry).
const INTERRUPT_GATE: u8 = 0x8E;
/// The syscall gate: 1110_1110, the same but DPL 3, so ring 3 can `int` it (ADR 0015).
const SYSCALL_GATE: u8 = 0xEE;
/// The vector of `int 0x80`, the syscalls.
const SYSCALL_VECTOR: usize = 0x80;

/// One 8-byte gate descriptor, in the layout the CPU reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(transparent)]
struct Gate(u64);

impl Gate {
    /// An absent gate: raising its vector is a #NP (segment not present), itself a Kernel panic.
    const ABSENT: Self = Self(0);

    /// Packs the handler's address, the code segment it runs in and the attribute byte.
    const fn new(offset: u32, selector: u16, attributes: u8) -> Self {
        let offset = offset as u64;
        Self(
            (offset & 0xFFFF)
                | (selector as u64) << 16
                | (attributes as u64) << 40
                | (offset >> 16) << 48,
        )
    }
}

/// The table; it never moves, so its address can stay in the IDTR.
static IDT: SpinLock<[Gate; GATES]> = SpinLock::new([Gate::ABSENT; GATES]);

/// The IDTR: the table's last valid byte offset and its linear address.
#[repr(C, packed)]
pub struct Idtr {
    /// The table's size in bytes, minus one.
    pub limit: u16,
    /// The table's linear address.
    pub base: u32,
}

/// Points the Exception, IRQ and syscall gates at their stubs and loads the table. Interrupts stay off.
pub fn init() {
    let mut idt = IDT.lock();
    for (gate, &stub) in idt.iter_mut().zip(stubs::addresses()) {
        *gate = Gate::new(stub, KERNEL_CODE, INTERRUPT_GATE);
    }
    idt[SYSCALL_VECTOR] = Gate::new(stubs::syscall(), KERNEL_CODE, SYSCALL_GATE);
    let idtr = Idtr {
        limit: (size_of_val(&*idt) - 1) as u16,
        base: idt.as_ptr() as u32,
    };
    // SAFETY: the table lives in a static, so it outlives the IDTR; each present gate
    // points at a stub that saves and restores what it uses and ends with `iretd`.
    unsafe { asm!("lidt [{}]", in(reg) &idtr, options(readonly, nostack, preserves_flags)) };
}

/// Reads the IDTR.
pub fn sidt() -> Idtr {
    let mut idtr = Idtr { limit: 0, base: 0 };
    // SAFETY: `sidt` only stores the IDTR into `idtr`.
    unsafe { asm!("sidt [{}]", in(reg) &mut idtr, options(nostack, preserves_flags)) };
    idtr
}

/// The decoded gate of `vector`, or `None` if it is absent. The lock is held for the read only.
pub fn gate(vector: u8) -> Option<GateInfo> {
    decode::decode(IDT.lock()[usize::from(vector)].0)
}

#[cfg(test)]
mod tests;
