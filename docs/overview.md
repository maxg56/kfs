# kfs overview

kfs is an i386 **Kernel** written in Rust (`no_std`, custom target) for the 42 "Kernel From Scratch" series. GRUB loads it through Multiboot. Milestone KFS-1 is done: boot, a coloured VGA text display, `kprintln!`, a panic screen, keyboard echo, Scrollback and four Terminals.

Vocabulary is defined in [`CONTEXT.md`](../CONTEXT.md) and used as written here (Kernel, Boot stub, Higher half, Page Directory, Page Table, Page, Kernel space, User space, Memory map, Frame, Physical memory manager, Kernel heap, Virtual heap, GDT, Segment selector, IDT, Exception, PIC, IRQ, EOI, Terminal, Active Terminal, VGA buffer, Scrollback, Shell, Command history, Kernel panic, Saved stack, Kernel error, Milestone). Decisions are in the ADRs:

- [0001 Kernel written in Rust](adr/0001-kernel-written-in-rust.md)
- [0002 No external crates](adr/0002-no-external-crates.md)
- [0003 Subject limits](adr/0003-subject-limits.md)
- [0004 GDT at 0x800](adr/0004-gdt-at-0x800.md)
- [0005 Frame pointers always on](adr/0005-frame-pointers-always-on.md)
- [0006 Higher half Kernel](adr/0006-higher-half-kernel.md)
- [0007 Recursive Page Directory](adr/0007-recursive-page-directory.md)
- [0008 Symbol table: a second link](adr/0008-symbol-table-second-link.md)
- [0009 Tests beside their code](adr/0009-tests-beside-their-code.md)
- [0010 Minimal IDT in KFS-3](adr/0010-minimal-idt-in-kfs-3.md)
- [0011 The heap reaches its memory through a byte slice](adr/0011-heap-through-a-byte-slice.md)
- [0012 The `alloc` crate runs on the Kernel heap](adr/0012-alloc-on-the-kernel-heap.md)
- [0013 Pages taken with `kbrk` stop `kmalloc` from growing](adr/0013-brk-pages-stop-the-heap-growing.md)
- [0014 `SpinLock` turns interrupts off while it is held](adr/0014-spinlock-disables-interrupts.md)

The root [`README.md`](../README.md) is the short quick-start; this file goes deeper.

## Prerequisites

Arch package names (see the README): `rustup nasm grub xorriso mtools qemu-system-x86 gdb`. Also `python3` (for `make`, which builds the Symbol table, and `make checklist`). `rust-toolchain.toml` pins `nightly-2026-09-30` with `rust-src`; rustup installs it on first build. `build-std` and custom target specs need nightly (`.cargo/config.toml`).

On distros with `grub2-*` tools, override `GRUB_MKRESCUE` and `GRUB_DIR`.

## Build, run, test

| Command | What it does |
| --- | --- |
| `make` / `make all` | Builds the Kernel with cargo, strips debug info into `build/iso/boot/kernel.bin`, and makes `kfs.iso` with `grub-mkrescue` (BIOS-only and slimmed, to stay under the 10 MB subject limit) |
| `make run` | Boots `kfs.iso` in `qemu-system-i386` |
| `make debug` | Same, halted with a gdb stub on `:1234`; attach to the full (unstripped) `build/cargo/i686-kfs/<profile>/kernel` |
| `make test` | `cargo test`: boots a test build in QEMU with no display; results come over COM1 and the command fails if any test fails |
| `make lint` | `cargo fmt --check`, then `cargo clippy` and `cargo clippy --tests` and `cargo doc --document-private-items` (missing docs, broken intra-doc links) with `-D warnings`; CI runs it once, in the debug leg of the `test` job |
| `make checklist` | Boots the ISO, types the manual-test steps through the QEMU monitor and saves a screenshot per step in `build/checklist/` (`tools/checklist.py`) |
| `make clean` / `fclean` / `re` | Remove `build/`; also remove `kfs.iso`; `fclean` then `all` |

`make` links the Kernel twice: the second link carries the Symbol table built from the first (ADR 0008), so a clean build takes one extra link and a build with nothing changed none. `PROFILE=release make` builds an optimised Kernel (`PROFILE` must be `debug` or `release`); changing it rebuilds the ISO. `KFS_TEST_TIMEOUT` (seconds, default 60) bounds a test run.

## Repository layout

```
boot/boot.asm       Boot stub (NASM): Multiboot header, paging on, stack, call into kmain
boot/symbols.asm    Includes the Symbol table (build/symbols.bin) as read-only data
boot/grub.cfg       GRUB menu: one entry, no timeout
linker.ld           Linker script: higher half Kernel, physical image bounds
i686-kfs.json       Custom target spec (soft-float, panic=abort, no red zone, frame pointers: ADR 0005)
kernel/             The Kernel crate (no dependencies)
  build.rs          Assembles boot.asm and symbols.asm with nasm and links them with lin
  src/              See below; a module with tests is a folder, x/mod.rs + x/tests.rs (ADR 0009), one without stays x.rs;
                    the drivers are split by part:
    terminal/     The Terminals: mod.rs (API), lines/ (mod.rs, edit.rs), scrollback/mod.rs, terminals/mod.rs, writer/mod.rs
    panic/          Kernel panics and Kernel errors: mod.rs, context/mod.rs
    memory/         Physical memory manager: mod.rs (Frame, API), frames/ (mod.rs bitmap, init.rs), pages/mod.rs (page API),
                    blocks/ (mod.rs block allocator core, header.rs, merge/ coalesce and trim),
                    heap/ (mod.rs Heap, Backing, Inspect, HeapError; pages.rs the Region over its Pages),
                    kheap/mod.rs (Kernel heap: Contiguous, kmalloc, kfree, ksize, kbrk), vheap/mod.rs (Virtual heap: AnyFrame,
                    vmalloc, vfree, vsize, vbrk), allocator/mod.rs (the `alloc` crate's `#[global_allocator]`)
    symbols/        The Symbol table lookup: mod.rs, tests.rs
    arch/x86/       Inline assembly and port I/O: cpu.rs, halt.rs, image/mod.rs, reset.rs, stack.rs, port.rs, gdt/, idt/, paging/ (entry/, map/)
    drivers/keyboard/ mod.rs (Key, poll, next_key), decoder/mod.rs, layout/mod.rs, queue/mod.rs
    drivers/vga/    mod.rs (buffer, init), color/mod.rs, cursor/mod.rs, attribute/mod.rs

