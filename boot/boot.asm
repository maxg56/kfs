; Boot stub: Multiboot v1 header, a stack, and a jump into the Kernel's Rust entry point.

MB_MAGIC    equ 0x1BADB002
MB_FLAGS    equ (1 << 1)                   ; provide memory info (read from KFS-3)
MB_CHECKSUM equ -(MB_MAGIC + MB_FLAGS)

STACK_SIZE  equ 64 * 1024

section .multiboot
align 4
    dd MB_MAGIC
    dd MB_FLAGS
    dd MB_CHECKSUM

section .bss
align 16                                   ; the ABI's stack alignment, and the stack dump's 16-byte rows
global stack_bottom, stack_top             ; the Kernel's stack bounds, read by arch::x86::stack_bounds
stack_bottom:
    resb STACK_SIZE
stack_top:

section .text
global _start
extern kmain

_start:
    mov esp, stack_top
    cld                                    ; the ABI requires DF=0; Multiboot doesn't promise it
    xor ebp, ebp                           ; kmain saves this EBP: 0 ends the stack trace's walk
    sub esp, 8                             ; with the 8 bytes of arguments, ESP is 16-aligned at
                                           ; the call, as the target's data layout (S128) assumes
    push ebx                               ; kmain(magic, info): cdecl pushes right to left
    push eax
    call kmain                             ; never returns

.hang:
    cli
    hlt
    jmp .hang
