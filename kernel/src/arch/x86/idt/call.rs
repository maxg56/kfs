//! Raising the syscall vector by software, for tests from ring 0.

use core::arch::asm;

/// Runs `int 0x80` with `number` in EAX and `args` in EBX, ECX, EDX, ESI and EDI, and
/// returns the EAX the syscall left.
pub fn int80(number: u32, args: [u32; 5]) -> u32 {
    let result;
    // SAFETY: gate 0x80 goes to a stub that restores every register but EAX and returns
    // right after the `int`; the stack is as it was.
    unsafe {
        asm!(
            // LLVM keeps ESI for itself, so it goes in through another register.
            "xchg esi, {esi}",
            "int 0x80",
            "xchg esi, {esi}",
            inlateout("eax") number => result,
            in("ebx") args[0],
            in("ecx") args[1],
            in("edx") args[2],
            esi = in(reg) args[3],
            in("edi") args[4],
        )
    };
    result
}
