//! The Rust side of the exception stubs: a Kernel panic per exception, a Kernel error for
//! `int3`.

use core::fmt;

use crate::arch::x86::{self, Registers};
use crate::kernel_error;
use crate::panic::{self, Context};

const BREAKPOINT: u32 = 3;
const PAGE_FAULT: u32 = 14;

/// Each exception's mnemonic and name, by vector.
const NAMES: [&str; super::EXCEPTIONS] = [
    "#DE divide error",
    "#DB debug",
    "NMI non-maskable interrupt",
    "#BP breakpoint",
    "#OF overflow",
    "#BR bound range exceeded",
    "#UD invalid opcode",
    "#NM device not available",
    "#DF double fault",
    "coprocessor segment overrun",
    "#TS invalid TSS",
    "#NP segment not present",
    "#SS stack-segment fault",
    "#GP general protection",
    "#PF page fault",
    "reserved exception 15",
    "#MF x87 floating-point error",
    "#AC alignment check",
    "#MC machine check",
    "#XM SIMD floating-point error",
    "#VE virtualization exception",
    "#CP control protection",
    "reserved exception 22",
    "reserved exception 23",
    "reserved exception 24",
    "reserved exception 25",
    "reserved exception 26",
    "reserved exception 27",
    "#HV hypervisor injection",
    "#VC VMM communication",
    "#SX security exception",
    "reserved exception 31",
];

/// What the exception stubs leave on the stack, lowest address first.
#[repr(C)]
struct Frame {
    regs: Registers,
    vector: u32,
    /// The CPU's, or 0 for an exception without one.
    error_code: u32,
    // Pushed by the CPU; no stack switch from ring 0, so no SS:ESP after them.
    eip: u32,
    _cs: u32,
    eflags: u32,
}

/// Called by the common stub with the Frame it saved; returns only for `int3`.
#[unsafe(no_mangle)]
extern "C" fn exception_handler(frame: &Frame) {
    if frame.vector == BREAKPOINT {
        // EIP is past the one-byte `int3` (0xCC): name the instruction itself.
        kernel_error!("{} at {:#010x}", NAMES[BREAKPOINT as usize], frame.eip - 1);
        return;
    }
    let mut regs = frame.regs;
    // `pushad` saved ESP after the stubs' two words and the CPU's three.
    regs.esp += 5 * size_of::<u32>() as u32;
    let ctx = Context {
        regs,
        eip: Some(frame.eip),
        eflags: frame.eflags,
        cr0: x86::cr0(),
        cr2: x86::cr2(),
        cr3: x86::cr3(),
    };
    match frame.vector {
        PAGE_FAULT => panic::fatal(PageFault(ctx.cr2, frame.error_code), &ctx),
        vector => panic::fatal(NAMES[vector as usize], &ctx),
    }
}

/// A page fault at an address with its error code: `page fault at 0x00200000: read, not
/// present, supervisor`, then `, reserved bit` if a table entry had one set.
struct PageFault(u32, u32);

impl fmt::Display for PageFault {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let PageFault(address, code) = *self;
        // Error code bits: P(0) W(1) U(2) RSVD(3) I/D(4).
        let bit = |n: u32| code & 1 << n != 0;
        let access = match (bit(4), bit(1)) {
            (true, _) => "fetch",
            (false, true) => "write",
            (false, false) => "read",
        };
        let present = if bit(0) { "present" } else { "not present" };
        let ring = if bit(2) { "user" } else { "supervisor" };
        write!(
            f,
            "page fault at {address:#010x}: {access}, {present}, {ring}"
        )?;
        if bit(3) {
            f.write_str(", reserved bit")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
