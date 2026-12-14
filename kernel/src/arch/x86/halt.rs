use core::arch::asm;

/// Stops this CPU for good, leaving nothing of the Kernel in its registers: interrupts
/// off, EAX to EDI and EBP zeroed, then `hlt` in a loop. ESP can't be cleared (it is
/// where the CPU resumes from), and the segment registers stay. Never returns.
pub fn halt_clean() -> ! {
    // SAFETY: only `cli`, register zeroing and `hlt`: nothing is read or written in
    // memory, and the code never returns, so the registers it clobbers (including EBX
    // and EBP, which the compiler may keep for itself) are never used again. The jump
    // back to `hlt` covers an NMI waking the CPU.
    unsafe {
        asm!(
            "cli",
            "xor eax, eax",
            "xor ebx, ebx",
            "xor ecx, ecx",
            "xor edx, edx",
            "xor esi, esi",
            "xor edi, edi",
            "xor ebp, ebp",
            "2:",
            "hlt",
            "jmp 2b",
            options(noreturn, nomem, nostack)
        )
    }
}
