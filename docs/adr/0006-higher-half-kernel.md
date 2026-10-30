# Higher half Kernel

The Kernel is linked at `0xC0000000` plus its physical address (`KERNEL_VMA` in `linker.ld`): GRUB still loads it at 1 MiB, and it runs at `0xC0100000`. The top 1 GiB of every address space is then the Kernel's and the low 3 GiB are free for User space from KFS-5 on, the usual i386 split; `virt = phys + 0xC0000000` stays a constant offset, so the Kernel heap can be physically contiguous for free (KFS-3).

Paging has to be on before any higher half address is used, so the Boot stub turns it on. Its entry (`.boot`) and the Multiboot header are linked low (VMA = LMA), which also gives the ELF a physical entry point that GRUB and QEMU's `-kernel` both accept. It fills one provisional Page Table mapping physical 0-4 MiB in 4 KiB pages, points Page Directory entries 0 and 768 (`0xC0000000 >> 22`) at it, loads CR3, sets `CR0.PG` and `CR0.WP` (so ring 0 honours read-only pages), and jumps to an absolute higher half address. Only then does it set the stack and call `kmain`. 4 KiB pages rather than PSE keep one kind of entry for the Kernel's own tables to replace.

What stays identity-mapped, and why: the first 4 MiB. The GDTR holds a linear address and the GDT sits at `0x800` (ADR 0004); the VGA buffer is at `0xB8000`; and the Multiboot information arrives as a physical address in EBX. The Kernel's own Page Directory (ADR 0007) narrows this to the first MiB, supervisor only: the GDT and the VGA buffer stay where they are, and nothing reads the Multiboot structures after `memory::init` copied them. Page `0x0` stays mapped too, since it holds the GDT, so a null pointer read does not fault.

The provisional table maps 4 MiB, so the image, `.bss` included (stack and boot tables), must end below `0x400000`: an `ASSERT` in `linker.ld` fails the link otherwise.
