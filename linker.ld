ENTRY(_start)

SECTIONS
{
    /* GRUB loads the Kernel at 1 MiB, above the BIOS and VGA areas. */
    . = 1M;

    /* The Multiboot header must sit in the first 8 KiB of the image. */
    .text ALIGN(4K) :
    {
        KEEP(*(.multiboot))
        *(.text .text.*)
    }

    .rodata ALIGN(4K) :
    {
        *(.rodata .rodata.*)
        /* Statics holding pointers; read-only since we link statically. */
        *(.data.rel.ro .data.rel.ro.*)
    }

    .data ALIGN(4K) :
    {
        *(.data .data.*)
        *(.got .got.*)
        *(.init_array .init_array.*)
    }

    .bss ALIGN(4K) :
    {
        *(COMMON)
        *(.bss .bss.*)
    }

    /* panic=abort: nothing unwinds. Left in, the linker places these before
       .text and can push the Multiboot header out of its 8 KiB window. */
    /DISCARD/ :
    {
        *(.eh_frame .eh_frame_hdr)
    }
}
