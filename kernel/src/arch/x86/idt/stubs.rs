//! The interrupt stubs: one per vector (the Exceptions, then the IRQs), all ending in a
//! common one that saves the registers as a `handler::InterruptFrame` and calls the Rust handler.

use core::arch::global_asm;

use super::VECTORS;

unsafe extern "C" {
    // Below: the address of each vector's stub, in vector order.
    static interrupt_stubs: [u32; VECTORS];
    // Below: the stub of vector 0x80, which is not in the table above.
    fn interrupt_stub_syscall();
}

/// The address of each stub, by vector: the Exceptions' (0-31), then the IRQs' (32-47).
pub fn addresses() -> &'static [u32; VECTORS] {
    // SAFETY: the table below is read-only data of exactly `VECTORS` words.
    unsafe { &interrupt_stubs }
}

/// The address of the syscall gate's stub (vector `0x80`).
pub fn syscall() -> u32 {
    interrupt_stub_syscall as *const () as usize as u32
}

global_asm!(
    // Bit n set: the CPU pushes an error code for vector n (#DF 8, #TS 10, #NP 11, #SS 12,
    // #GP 13, #PF 14, #AC 17, #CP 21, #VC 29, #SX 30); the other stubs push a 0 in its
    // place, so every InterruptFrame has the same layout. An IRQ has none: every bit past 31 is 0.
    ".set ERROR_CODES, 0x60227D00",
    ".pushsection .rodata.interrupt_stubs, \"a\"",
    ".balign 4",
    // Global, so Rust code in another codegen unit can link against it.
    ".global interrupt_stubs",
    "interrupt_stubs:",
    ".popsection",
    ".irp vector, 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,32,33,34,35,36,37,38,39,40,41,42,43,44,45,46,47",
    // Named and global, so the Symbol table names a gate's handler (`idt`, stack traces)
    // and Rust can take the labels' addresses in tests.
    ".global interrupt_stub_\\vector",
    "interrupt_stub_\\vector:",
    ".if (\\vector >= 32) || !((1 << \\vector) & ERROR_CODES)",
    "push 0",
    ".endif",
    "push \\vector",
    "jmp interrupt_common",
    // The stub's address goes into the table.
    ".pushsection .rodata.interrupt_stubs, \"a\"",
    ".long interrupt_stub_\\vector",
    ".popsection",
    ".endr",
    // Vector 0x80 (`int 0x80`): same shape, a 0 for the error code the CPU does not push.
    ".global interrupt_stub_syscall",
    "interrupt_stub_syscall:",
    "push 0",
    "push 0x80",
    "jmp interrupt_common",
    "",
    // The stack holds, lowest address first: vector, error code, EIP, CS, EFLAGS.
    ".global interrupt_common",
    "interrupt_common:",
    "pushad",
    // A frame whose return address is the interrupted EIP (at ESP + 32 + 8): a stack trace
    // from the handler goes on into the function that faulted or was interrupted (ADR 0005).
    "push dword ptr [esp + 40]",
    "push ebp",
    "mov ebp, esp",
    // The InterruptFrame starts at the `pushad` block.
    "lea eax, [ebp + 8]",
    // Rust code expects DF clear and ESP 16-byte aligned at a `call` (S128).
    "cld",
    "and esp, -16",
    "sub esp, 12",
    "push eax",
    "call interrupt_handler",
    "mov esp, ebp",
    "add esp, 8",
    "popad",
    // Drops the vector and the error code; `iretd` restores EIP, CS and EFLAGS.
    "add esp, 8",
    "iretd",
);
