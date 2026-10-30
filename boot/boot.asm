; Boot stub: Multiboot v1 header, paging into the higher half, a stack, and a jump into
; the Kernel's Rust entry point.

MB_MAGIC    equ 0x1BADB002
MB_FLAGS    equ (1 << 1)                   ; provide memory info (read from KFS-3)
MB_CHECKSUM equ -(MB_MAGIC + MB_FLAGS)

STACK_SIZE  equ 64 * 1024

KERNEL_VMA  equ 0xC0000000                 ; virtual = physical + KERNEL_VMA (linker.ld)
PAGE_RW     equ 0b11                       ; entry flags: Present (bit 0) | Writable (bit 1)
CR0_WP      equ 1 << 16                    ; Write Protect: ring 0 honours read-only pages too
CR0_PG      equ 1 << 31                    ; Paging enable

section .multiboot
align 4
    dd MB_MAGIC
    dd MB_FLAGS
    dd MB_CHECKSUM

section .bss
align 4096                                 ; CR3 and directory entries hold 4 KiB-aligned addresses
global boot_page_directory                 ; CR3 until the Kernel builds its own (tests check it)
                                           ; the loader zeroes .bss: entries not set below are absent
boot_page_directory:
    resd 1024
boot_page_table:                           ; maps the first 4 MiB (1024 pages of 4 KiB)
    resd 1024
align 16                                   ; the ABI's stack alignment, and the stack dump's 16-byte rows
global stack_bottom, stack_top             ; the Kernel's stack bounds, read by arch::x86::stack_bounds
stack_bottom:
    resb STACK_SIZE
stack_top:

; Runs at its physical address, before paging: linked low (linker.ld), so every
; higher half symbol it touches has KERNEL_VMA taken off. EAX and EBX hold the
; loader's magic and info for kmain, so only ECX, EDX and EDI are used here.
section .boot progbits alloc exec
global _start
_start:
    ; Page i of the table maps physical i * 4 KiB, from the last page down to 0.
    mov edi, boot_page_table - KERNEL_VMA
    mov ecx, 1023
.map:
    mov edx, ecx
    shl edx, 12
    or edx, PAGE_RW
    mov [edi + ecx * 4], edx
    dec ecx
    jns .map

    ; The same table twice: directory entry 0 maps 0-4 MiB onto itself (the code below
    ; runs there until the jump), entry 768 (0xC0000000 >> 22) maps 0xC0000000-0xC0400000.
    mov edx, boot_page_table - KERNEL_VMA + PAGE_RW
    mov [boot_page_directory - KERNEL_VMA], edx
    mov [boot_page_directory - KERNEL_VMA + 768 * 4], edx

    mov edx, boot_page_directory - KERNEL_VMA
    mov cr3, edx                           ; CR3 takes the directory's physical address
    mov edx, cr0
    or edx, CR0_PG | CR0_WP
    mov cr0, edx
    mov edx, higher_half                   ; an absolute jump: EIP leaves the identity mapping
    jmp edx

section .text
extern kmain

higher_half:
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
