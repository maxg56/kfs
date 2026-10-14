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
    }

    .data ALIGN(4K) :
    {
        *(.data .data.*)
    }

    .bss ALIGN(4K) :
    {
        *(COMMON)
        *(.bss .bss.*)
    }
}