tools/qemu-runner.sh  Cargo runner: boots Kernel ELFs under QEMU, maps exit codes
tools/checklist.py    Driver for make checklist
tools/symbols.py      Builds the Symbol table from the linked Kernel (nm), demangling Rust names
docs/adr/           Architecture decision records
CONTEXT.md          Domain glossary
```

## Architecture

### Boot

`boot/boot.asm` is the Boot stub. It carries the Multiboot v1 header (flag: memory info), reserves a 64 KiB stack (its bounds exported as `stack_bottom` / `stack_top`), and turns paging on before anything else (ADR 0006): its entry, linked low with the header in `.boot`, fills a provisional Page Table mapping physical 0-4 MiB, points Page Directory entries 0 (identity) and 768 (`0xC0000000`) at it, loads CR3, sets `CR0.PG` and `CR0.WP` and jumps to the Higher half. There it sets the stack, clears the direction flag, zeroes EBP so the stack trace ends there, and calls `kmain(magic, info)` with the loader's EAX and EBX, ESP 16-byte aligned at the `call` as the target's data layout (`S128`) assumes. `kernel/src/main.rs` defines `kmain`: it refuses to continue if the magic is not `0x2BADB002`, loads the Kernel's GDT and IDT, reads the Memory map, hands it to the Physical memory manager and switches to the Kernel's own Page Directory, initialises the Terminals, runs the tests in a test build, and otherwise shows the boot banner and the first Shell prompt, and loops forever: it polls the keyboard, then hands each queued key to `input::dispatch` (see Keyboard and Key dispatcher). A refusal prints the reason and halts (in a test build it aborts the run). The Multiboot info pointer keeps the GDT off it and gives the Memory map.

`linker.ld` links everything but `.boot` at `0xC0000000` above where GRUB loads it (`AT(ADDR(...) - KERNEL_VMA)`), exports the image's physical bounds `kernel_start` / `kernel_end` (read by `arch::x86::kernel_image`) and fails the link if the image ends past the 4 MiB the Boot stub maps. The first 4 MiB stay identity-mapped too until the Kernel's own Page Directory (see Paging) narrows this to the first MiB: the GDT at `0x800`, the VGA buffer and the Multiboot information are reached at their physical addresses.

### GDT

`arch/x86/gdt/` replaces the GDT GRUB left behind, first thing in `kmain`: `descriptor/mod.rs` encodes and decodes a `Descriptor` and holds the access byte and flag values, `guard/mod.rs` checks where the table would land, and `mod.rs` holds the selectors, the table and the code that loads and reads it. The table is one array: the null descriptor, then kernel code, data and stack (ring 0) and user code, data and stack (ring 3), all flat (base 0, limit 4 GiB). `gdt::init` copies it to `0x800` (ADR 0004), `lgdt`s it, loads `DS`/`ES`/`FS`/`GS` with `KERNEL_DATA` and `SS` with `KERNEL_STACK`, and reloads `CS` with `KERNEL_CODE` through a far return. Before copying, it refuses if the table would overlap the Multiboot information structure or the Kernel image (its physical bounds). The Segment selectors are exported constants (`KERNEL_CODE`, `KERNEL_DATA`, `KERNEL_STACK`, `USER_CODE`, `USER_DATA`, `USER_STACK`); `gdt::sgdt` and `gdt::entries` read back the GDTR and the live descriptors. A TSS later is one more row: the GDTR limit and the copy size follow the array's length.

### PIC

`arch/x86/pic/` drives the two 8259 PICs (KFS-4). The BIOS leaves their IRQs 0-7 on vectors 8-15, on top of the Exceptions (#DF, #GP, #PF...), so `pic::init`, called by `kmain` right after `idt::init`, remaps them with ICW1-ICW4: the master (command port `0x20`, data `0x21`) to vectors 32-39, the slave (`0xA0`, `0xA1`) to 40-47, the slave cascaded on IRQ2, 8086 mode, with a write to the unused port `0x80` between the writes (`io_wait`). Afterwards every IRQ is masked but IRQ2 (masks `0xFB` and `0xFF`): each driver unmasks its own with `unmask(irq)` (`mask(irq)` undoes it), which changes one bit of the PIC's mask register. `eoi(irq)` ends an IRQ: an EOI (`0x20`) to the slave if `irq >= 8`, then to the master. `is_spurious(irq)` tells a spurious IRQ7 / IRQ15 by reading the ISR (OCW3 `0x0B`): a spurious IRQ7 gets no EOI, a spurious IRQ15 gets one to the master only (`eoi_spurious`). Which port and bit serve an IRQ, and which ports get an EOI (`lines.rs`), are plain functions tested without hardware; only the port writes are `unsafe`. Interrupts stay off after `init`: the `sti` comes with the IRQ gates.

### IDT and Exceptions

`arch/x86/idt/` gives the CPU Exceptions a handler from KFS-3 on (ADR 0010), so a fault is a Kernel panic instead of a triple fault. `mod.rs` encodes a `Gate` (handler offset, selector, attribute byte) and holds the table, a 256-gate `static`; `idt::init`, right after `gdt::init`, points vectors 0-31 at their stubs as interrupt gates (`0x8E`, ring 0) in `KERNEL_CODE` and `lidt`s the table; vectors 32-255 stay absent and interrupts stay off until the IRQ gates land (no IRQ gate, no `sti` yet; the PIC is already remapped, see PIC). `idt::sidt` reads the IDTR back. `stubs.rs` is the assembly (`global_asm!`): one stub per vector, generated by an `.irp` loop, pushes a 0 where the CPU pushes no error code and the vector, and jumps to a common stub. That one `pushad`s, pushes a frame whose return address is the faulting EIP (ADR 0005), so a trace from the handler goes on into the faulting function, aligns ESP and calls `exception_handler` with a pointer to the `Frame` (the `pushad` block as `Registers`, the vector, the error code, then EIP, CS and EFLAGS as the CPU pushed them); it then restores everything and `iretd`s. `handler.rs` turns the `Frame` into a `Context` (EIP known, ESP as it was before the Exception) and calls `panic::fatal`: a page fault (14) as `page fault at 0x00200000: read, not present, supervisor`, CR2 and the decoded error code (read / write / fetch, present or not, supervisor / user, and `reserved bit`), any other Exception with its name (`#DE divide error`, `#GP general protection`, `#DF double fault`...). `int3` (3) is a Kernel error, `#BP breakpoint at <address of the int3>`, and returns: the stub resumes after it. The panic screen's trace starts at the faulting function's frame (the EBP it had). `reboot` still loads its own empty IDT.

