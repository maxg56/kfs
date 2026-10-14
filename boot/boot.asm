; Boot stub: Multiboot v1 header, a stack, and a jump into the Kernel's Rust entry point.

MB_MAGIC    equ 0x1BADB002
MB_FLAGS    equ (1 << 0) | (1 << 1)        ; page-align modules, provide memory info
MB_CHECKSUM equ -(MB_MAGIC + MB_FLAGS)

STACK_SIZE  equ 16 * 1024

section .multiboot
align 4
    dd MB_MAGIC
    dd MB_FLAGS
    dd MB_CHECKSUM

section .bss
align 16
stack_bottom:
    resb STACK_SIZE
stack_top:

section .text
global _start
extern kmain

_start:
    mov esp, stack_top
    call kmain                             ; never returns

.hang:
    cli
    hlt
    jmp .hang
