# Recursive Page Directory

Once paging is on, the Kernel reaches memory only through virtual addresses, yet Page Tables are named by physical ones. The Kernel's Page Directory therefore maps itself: its last entry (1023) points at its own Frame. The CPU then sees, through that entry, the 1024 Page Tables at `0xFFC00000 + index * 4096` and the Page Directory itself at `0xFFFFF000`, so the entry mapping any address `a` is the `u32` at `0xFFC00000 + (a >> 12) * 4`. No extra mapping is needed to read or edit a table, and every table, including a newly allocated one, is reachable as soon as its directory entry is set.

The cost is the top 4 MiB of the address space, `0xFFC00000..`, which is reserved: the page API (#63) is to refuse mapping anything there and it is not part of the usable Kernel space.

The alternative was a temporary mapping window: one fixed virtual page that is remapped onto whichever table needs editing, with an `invlpg` each time. It saves the 4 MiB, but every table access becomes map, flush, edit, unmap, and the window itself needs a Page Table that is always mapped. The recursive entry is one line of setup and fits a single address space; it would have to be revisited for editing another address space's tables (KFS-5 processes), which can be done by pointing a second directory entry at that space's directory.

The new directory is built in Frames below 4 MiB, which the Boot stub's mapping still reaches at `phys + 0xC0000000` until the switch; `memory::init` refuses the boot otherwise.