### Physical memory

`multiboot/mod.rs` reads the Multiboot information through `arch::x86::with_identity`, which hands out a slice of conventional memory only (`0x1..0xA0000`, where the loader leaves its data: never the Kernel image, the VGA buffer or the BIOS). It requires flags bit 0 (`mem_lower`/`mem_upper`) and bit 6 (`mmap_length`/`mmap_addr`), so the map buffer, which must be readable the same way, is checked before anything trusts it (ADR 0004 asked for it). It walks the buffer in safe Rust over the bytes: an entry whose `size` is under 20 or runs past `mmap_length` refuses the whole map (refusing is safer than trusting what came before it). Regions are clipped to 4 GiB (those starting above are dropped) and copied, at most 32, with the bounds of the info structure and of the buffer, into a fixed-size `MemoryMap`; an extra usable region is dropped, an extra reserved one refuses the map since it could cover a kept usable one. Nothing reads the loader's structures afterwards. A refusal stops the boot with its reason.

`memory/` is the Physical memory manager. `mod.rs` holds the `PhysAddr` and `Frame` newtypes (a `Frame` is 4 KiB-aligned by construction: `Frame::at` refuses anything else) and the API over the `FRAMES` `SpinLock`: `alloc_frame` (first free Frame), `alloc_frame_at` (one precise Frame, for `kbrk`), `free_frame`, `stats` (total, used and free Frames) and `memory_map`. `frames/` is the bitmap (`init.rs` fills it from the memory map), 1 bit per Frame for all of 4 GiB (128 KiB of `.bss`), 1 = used. `init` marks everything used, frees each Frame wholly inside a usable region, then takes back, range by range, each Frame a reserved region or a fixed range touches: the first MiB (page `0x0` with the GDT, ADR 0004; the BIOS; the VGA buffer), the Kernel image (physical bounds from `linker.ld`, the bitmap included), and the Multiboot info and map buffer. `alloc` scans from a hint (every word before it is full), so it is O(1) while Frames stay free. Errors are a non-fatal `FrameError`: `Unaligned`, `Reserved` (never handed out), `InUse`, `NotAllocated` (double free). `stats().total` is the usable RAM handed over at init, 127 MiB or so under QEMU's default 128 MiB.

### Paging

`arch/x86/paging/` holds the Kernel's own paging structures; it sits in `arch::x86` because writing tables and CR3 is `unsafe`. `entry/mod.rs` encodes an `Entry` (PDE or PTE): the physical address in bits 12-31 and the flags `PRESENT` (0), `WRITABLE` (1), `USER` (2), `ACCESSED` (5) and `DIRTY` (6). Right after the Physical memory manager, `memory::init` calls `paging::init`, which takes three Frames (refusing the boot unless they are below 4 MiB, where the Boot stub's mapping still reaches them) and fills them: a Page Table mapping the first MiB onto itself (the GDT at `0x800`, the VGA buffer), a Page Table mapping the Kernel image at `0xC0000000` above its physical address, `.text`/`.rodata` read-only and `.data`/`.bss` writable from `kernel_rw_start` (`linker.ld`; `CR0.WP` makes ring 0 honour it), and the Page Directory, whose entry 1023 points at itself (ADR 0007). Everything is supervisor only. Then it loads CR3; the Boot stub's tables and its 1-4 MiB identity mapping are left behind. `paging::directory_entry` and `paging::lookup` read the live entries through the recursive mapping: the directory at `0xFFFFF000`, the Page Tables at `0xFFC00000 + index * 4096`.

### Address spaces and the page API

The spaces are named constants in `arch/x86/paging/map/mod.rs`; no other module writes these addresses:

| Space | Range | Rights |
| --- | --- | --- |
| Identity (GDT, VGA buffer) | `0x00000000..0x00100000` | supervisor, fixed at boot |
| Guard (never mapped) | `0x00100000..0x00400000` | — |
| User space | `0x00400000..0xC0000000` | `USER` (no ring 3 code before KFS-5) |
| Kernel space | `0xC0000000..0xFFC00000` | supervisor; the Kernel image is fixed at boot |
| - Kernel image and Kernel heap | `0xC0000000..0xD0000000` (`HEAP_LIMIT`) | physically contiguous heap after the image |
| - Virtual heap | `0xD0000000..0xFFC00000` (`VHEAP`) | Frames scattered, Pages contiguous |
| Recursive mapping | `0xFFC00000..` | supervisor, reserved (ADR 0007) |

