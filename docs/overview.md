# kfs overview

kfs is an i386 **Kernel** written in Rust (`no_std`, custom target) for the 42 "Kernel From Scratch" series. GRUB loads it through Multiboot. Milestone KFS-1 is done: boot, a coloured VGA text display, `kprintln!`, a panic screen, keyboard echo, Scrollback and four Terminals.

Vocabulary is defined in [`CONTEXT.md`](../CONTEXT.md) and used as written here (Kernel, Boot stub, GDT, Segment selector, Terminal, Active Terminal, VGA buffer, Scrollback, Milestone). Decisions are in the ADRs:

- [0001 Kernel written in Rust](adr/0001-kernel-written-in-rust.md)
- [0002 No external crates](adr/0002-no-external-crates.md)
- [0003 Subject limits](adr/0003-subject-limits.md)
- [0004 GDT at 0x800](adr/0004-gdt-at-0x800.md)

The root [`README.md`](../README.md) is the short quick-start; this file goes deeper.

## Prerequisites

Arch package names (see the README): `rustup nasm grub xorriso mtools qemu-system-x86 gdb`. Also `python3` for `make checklist`. `rust-toolchain.toml` pins `nightly-2026-09-30` with `rust-src`; rustup installs it on first build. `build-std` and custom target specs need nightly (`.cargo/config.toml`).

On distros with `grub2-*` tools, override `GRUB_MKRESCUE` and `GRUB_DIR`.

## Build, run, test

| Command | What it does |
| --- | --- |
| `make` / `make all` | Builds the Kernel with cargo, strips debug info into `build/iso/boot/kernel.bin`, and makes `kfs.iso` with `grub-mkrescue` (BIOS-only and slimmed, to stay under the 10 MB subject limit) |
| `make run` | Boots `kfs.iso` in `qemu-system-i386` |
| `make debug` | Same, halted with a gdb stub on `:1234`; attach to the full (unstripped) `build/cargo/i686-kfs/<profile>/kernel` |
| `make test` | `cargo test`: boots a test build in QEMU with no display; results come over COM1 and the command fails if any test fails |
| `make checklist` | Boots the ISO, types the manual-test steps through the QEMU monitor and saves a screenshot per step in `build/checklist/` (`tools/checklist.py`) |
| `make clean` / `fclean` / `re` | Remove `build/`; also remove `kfs.iso`; `fclean` then `all` |

`PROFILE=release make` builds an optimised Kernel (`PROFILE` must be `debug` or `release`); changing it rebuilds the ISO. `KFS_TEST_TIMEOUT` (seconds, default 60) bounds a test run.

## Repository layout

```
boot/boot.asm       Boot stub (NASM): Multiboot header, stack, call into kmain
boot/grub.cfg       GRUB menu: one entry, no timeout
linker.ld           Linker script
i686-kfs.json       Custom target spec (soft-float, panic=abort, no red zone)
kernel/             The Kernel crate (no dependencies)
  build.rs          Assembles boot.asm with nasm and links it with linker.ld
  src/              See below
tools/qemu-runner.sh  Cargo runner: boots Kernel ELFs under QEMU, maps exit codes
tools/checklist.py    Driver for make checklist
docs/adr/           Architecture decision records
CONTEXT.md          Domain glossary
```

## Architecture

### Boot

`boot/boot.asm` is the Boot stub. It carries the Multiboot v1 header (flag: memory info), reserves a 64 KiB stack, clears the direction flag, and calls `kmain(magic, info)` with the loader's EAX and EBX. `kernel/src/main.rs` defines `kmain`: it refuses to continue if the magic is not `0x2BADB002`, loads the Kernel's GDT, initialises the Terminals, runs the tests in a test build, and otherwise shows the boot banner and loops forever polling the keyboard and echoing keys. A refusal prints the reason and halts (in a test build it aborts the run). The Multiboot info pointer is only used to keep the GDT off it.

### GDT

