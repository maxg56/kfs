ENTRY(_start)

/* The Kernel runs in the higher half: virtual = physical + KERNEL_VMA (ADR 0006). */
KERNEL_VMA = 0xC0000000;

SECTIONS
{
    /* GRUB loads the Kernel at 1 MiB, above the BIOS and VGA areas. */
    . = 1M;
    kernel_start = .;

    /* Linked where it is loaded (VMA = LMA): the Multiboot header, which must sit in
       the first 8 KiB of the image, and the Boot stub's entry, which runs before paging. */
    .boot :
    {
        KEEP(*(.multiboot))
        *(.boot)
    }

    /* Everything else is linked KERNEL_VMA higher but still loaded right after .boot. */
    . += KERNEL_VMA;

    .text ALIGN(4K) : AT(ADDR(.text) - KERNEL_VMA)
    {
        *(.text .text.*)
        /* Ends the last function for the Symbol table (tools/symbols.py). */
        kernel_text_end = .;
    }

    .rodata ALIGN(4K) : AT(ADDR(.rodata) - KERNEL_VMA)
    {
        *(.rodata .rodata.*)
        /* Statics holding pointers; read-only since we link statically. */
        *(.data.rel.ro .data.rel.ro.*)
        /* The Symbol table (boot/symbols.asm), last: its size moves only what follows .text,
           so the two links of ADR 0008 give every function the same address. */
        KEEP(*(.symbols))
    }

    .data ALIGN(4K) : AT(ADDR(.data) - KERNEL_VMA)
    {
        /* The Kernel maps the image read-only below this, writable from here (.data, .bss). */
        kernel_rw_start = .;
        *(.data .data.*)
        *(.got .got.*)
        *(.init_array .init_array.*)
    }

    .bss ALIGN(4K) : AT(ADDR(.bss) - KERNEL_VMA)
    {
        *(COMMON)
        *(.bss .bss.*)
    }

    /* Physical end of the image, .bss included (the Boot stub's stack and tables). */
    kernel_end = . - KERNEL_VMA;

    /* panic=abort: nothing unwinds. Left in, the linker places these before
       .text and can push the Multiboot header out of its 8 KiB window. */
    /DISCARD/ :
    {
        *(.eh_frame .eh_frame_hdr)
    }
}

/* The Boot stub's Page Table maps the first 4 MiB only: the image must end below. */
ASSERT(kernel_end <= 4M, "the Kernel image doesn't fit in the 4 MiB the Boot stub maps")