`arch::x86::paging::map(page, frame, flags, alloc_table)` writes a Page Table entry through the recursive mapping, under a lock: if the directory entry is absent it takes a Frame from `alloc_table`, points the entry at it (`WRITABLE`, plus `USER` in User space, so the Page Table entry decides), zeroes the new table and reloads CR3, so nothing the CPU cached from the table's old bytes survives. It refuses a misaligned Page or Frame, a mapped Page (`AlreadyMapped`), `USER` outside User space or missing inside it (`WrongSpace`), and anything fixed at boot: the identity and guard ranges, the Kernel image, the recursive range (`Reserved`). `unmap` clears the entry, `invlpg`s it and returns the Frame without freeing it; `kernel_bytes` (`map/bytes.rs`, `unsafe`) returns a byte slice over a range of Kernel space whose Pages are all mapped writable, for the Kernel heap (ADR 0011); `translate` returns the physical address and the flags ("get a page"). `memory/pages/mod.rs` wraps them with the `VirtAddr` and `Page` types (a `Page` is 4 KiB-aligned by construction); its `map` also refuses a Frame the Physical memory manager didn't hand out, so the Kernel image or the first MiB can't get a writable alias. It adds `alloc_page` (a free Frame, then `map`; the Frame goes back if `map` refuses: "create a page") and `free_page` (`unmap`, then `free_frame`). Every refusal is a non-fatal `MapError`; only tables that disagree with the Physical memory manager (a mapped Frame it holds free) end in a Kernel panic.

### Kernel heap

`memory/blocks/mod.rs` is the block allocator core, apart from paging so `vmalloc` can reuse it: `Blocks<R: Region>` keeps a list of blocks over the bytes of a `Region` (`bytes()` is the whole region, `grow(min)` adds at least `min` bytes at its end, `shrink(max)` removes some). It reads and writes headers through that byte slice (`header.rs`), in safe Rust (ADR 0011). Each block is a 16-byte header followed by its payload, so every payload is 16-aligned:

```text
region start                                               region end
| magic | size | state | 0 | payload (size bytes) | magic | size | state | 0 | payload ... |
  u32     u32    u32     u32                        <- next header = this + 16 + size
state: 0 free, 1 used
```

`alloc` is first fit: the first free block big enough, split if the rest can hold a header and 16 bytes, given whole otherwise. If none fits it calls `grow` and takes the block from the added bytes, merged with the last block if that one is free. `free` marks the block free, then walks from the start up to it, merging free neighbours forward and backward. A pointer outside the region or off the 16-byte grid (`Outside`), without a valid header (`BadMagic`) or already free (`DoubleFree`) is refused with a `FreeError` and changes nothing; a header met while walking that has a wrong magic, state, a size off the grid or past the region is a Kernel panic.

`memory/heap/` is what both heaps share: `Heap<B: Backing>` holds the blocks and the end behind one `SpinLock`, so no caller has two locks to order. `brk`, `alloc`, `free` and `size` are its methods; `free` releases the lock before it returns, so `kfree` and `vfree` report a refused pointer as a Kernel error with no heap lock held. A `Backing` is what sets one heap apart: `LIMIT` (the end never goes past it), `TRIM` (whether a free gives the whole free Pages at the end back), `start()` (called once, the first time the end moves, so the Kernel heap's start is found after paging is on) and `back(page)` (puts a Frame behind a new Page). `heap/pages.rs` is the `Region` the blocks sit on: the slice over the heap's Pages (ADR 0011) and the move of the end, which refuses while a `brk` caller holds Pages past the blocks (ADR 0013). `Inspect` (`blocks`, `end`) is what the Shell reads of either heap; `end()` is `None` until the end first moves, and looking never places it.

`memory/kheap/mod.rs` is the Kernel heap (`KERNEL_HEAP`, Backing `Contiguous`), in Kernel space (`0xC0000000..0xFFC00000`) between the Kernel image and `HEAP_LIMIT` (`0xD0000000`), which leaves the rest to `vmalloc`:

```text
0xC0000000        image            heap start                 brk        HEAP_LIMIT       0xFFC00000
|-----------------|-----------------|--------------------------|..........|~~~~~~~~~~~~~~~~|
  Kernel image      Frames boot took  Kernel heap, grows up      unmapped    room for vmalloc
```

`virt = phys + 0xC0000000` all along, so the heap is contiguous in physical memory too. `kbrk(increment)`, like `sbrk`, moves the end by a multiple of 4 KiB and returns the old one: growing takes, one Page at a time, the Frame at the matching physical address with `alloc_frame_at` and maps it; shrinking unmaps and frees, but refuses (`InUse`) to cut into the bytes `kmalloc` has taken; any refusal (`HeapError`: unaligned, past the bounds, in use, Frame already used, Page not mappable) is non-fatal and leaves the end where it was. `Contiguous` never trims (`Box`, `Vec` and `String` free near the end all the time, ADR 0012). The heap starts at the first Page after the Kernel image that is followed by 64 free Frames, since the Frames right after the image go to the paging structures at boot. `kmalloc` is `KERNEL_HEAP.alloc`, which grows the end by whole Pages when no block fits; it returns `None` when it can't grow, which includes while a `kbrk` caller holds Pages past the blocks (the end is then the caller's, ADR 0013). `kfree` reports a refused pointer as a Kernel error and carries on; `ksize` gives a used block's size, `None` for anything else.

### Virtual heap

