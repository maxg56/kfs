//! The exception stubs: one per vector, all ending in a common one that saves the
//! registers as a `handler::Frame` and calls the Rust handler.

use core::arch::global_asm;

use super::EXCEPTIONS;

unsafe extern "C" {
    // Below: the address of each vector's stub, in vector order.
    static exception_stubs: [u32; EXCEPTIONS];
}

/// The address of each exception's stub, by vector.
pub fn addresses() -> &'static [u32; EXCEPTIONS] {
    // SAFETY: the table below is read-only data of exactly `EXCEPTIONS` words.
    unsafe { &exception_stubs }
}

global_asm!(
    // Bit n set: the CPU pushes an error code for vector n (#DF 8, #TS 10, #NP 11, #SS 12,
    // #GP 13, #PF 14, #AC 17, #CP 21, #VC 29, #SX 30); the other stubs push a 0 in its
    // place, so every Frame has the same layout.
    ".set ERROR_CODES, 0x60227D00",
    ".pushsection .rodata.exception_stubs, \"a\"",
    ".balign 4",
    // Global, so Rust code in another codegen unit can link against it.
    ".global exception_stubs",
    "exception_stubs:",
    ".popsection",
    ".irp vector, 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31",
    "2:",
    ".if !((1 << \\vector) & ERROR_CODES)",
    "push 0",
    ".endif",
    "push \\vector",
    "jmp exception_common",
    // The stub's address goes into the table.
    ".pushsection .rodata.exception_stubs, \"a\"",
    ".long 2b",
    ".popsection",
    ".endr",
    "",
    // The stack holds, lowest address first: vector, error code, EIP, CS, EFLAGS.
    "exception_common:",
    "pushad",
    // A frame whose return address is the faulting EIP (at ESP + 32 + 8): a stack trace
    // from the handler goes on into the function that faulted (ADR 0005).
    "push dword ptr [esp + 40]",
    "push ebp",
    "mov ebp, esp",
    // The Frame starts at the `pushad` block.
    "lea eax, [ebp + 8]",
    // Rust code expects DF clear and ESP 16-byte aligned at a `call` (S128).
    "cld",
    "and esp, -16",
    "sub esp, 12",
    "push eax",
    "call exception_handler",
    "mov esp, ebp",
    "add esp, 8",
    "popad",
    // Drops the vector and the error code; `iretd` restores EIP, CS and EFLAGS.
    "add esp, 8",
    "iretd",
);