`arch/x86/gdt.rs` replaces the GDT GRUB left behind, first thing in `kmain`. The table is one array: the null descriptor, then kernel code, data and stack (ring 0) and user code, data and stack (ring 3), all flat (base 0, limit 4 GiB). `gdt::init` copies it to `0x800` (ADR 0004), `lgdt`s it, loads `DS`/`ES`/`FS`/`GS` with `KERNEL_DATA` and `SS` with `KERNEL_STACK`, and reloads `CS` with `KERNEL_CODE` through a far return. Before copying, it refuses if the table would overlap the Multiboot information structure or the Kernel image. The Segment selectors are exported constants (`KERNEL_CODE`, `KERNEL_DATA`, `KERNEL_STACK`, `USER_CODE`, `USER_DATA`, `USER_STACK`); `gdt::sgdt` and `gdt::entries` read back the GDTR and the live descriptors. A TSS later is one more row: the GDTR limit and the copy size follow the array's length.

### VGA and Terminals

- `drivers/vga.rs` owns the VGA buffer (80x25 cells at `0xB8000`): the 16 `Color`s, `ColorCode`, `Cell`, and the hardware cursor (CRT controller ports). It also programs the attribute controller so bright backgrounds are colours, not blink.
- `terminal.rs` holds the `Terminal` type: contents, cursor and colour kept apart from the VGA buffer, wrapping and newline handling, and bytes outside printable ASCII shown as a placeholder. There are four Terminals; exactly one is the Active Terminal and is shown on the VGA buffer. All of them sit behind one `SpinLock` together with the Active Terminal's index, so a switch cannot interleave with a print. `kprint!` / `kprintln!` write to the Active Terminal. `terminal::echo` handles a key: F1-F4 make that Terminal the Active Terminal, anything else goes to the Active Terminal.
- `banner.rs` prints the coloured "42" and the 16 colours as swatches at boot.

### Scrollback

Each Terminal keeps 100 lines (`SCROLLBACK`) above the 25 on the VGA buffer. PgUp and PgDn move its view by 24 lines (one screen minus an overlap line), clamped at both ends; output while scrolled up keeps the same lines in view, and the hardware cursor is hidden while its line is scrolled off.

### Keyboard

`drivers/keyboard.rs` is a polled PS/2 driver. `next_key()` reads the controller status and data ports (ignoring bytes from the auxiliary device) and feeds a `Decoder` that handles scancode set 1: Shift state, the `0xE0` extended prefix, and a `Layout` table pair (US QWERTY today). It yields a `Key`: `Char`, `Enter`, `Backspace`, `PageUp`, `PageDown` or `Function(1..=4)`; releases are never reported. Callers never touch a port, so IRQ-driven input (KFS-4) can replace the polling without changing them.

### Panic

`panic.rs` is the panic handler for normal builds. It disables interrupts, guards against a recursive panic, and calls `terminal::print_panic`, which force-unlocks the Terminals' lock, makes Terminal 1 the Active Terminal, resets its view and prints `kernel panic at <file:line>: <message>` in red on the VGA buffer. Then the CPU halts (`cli; hlt`).

### Support modules

- `sync.rs`: a hand-written busy-wait `SpinLock`. Shared mutable state lives behind it, never in a `static mut`. It does not disable interrupts (nothing runs in interrupt context yet).
- `arch/x86/`: the only place for inline assembly (`cli`, `hlt`, the GDT's `lgdt`/`sgdt`) and port I/O (`inb`, `outb`, `outl`), per ADR 0001.
- `drivers/serial.rs`: COM1 (16550) output, compiled in test builds only.

### Tests

`testing.rs` is a custom test framework (`#![test_runner]`). `make test` builds the Kernel with `cfg(test)`; `tools/qemu-runner.sh` boots it in QEMU without a display, with COM1 on stdout and QEMU's `isa-debug-exit` device. Each `#[test_case]` reports over serial; `ShouldPanic` tests go through the real panic path and then check what was shown (the panic tests in `panic.rs`). The runner exits QEMU with 33 (success, mapped to 0) or 35 (failure), and fails on timeout. Tests live next to the code they cover (`terminal.rs`, `keyboard.rs`, `vga.rs`, `gdt.rs`, `sync.rs`, `panic.rs`, `banner.rs`).

What tests cannot cover is in `make checklist`: screenshots of each manual step to compare by eye. A real panic cannot be typed, so `make test` covers it.

## Constraints in force

- The Kernel depends on `core` only (plus `compiler_builtins` via `build-std`): no external crates.
- Assembly is the NASM Boot stub plus `asm!` confined to `arch::x86`.
- The target is soft-float with SSE/MMX disabled; the panic strategy is abort.