`memory/vheap/mod.rs` is the Virtual heap (`VIRTUAL_HEAP`, Backing `AnyFrame`): the fixed region `VHEAP`, `0xD0000000` (the Kernel heap's limit) up to the recursive mapping at `0xFFC00000`. `vbrk`, `vmalloc`, `vfree` and `vsize` are the same `Heap` methods as their Kernel heap twins, with the same error rules; only the Backing differs: `back` maps **any** free Frame at the next Page with `alloc_page`, and `TRIM` is on. So after a `vfree`, `Blocks::trim` hands the free bytes at the end of the heap back, and the end moves back by whole Pages, their Frames returned to the Physical memory manager: `vmalloc` then `vfree` on an empty heap maps and unmaps a Page each time, by design. Like the Kernel heap, it neither grows nor trims while a `vbrk` caller holds Pages past the blocks (ADR 0013).

**`kmalloc` versus `vmalloc`**: `kmalloc` memory is contiguous in physical memory as well as in virtual memory (`virt = phys + 0xC0000000`), which a device doing DMA needs, but it can only grow where the next Frames are free, in a region capped at 256 MiB. `vmalloc` memory is contiguous in virtual addresses only: each Page may sit on any Frame, so a large block succeeds even when physical memory is fragmented, but it can't be handed to a device that wants physical contiguity, and every Page costs its own Page Table entry.

### VGA and Terminals

- `drivers/vga/` owns the VGA buffer (80x25 cells at `0xB8000`): `mod.rs` has its size, `init` and the cell reads and writes; `color/mod.rs` the 16 `Color`s, `ColorCode` and `Cell`; `cursor/mod.rs` the hardware cursor (CRT controller ports); `attribute/mod.rs` the attribute controller, programmed so bright backgrounds are colours, not blink. `mod.rs` re-exports them, so callers write `vga::Color`, `vga::move_cursor`.
- `terminal.rs` holds the `Terminal` type: contents, cursor and colour kept apart from the VGA buffer, wrapping and newline handling, and bytes outside printable ASCII shown as a placeholder. There are four Terminals; exactly one is the Active Terminal and is shown on the VGA buffer. All of them sit behind one `SpinLock` together with the Active Terminal's index, so a switch cannot interleave with a print. `kprint!` / `kprintln!` write to the Active Terminal; so does `terminal::Writer`, a `fmt::Write` that takes the lock per `write_str` and shows the Active Terminal on the VGA buffer when dropped. `terminal::echo` handles a key: F1-F4 make that Terminal the Active Terminal, anything else goes to the Active Terminal. `terminal::rewrite_input` rewrites the Shell's input on the cursor's line (see Shell) and `terminal::clear` blanks the Active Terminal (Scrollback included).
- `banner/mod.rs` prints the coloured "42" and the 16 colours (`Color::all`) as swatches at boot.

### Scrollback

Each Terminal keeps 100 lines (`SCROLLBACK`) above the 25 on the VGA buffer. PgUp and PgDn move its view by 24 lines (one screen minus an overlap line), clamped at both ends; output while scrolled up keeps the same lines in view, and the hardware cursor is hidden while its line is scrolled off.

### Keyboard

`drivers/keyboard/` is a polled PS/2 driver split into a producer and a consumer around a key queue: `mod.rs` holds `Key`, the ports, `poll`, `next_key` and the `Keyboard` static, `decoder/mod.rs` the scancodes and the `Decoder`, `layout/mod.rs` the `Layout`s, `queue/mod.rs` the `KeyQueue`; `mod.rs` re-exports them (`keyboard::KeyQueue`). The producer, `poll()`, reads the controller status and data ports (ignoring bytes from the auxiliary device) and feeds a `Decoder` that handles scancode set 1: Shift state, the `0xE0` extended prefix, and a `Layout` table pair (US QWERTY today). It yields a `Key`: `Char`, `Enter`, `Backspace`, `Tab`, `Delete`, the arrows `Left`/`Right`/`Up`/`Down`, `Home`, `End`, `PageUp`, `PageDown` or `Function(n)` (F1-F4 and F12); releases are never reported. The extended keys need the `0xE0` prefix: the same codes without it come from the numeric keypad and are ignored. `poll` pushes the key into a `KeyQueue`: a lock-free ring of 16 keys for one producer and one consumer (two atomic indexes, see the code). `push` drops the key and returns `false` when the queue is full, so the producer never waits; `pop` returns `None` when it is empty. The consumer, `next_key()`, pops it. The queue and the `Decoder` live in one private `Keyboard` static, whose `Sync` rests on `poll` and `next_key` each having a single caller context; the queue alone isn't `Sync`. `poll` takes no lock and prints nothing: that is the rule IRQ1 follows in KFS-4, when it calls `poll` and the `kmain` loop stops polling and waits with `hlt`. Callers never touch a port, so that change doesn't reach them.

### Key dispatcher and the lock rule

`dispatch` in `input/mod.rs` receives every key the `kmain` loop takes from the key queue, with no lock held: F12 runs the stack dump then the stack trace, then the Shell prints its prompt and pending line again (`Shell::redraw`); every other key goes to the Shell. IRQ-driven input (KFS-4) only fills the queue; the loop still drains it into `dispatch`, not into `terminal`.

The lock rule: the Terminals' lock is a leaf. Nothing else is locked or printed while it is held (it isn't reentrant, so a print under it spins forever), and nothing that prints runs on the input path while any lock is held. That is why F12 is handled by the dispatcher rather than inside `terminal::echo`, which holds the lock. The `SpinLock`'s `cli` (ADR 0014) keeps normal code from being interrupted inside a section, but doesn't change this. KFS-4 interrupt handlers must follow the same rule, and stricter: like the keyboard's producer, they take no lock at all (one that waited for a lock held by the code it interrupted would spin forever) and print nothing; they hand their work over through a lock-free queue such as `KeyQueue`.

