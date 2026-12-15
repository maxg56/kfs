# kfs

An i386 kernel built from scratch for the 42 "Kernel From Scratch" project series, booted by GRUB via Multiboot and grown one milestone at a time.

## Language

### Boot

**Kernel**:
The single freestanding binary that GRUB loads and jumps to; everything kfs ships runs inside it.
_Avoid_: OS, system

**Boot stub**:
The minimal assembly entry that carries the Multiboot header, sets up a stack and hands control to the Kernel's Rust entry point.
_Avoid_: Bootloader, loader, start code

**Higher half**:
The Kernel's virtual addresses from `0xC0000000` up: it runs there, at its physical address plus `0xC0000000`.
_Avoid_: Upper memory, high memory

### CPU

**GDT**:
The Global Descriptor Table the Kernel builds at `0x800`: a null descriptor plus flat kernel and user code, data and stack segments.
_Avoid_: Segment table, descriptor table (alone)

**Segment selector**:
The 16-bit value loaded into a segment register: a GDT index shifted left by 3, plus the requested ring in the low 2 bits.
_Avoid_: Segment, selector index

**IDT**:
The Interrupt Descriptor Table: one gate per vector, telling the CPU which handler to run. It holds a gate for each Exception (vectors 0-31), each IRQ (vectors 32-47) and the Syscall (vector 0x80).
_Avoid_: Interrupt table, vector table

**PIC**:
The two cascaded 8259 Programmable Interrupt Controllers that turn the devices' IRQs into interrupts for the CPU. The Kernel remaps them so IRQs 0-15 land on vectors 32-47, clear of the Exceptions, and masks every IRQ until its driver asks for it.
_Avoid_: Interrupt controller (alone), 8259

**IRQ**:
An interrupt a device raises through the PIC, numbered 0-15 (IRQ1 is the keyboard, whose callback queues the keys the `kmain` loop then takes); IRQ n arrives on vector 32 + n. As opposed to an Exception, raised by the CPU itself.
_Avoid_: Hardware interrupt, interrupt (alone)

**Interrupt handler**:
The callback the Kernel registers for an IRQ (`interrupts::register`), a function that takes the interrupt's frame and runs when the IRQ fires. It takes no lock and prints nothing; whatever it has to hand over goes through a lock-free queue. As opposed to the IDT's stubs, which call it.
_Avoid_: ISR, IRQ handler, hook

**Tick**:
One interrupt of the PIT on IRQ0, 100 a second (`pit::HZ`); `pit::ticks()` counts them since boot. It is the Kernel's only clock: durations are in Ticks, and nothing here reads real time.
_Avoid_: Timer interrupt, jiffy, clock cycle

**Signal**:
A numbered event (0-31: `Tick`, `Key`, then `User(0)` to `User(29)`) that any code raises with `signal::raise`, an Interrupt handler included, and that the Kernel delivers later, outside the interrupt, to the callback registered for it (`signal::register`), from the `kmain` loop. Raising only sets a bit, so a Signal raised twice before the delivery is delivered once. As opposed to an Interrupt handler, which runs inside the interrupt, on the interrupted code's stack, and may take no lock and print nothing: a Signal's callback runs with interrupts on and may do both. The recipient is the Kernel, there are no processes. A Signal can be scheduled (`signal::schedule`, `schedule_every`, `cancel`): a **timer** of the fixed table of 16 raises it after a number of Ticks, once or periodically; the IRQ0 callback checks them on each Tick.
_Avoid_: Event, message, Unix signal

**Syscall**:
A request to the Kernel through `int 0x80`: the number in EAX, the arguments in EBX, ECX, EDX, ESI, EDI, the result (or `-errno`) back in EAX. Gate `0x80` is the one gate ring 3 may use. It runs inside the interrupt, so like an Interrupt handler it takes no lock and prints nothing: `write` queues its bytes and the `kmain` loop prints them. There is no process yet; only ring 0 calls it.
_Avoid_: System call (in code), trap

**EOI**:
End Of Interrupt: the command the Kernel writes to the PIC (to the slave first for IRQs 8-15, then to the master) when it is done with an IRQ, so the PIC can raise the next one on that line.
_Avoid_: Acknowledge, ack

**Exception**:
An interrupt the CPU raises itself, as a fault, a trap such as `int3`, or an abort (vectors 0-31: page fault, general protection, breakpoint...), as opposed to an IRQ from a device.
_Avoid_: Trap, fault (alone), interrupt (alone)

### Memory

**Page Directory**:
The top-level paging structure CR3 points to: 1024 entries, each mapping 4 MiB of virtual addresses through a Page Table.
_Avoid_: PML, page map

**Page**:
A 4 KiB-aligned block of virtual addresses, mapped onto one Frame by a Page Table entry.
_Avoid_: Virtual frame, block

