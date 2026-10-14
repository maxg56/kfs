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

### Input

**Shell**:
A command interpreter that reads lines from a Terminal and writes results back to it; distinct from the Terminal itself.
_Avoid_: Terminal, console, prompt

### Project

**Milestone**:
One subject of the 42 series (KFS-1 through KFS-10), each adding a capability on top of the previous ones.
_Avoid_: Part, step, version
