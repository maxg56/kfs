//! Raising an Exception's vector by software, for the Shell's `int`: `int` takes an
//! immediate, so a small stub per vector of a fixed list.

use core::arch::asm;

use super::stubs;

/// Raises Exception `vector` as the CPU would, through its gate and stub: #DE (0), #BP (3),
/// #OF (4), #UD (6) or #GP (13). Any other is `false`, and nothing raised: the rest either
/// need a state a software `int` cannot make (#PF's CR2, #DF) or are not worth a stub.
/// Returns only for #BP, a Kernel error.
pub fn raise_exception(vector: u8) -> bool {
    match vector {
        // SAFETY: vector 0 has a gate to a stub that saves and restores every register; it
        // never returns (a Kernel panic).
        0 => unsafe { asm!("int 0") },
        // The one-byte `int3`, so the Kernel error names the instruction itself.
        // SAFETY: vector 3's stub restores every register and returns after the `int3`.
        3 => unsafe { asm!("int3") },
        // SAFETY: as vector 0.
        4 => unsafe { asm!("int 4") },
        // SAFETY: as vector 0.
        6 => unsafe { asm!("int 6") },
        // #GP pushes an error code, which a software `int` never does: the stub would read
        // EIP as the code. So build the frame the CPU would (EFLAGS, CS, EIP, error code 0)
        // and jump to the stub; its `iretd` would resume at label 2. EAX and ECX by name: a
        // `reg` could be EBP, the frame pointer. `push cs` assembles to a 16-bit push.
        // SAFETY: the frame is the one a #GP leaves, so the stub reads it as it does a real
        // one; like vector 0, it never returns, and a return would be to label 2 with EAX
        // clobbered, which is declared.
        13 => unsafe {
            asm!(
                "pushfd",
                "mov eax, cs",
                "push eax",
                "lea eax, [2f]",
                "push eax",
                "push 0",
                "jmp ecx",
                "2:",
                out("eax") _,
                in("ecx") stubs::addresses()[13],
            )
        },
        _ => return false,
    }
    true
}