### Shell

`shell/` is a debug Shell, not a POSIX one: `mod.rs` holds the `Shell`, `completion/mod.rs` the Tab completion, `editor/` the line editor (`mod.rs`, with `LINE_MAX` and `Edit`; `line.rs` the fixed-size `Line`; `line_editor/mod.rs` the `LineEditor`; `history/mod.rs` the `History`), `parse/mod.rs` the split of a line into a command name and its arguments, and `parse_number`, and `commands/` the command table (`mod.rs`, with `help`) and the commands themselves (`system/mod.rs`: `clear`, `echo`, `color`, `reboot`, `halt`; `debug/mod.rs`: `stack`, `gdt`, `panic`; `memory/mod.rs`: `mem`, `page`, `heap`, `dump`). The `kmain` loop owns the `Shell` by value (no `static`, no lock of its own) and the dispatcher hands it keys. It keeps one `LineEditor` and one `History` per Terminal, so each Terminal keeps its own pending line and Command history across F1-F4; it keeps the Active Terminal's index that `terminal::echo` returns for the F1-F4 keys it passes on, so an editing key takes the Terminals' lock once. A `LineEditor` builds a line in a fixed 74-byte buffer (with the 5-column prompt, 79 columns: the cursor never leaves the input row) with a cursor: printable ASCII is inserted at the cursor and refused when the line is full, Backspace and Delete erase before and under it, Left/Right/Home/End move it within the line; Enter returns the line. It also replaces the whole line (history recall) and inserts text at the cursor (completion). It knows nothing about commands, so KFS-4's `get_line` can reuse it. A `History` is a ring of the last 8 lines run: Enter adds a line unless it is empty or repeats the newest, Up and Down step through it, and the first Up keeps the line being typed as a draft that a Down past the newest gives back. Tab completes the command name before the cursor when the cursor ends the line's first word, from `commands::names()`: a unique match gets a trailing space, several get their longest common prefix, and if that adds nothing they are listed on a line of their own before the prompt and line are printed again. After each change the Shell redraws its input with `terminal::rewrite_input(from_col, text, cursor)`, which rewrites the cursor's line from `from_col`, blanks the rest, places the Terminal and hardware cursors and shows the result, under one lock. F1-F4 and PgUp/PgDn go straight to `terminal::echo`, and the first time a Terminal is shown the Shell prints the prompt `kfs> ` on it.

`commands::run` gets the name and the arguments from `parse::parse` and looks the name up in `COMMANDS`, a static slice of `Command { name, usage, help, run }` where `usage` describes the arguments (`"[index]"`, empty for none) and `run` is a named `fn` that gets the arguments and a `&mut dyn fmt::Write` and returns `Result<(), Usage>`; on `Err(Usage)`, `run` prints `usage: <name> <usage>` (commands never print it themselves). An unknown name prints `unknown command: <name>`, an empty line nothing. Arguments are the words between spaces (`split_ascii_whitespace`, no quoting, no allocation); `parse::parse_number` reads a `u32` in decimal or `0x`/`0X` hexadecimal and refuses an empty word, a sign or an overflow. Adding a command is a function in the right file and a row in the table.

`help` prints the table, or with a command name its usage and help. `echo` prints its arguments one space apart. `color <fg> [bg]` calls `terminal::set_color`, so it changes what the Active Terminal prints next; a colour is 0-15 or a kebab-case name (`light-grey`), converted by `Color::from_index` and `Color::from_name` in `drivers/vga/color/mod.rs` from one name table (`Color::all` lists it for the banner), and the background is black if omitted. `clear` (`terminal::clear`), `reboot` and `halt` (`arch::x86::reboot` and `halt_clean`, which also zeroes EAX to EDI and EBP) and `stack` (`stack::dump` then `stack::trace`, as F12) take no argument and refuse any, so a mistyped `reboot now` does nothing but print the usage. `gdt [index]` prints the GDTR from `gdt::sgdt`, then each descriptor from `gdt::entries` (or only the one at `index`) decoded into selector, base, limit, granularity, DPL, code/data/system and its rights, or `absent` when its P bit is clear; an index past the table prints `gdt: no descriptor <i> (0-<n-1>)`, `n` being `gdt::entries().count()`, so the bound follows the table when it grows. `panic` raises a Kernel panic (`panic!`), `panic warn` a Kernel error (`kernel_error!`), to see each without a real fault. `stack`, `gdt` and `panic` add no `unsafe` and no lock. `mem` writes the Memory map's regions (`memory::memory_map`) then the Frame counts (`memory::stats`). `page <addr>` writes what `memory::translate` gives, the physical address and the flags as `PWUAD` (`-` for a clear one), or `not mapped`, and the space `addr` falls in (identity, guard, User space, Kernel space, recursive; the ranges of `arch::x86::paging`). `heap [k|v]` lists the blocks of the Kernel heap or the virtual heap, then the heap's end, or `heap never grew`; it reads either heap as a `&dyn Inspect`. `Blocks::list` copies the first blocks into a fixed array (`Block`: payload address, size, state) and counts them all, taking the heap's lock only for that copy, so printing holds no lock; `Inspect::end` never moves the end, so `heap k` leaves the Kernel heap's start unplaced. At most `HEIGHT - 4` blocks are listed, the rest counted as `... N more blocks`, like `stack`. `dump <addr> [len]` writes `len` bytes (128 by default, 1-256) as lines of 16 in hex and ASCII; it reads them with `arch::x86::paging::read_mapped`, the only `unsafe` involved, which first checks with the tables that every Page of the range is mapped and otherwise reads nothing, so `dump` never page-faults (it prints `dump: <addr>+<len> is not mapped`). A length out of range or an argument that isn't a number prints the usage. Commands print through a `terminal::Writer`, so no lock is held while they run (see the lock rule).