**Page Table**:
A second-level paging structure: 1024 entries, each mapping one 4 KiB page of virtual addresses onto physical memory.
_Avoid_: PT (alone), mapping table

**Kernel space**:
The virtual addresses `0xC0000000..0xFFC00000`: the Kernel image and its heaps, supervisor only.
_Avoid_: Kernel land, high memory

**User space**:
The virtual addresses `0x00400000..0xC0000000`, mapped with the User flag for code running in ring 3 (from KFS-5).
_Avoid_: Userland, low memory

**Memory map**:
The list of physical memory regions, usable RAM or reserved, that the loader passes through the Multiboot information; the Kernel checks it and keeps a fixed-size copy.
_Avoid_: E820 (alone), RAM layout

**Frame**:
A 4 KiB-aligned block of physical memory, the unit the Physical memory manager hands out.
_Avoid_: Physical page, block

**Heap**:
A region of Kernel space whose end moves Page by Page with a brk and whose bytes are carved into blocks; the Kernel heap and the Virtual heap are its two instances.
_Avoid_: Allocator, arena, pool

**Backing**:
What sets one Heap apart from the other: the range of Kernel space it may grow in, and how it puts a Frame behind each new Page.
_Avoid_: Page source, provider

**Kernel heap**:
The physically contiguous region of Kernel space after the Kernel image, grown Page by Page with `kbrk` and carved into blocks by `kmalloc`; the space above it is left to `vmalloc`.
_Avoid_: Kernel memory

**Virtual heap**:
The region of Kernel space from `0xD0000000` to the recursive mapping, contiguous in virtual addresses only (each Page on any free Frame), grown by `vbrk` and carved into blocks by `vmalloc`.
_Avoid_: vmalloc area

**Physical memory manager**:
The bitmap of every Frame below 4 GiB (one bit each, 1 = used) that hands out free Frames of usable RAM.
_Avoid_: PMM, frame allocator (alone)

### Output

**Terminal**:
A logical text surface with its own contents, cursor and colour; several exist, and exactly one is active at a time.
_Avoid_: Screen, console, tty

**Active Terminal**:
The one Terminal currently shown on the VGA buffer and receiving keyboard input.
_Avoid_: Current screen, focused terminal

**VGA buffer**:
The 80×25 hardware text-mode memory at `0xB8000` that displays the Active Terminal.
_Avoid_: Screen, framebuffer, video memory

**Scrollback**:
The fixed-size history of lines a Terminal keeps beyond what fits on the VGA buffer.
_Avoid_: History, backlog

### Errors

**Symbol table**:
The sorted function addresses and names the Kernel carries, built from the linked Kernel by `tools/symbols.py` and linked back in by a second link (ADR 0008); the stack trace uses it to name each frame's function.
_Avoid_: Debug info, symbol file

**Kernel panic**:
A fatal error: the Kernel disables interrupts, saves a copy of its stack, shows the reason, the registers and a stack trace and short dump read from that copy on Terminal 1, then clears its registers and halts for good.
_Avoid_: Crash, fatal error, oops

**Saved stack**:
The copy of the Kernel stack (4 KiB at most, from ESP up) a Kernel panic takes before it shows anything. The panic screen reads it instead of the live stack, and it stays in memory, at the `SAVED_STACK` symbol, for a debugger.
_Avoid_: Stack dump (that is the live view: F12, `stack`), core dump

**Kernel error**:
A non-fatal error: the Kernel reports it, highlighted, on the Active Terminal and carries on.
_Avoid_: Warning, non-fatal panic, soft panic

### Input

**Layout**:
The table that turns a keyboard scancode into a character (US QWERTY or French AZERTY), plain, with Shift or with AltGr; chosen at run time with the Shell's `layout` command and read by the keyboard driver for each scancode.
_Avoid_: Keymap, keyboard language

**Shell**:
The Kernel's debug command interpreter: it reads a line typed after the `kfs> ` prompt on the Active Terminal, runs the built-in command it names and writes the result back; each Terminal has its own pending line. Distinct from the Terminal itself.
_Avoid_: Terminal, console, prompt

**get_line**:
The Kernel's blocking line read, used by the `read` command: it shows a prompt on the Terminal that was Active, waits for keys (still delivering Signals) and returns the line on Enter. Not the Shell, which reads its commands from the `kmain` loop.
_Avoid_: scanf, input()

**Command history**:
The last lines a Terminal's Shell ran, recalled with Up and Down. Not the Scrollback, which keeps output.
_Avoid_: History (alone), log

### Project

**Milestone**:
One subject of the 42 series (KFS-1 through KFS-10), each adding a capability on top of the previous ones.
_Avoid_: Part, step, version