### Stack dump

`stack/` holds three tools: `dump/mod.rs` the stack dump, `trace/mod.rs` the stack trace, `save/mod.rs` the saved copy (below); `mod.rs` keeps the constants they share (the row size, `MAX_FRAMES` and `MAX_ROWS`, which depends on it) and re-exports `dump`, `dump_saved`, `trace`, `trace_saved`, `save` and `with_saved`; `fake.rs` is a fake stack for their tests. `stack::dump(out: &mut dyn fmt::Write)` writes a header (ESP, EBP, the stack bounds, the bytes in use), then one line per 16-byte row from the row holding ESP up to `stack_top`, four 32-bit words in hex each. Words below ESP in the first row are free stack and show as `--------`; the row holding EBP is marked `<- EBP`. At most 9 rows are printed, nearest ESP first, so the dump and a full trace fit the VGA buffer together after the blank line the dispatcher starts with; a last line counts the rows skipped. It takes no lock and doesn't allocate, so any sink works: the dispatcher passes a `terminal::Writer`, tests a fixed-size `testing::Buffer`. `arch::x86` reads ESP, EBP and the stack bounds, and copies the rows shown into a local array with volatile reads (live frames change under it, so no reference to them is made); the formatting itself is safe Rust over that copy, which tests feed a fake stack.

### Symbol table

`symbols/mod.rs` reads the Symbol table (ADR 0008): `u32 count`, the sorted `u32` addresses, `count + 1` `u32` offsets into the names, the names. `Table::lookup(addr)` binary-searches the addresses and returns the name and the offset into it; an empty name (the end of `.text`), an address before the first symbol and a truncated table find nothing. `symbols::table()` wraps the bytes `arch::x86::symbol_table` returns from two linker symbols, the only `unsafe` involved; a build without a table (`cargo test`) has an empty one. `tools/symbols.py` builds it from `nm --defined-only -n` of the first link (text symbols, v0 Rust names demangled, generic arguments dropped, `kernel_text_end` as the end), and `boot/symbols.asm` includes it in `.rodata`, last, so the second link moves no function.

### Stack trace

`stack::trace(out)` (`stack/trace/mod.rs`) follows the chain of saved EBPs from the current one and writes one line per frame, `#0 ret=0x... ebp=0x... name+0x12` (`[ebp + 4]` is the return address, `[ebp]` the caller's EBP; the name is the function holding `ret - 1` in the Symbol table, left out if there is none, and cut to its end behind `..` so the line stays within 79 columns), up to `kmain`'s frame; `stack::trace_from(ebp, out)` starts from a given EBP, e.g. the one an Exception stub saved. The walk stops when EBP is 0 (the Boot stub's), leaves the stack, is misaligned or isn't above the previous one, and after 12 frames (enough to reach `kmain` from the Shell in a debug build), so a corrupted chain can't fault or loop. Every function keeps a frame pointer, in release too (ADR 0005). Same rules as the dump: no lock, no allocation, nothing that panics. The walk reads words through a closure and gets the stack bounds as arguments, so tests run it on a fake stack in an array; the live read is `arch::x86::stack_word`, a volatile read of one word that refuses addresses outside the stack or misaligned.

### Saved stack

`stack::save()` (`stack/save/mod.rs`) is the first thing `panic::fatal` does after `cli`: it copies the Kernel stack's words from the 16-byte row holding ESP up to `stack_top` into `SAVED_STACK`, a `SpinLock<Saved>` in `.bss`. `Saved` is `repr(C)` with 4-byte fields: a magic (`KSTK`), ESP, EBP, the stack bounds, the address of the first word, the number of words copied, the number left out, then a 1024-word (4 KiB) buffer. A deeper stack is cut at 4 KiB and the words left out are counted, not copied. There is one copy: `save` overwrites it, and the panic path's guard against a recursive panic is what stops a second panic from reaching `save`. The copy stays in memory after the halt, and `SAVED_STACK` is an exported symbol, so a debugger (`make debug`, QEMU `-s`) reads it at that address; the lock's layout is Rust's, so look for the magic in the first bytes. `Saved::record` is safe Rust that takes the read as a closure (the live read is `arch::x86::copy_stack`, a volatile copy), so tests run it on a fake stack. The panic screen reads only this copy: `stack::trace_saved` walks the EBP chain through `Saved::word_at` and ends where the copy does, and `stack::dump_saved` writes the nearest 3 rows, as `dump` does for the live stack.

### Kernel panics and Kernel errors

`panic/` handles both. A Kernel panic is fatal: `panic::fatal(reason, &Context)` is the entry point for exception handlers and internal errors, and `panic::handle`, the panic handler for normal builds, sends `panic!` to it with `Reason(info)` (`<message> at <file:line:col>`) and `Context::current()`. `fatal` runs in this order: `cli`; the guard against a recursive panic; the stack saved (`stack::save`, below); the panic screen (`panic::show`), drawn from that copy; the registers cleared and the halt (`arch::x86::halt_clean`: `cli`, EAX to EDI and EBP zeroed, then `hlt` in a loop; ESP stays). The `Context` is built by the caller before `fatal` runs, so it is already a snapshot. The Shell's `halt` goes through `halt_clean` too; `reboot` doesn't. The cleared registers are checked by the `make checklist` steps `halt-registers` and `panic-registers`, which read `info registers` in the QEMU monitor and fail the run if EAX, EBX, ECX, EDX, ESI, EDI or EBP isn't 0. In a test build `panic::fatal` is `testing::fatal` (below), for `panic!` and Exceptions alike. `Context` (`context/mod.rs`) holds the general registers (`arch::x86::Registers`, in `pushad` order, so an exception stub's copy fits it), EIP when an exception handler knows it, EFLAGS, CR0, CR2 and CR3; `Context::current()` reads them through the safe wrappers of `arch::x86` (`registers`, `eflags`, `cr0`, `cr2`, `cr3`), inlined so its EBP is the caller's frame. Its `Display` writes three lines of 8-digit hex (an unknown EIP as `--------`) and is tested on fixed values. The screen is written through a `terminal::PanicWriter`: `PanicWriter::new` force-unlocks the Terminals' lock, makes Terminal 1 the Active Terminal, resets its view and prints `kernel panic: <reason>` in red; the registers, the stack trace (`stack::trace_saved` from the context's EBP) and a short dump (`stack::dump_saved`) follow in the Terminal's colours, both read from the saved copy. A write that would start on the VGA buffer's last row counting from the message's fails, so the message stays in view and a long trace is cut short.

A Kernel error is not fatal: `kernel_error!` (like `println!`) prints `kernel error: <message>` in yellow on a line of its own of the Active Terminal (`terminal::print_error`) and returns. It takes the Terminals' lock, so like any print it must not be called with it held (see the lock rule); from an Exception handler (`int3`) it goes through the same path, so an `int3` with the lock held would spin forever.

| Situation | Outcome |
| --- | --- |
| Corrupted block header in a heap, inconsistent paging structure | Kernel panic |
| Unrecoverable page fault, any other CPU exception | Kernel panic |
| `kmalloc` / `vmalloc` out of memory | not an error: returns `None` |
| `kfree` / `vfree` of an invalid pointer, double free | Kernel error, then ignored |
| `int3` | Kernel error, execution resumes |

### Support modules

- `sync/mod.rs`: a hand-written busy-wait `SpinLock`. Shared mutable state lives behind it, never in a `static mut`. `lock` saves EFLAGS.IF, runs `cli` and takes the lock; the guard restores IF as it was on drop, so nested guards turn interrupts on again only at the outermost drop (ADR 0014). `force_unlock` leaves IF alone (the Kernel panic has already run `cli`). `arch::x86` has the wrappers: `interrupts_enabled`, `enable_interrupts`, `disable_interrupts` and `without_interrupts(f)`, which restores IF the same way.
- `arch/x86/`: the only place for inline assembly (`cli`, `hlt`, the GDT's `lgdt`/`sgdt`, reading ESP, EBP, the general registers, EFLAGS and CR0/CR2/CR3, the IDT's `lidt`/`sidt` and Exception stubs, `reboot`'s `lidt`) and port I/O (`inb`, `outb`, `outl`), per ADR 0001. `mod.rs` only declares the submodules and re-exports their functions, so callers keep writing `x86::halt_forever`, `x86::esp`, and so on. `cpu/mod.rs` has `interrupts_enabled`, `enable_interrupts`, `disable_interrupts`, `without_interrupts`, `halt_forever` and the register reads (`registers`, `eflags`, `cr0`, `cr2`, `cr3`); `halt.rs` has `halt_clean` (`cli`, EAX to EDI and EBP zeroed, `hlt` in a loop: the Shell's `halt` and the end of a Kernel panic); `image/mod.rs` the Kernel image's physical bounds, the Symbol table's bytes and the Boot stub's Page Directory; `port.rs` the port I/O; `gdt/` the GDT (see GDT); `idt/` the IDT (see IDT and Exceptions); `pic/` the 8259 PICs (see PIC); `stack.rs` the Kernel stack's bounds, a copy of its live words and a checked read of one word; `reset.rs` has `reboot`: it waits (a bounded number of status reads) for the 8042 keyboard controller's input buffer to empty, sends it `0xFE` to pulse the CPU reset line, and if that does nothing loads an empty IDT and raises `int3`, a triple fault.
- `drivers/serial.rs`: COM1 (16550) output, compiled in test builds only.

### Tests

`testing/` is a custom test framework (`#![test_runner]`; `buffer.rs` holds the `Buffer` text sink). `make test` builds the Kernel with `cfg(test)`; `tools/qemu-runner.sh` boots it in QEMU without a display, with COM1 on stdout and QEMU's `isa-debug-exit` device. Each `#[test_case]` reports over serial; `ShouldPanic` tests go through the real panic path and then check what was shown (the panic screen tests in `panic/tests.rs`, the `panic` command's in `shell/commands/debug/tests.rs`, the page fault ones in `arch/x86/idt/handler/tests.rs`): there `panic::fatal` is `testing::fatal`, which shows the panic screen as the Kernel does, then runs the test's `check` and carries on with the next test, or reports a failure if no `ShouldPanic` test expected it. The runner exits QEMU with 33 (success, mapped to 0) or 35 (failure), and fails on timeout. A tested module is a folder (ADR 0009): `x/mod.rs` and `x/tests.rs` side by side, the tests declared by `#[cfg(test)] mod tests;` at the bottom of `mod.rs` (the dispatcher's are in `input/tests.rs`). A module without tests stays a single `x.rs`. They reach the module, private items included, through `use super::*;`. Helpers only those tests use live in that `tests.rs`; the ones other modules' tests use too (`vga::read_at`, `terminal::last_printed_line`, ...) stay in the module, marked `#[cfg(test)]`.

What tests cannot cover is in `make checklist`: screenshots of each manual step to compare by eye, the `panic warn` and `panic` commands' screens among them, and the registers after `halt` and `panic`, read through the QEMU monitor.

## Constraints in force

- The Kernel depends on `core` only (plus `compiler_builtins` via `build-std`): no external crates.
- Assembly is the NASM Boot stub plus `asm!` confined to `arch::x86`.
- The target is soft-float with SSE/MMX disabled; the panic strategy is abort.
