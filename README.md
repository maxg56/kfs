# kfs

An i386 kernel written from scratch in Rust for the 42 "Kernel From Scratch" series. See `CONTEXT.md` for vocabulary and `docs/adr/` for key decisions.

## Prerequisites (Arch)

```sh
sudo pacman -S --needed python rustup nasm grub xorriso mtools qemu-system-x86 gdb
```

`rust-toolchain.toml` pins the nightly; rustup installs it on first build.

The Kernel uses `core` and `alloc` (`Box`, `Vec`, `String`, on the Kernel heap, ADR 0012), both built with the Kernel; it has no external crate.

## Commands

| Command      | What it does                                                        |
| ------------ | ------------------------------------------------------------------- |
| `make`       | Builds the Kernel and the bootable `kfs.iso`                        |
| `make run`   | Boots `kfs.iso` in QEMU                                             |
| `make debug` | Boots halted with a gdb stub; `gdb -ex 'target remote :1234' build/cargo/i686-kfs/<profile>/kernel` (`debug` or `release`, matching the build) |
| `make test`  | Boots a test build in QEMU; each `#[test_case]` reports over serial, and the command fails if any test does |
| `make lint`  | Runs `cargo fmt --check`, `cargo clippy` (normal and test builds) and `cargo doc` with warnings as errors |
| `make checklist` | Types the manual-test steps into QEMU and saves a screenshot per step in `build/checklist/`, each with what it must show (`tools/checklist.py`) |
| `make re`    | Rebuilds from scratch                                               |

`PROFILE=release make` builds an optimised Kernel. On distros with `grub2-*` tools, override `GRUB_MKRESCUE` and `GRUB_DIR` (e.g. `GRUB_MKRESCUE=grub2-mkrescue GRUB_DIR=/usr/lib/grub/i386-pc make`).

Cargo's future-incompatibility report is turned off in `.cargo/config.toml`: it only flagged SIMD intrinsics in `core` requesting `sse` on our soft-float target, which the Kernel never uses. Re-enable it there when bumping the nightly.

## Keys

| Key         | What it does                                                       |
| ----------- | ------------------------------------------------------------------ |
| F1-F4       | Makes that Terminal the Active Terminal                            |
| PgUp / PgDn | Scrolls the Active Terminal through its Scrollback                 |
| F12         | Prints a hex dump of the Kernel stack, then its frames (EBP chain), each with the function it returns into |
| Left / Right, Home / End | Moves the cursor in the Shell line                    |
| Backspace / Delete | Erases the character before / under the cursor              |
| Up / Down   | Recalls the previous / next line of the Terminal's Command history |
| Tab         | Completes the command name before the cursor, or lists the candidates |

### Keyboard layouts

The keyboard types through US QWERTY at boot. `layout fr` (Shell) switches to the French AZERTY layout, `layout us` back, and `layout` alone prints the active one; the change applies from the next key. Under AZERTY the digit row needs Shift for digits, the 102nd key (between Left Shift and `W`, scancode 0x56) gives `<` and `>`, and AltGr (right Alt) gives `~ # { [ | \` \\ ^ @ ] }` on the keys of the digit row (from `2` to `=`), plus `€` on `E` and `¤` on `$`. The dead keys `^` and `¨` are not dead: they type the plain character. Left Alt is not AltGr, and AltGr with a key that has no AltGr character types nothing. Characters outside printable ASCII (`é`, `è`, `à`, `ç`, `ù`, `²`, `µ`, `§`, `°`, `£`, `¨`, `€`, `¤`) reach the Terminal as keys but it has no CP437 table yet, so it shows its placeholder for them, and the Shell's line editor, which only takes printable ASCII, ignores them: they never enter a command line. Typing `layout us` in AZERTY needs the key under QWERTY's `Q` for the `a`.

## Shell

Each Terminal runs a small debug Shell: type a command and its arguments, separated by spaces, after the `kfs> ` prompt and press Enter. `help` lists the commands and `help <command>` shows one's usage: `help [command]`, `clear` (clears the Terminal), `echo [text...]` (prints the text), `color <fg> [bg]` (colours of what follows, 0-15 or a name such as `light-grey`; black background if omitted), `layout [us|fr]` (the keyboard layout in use, or switch to US QWERTY or French AZERTY), `read` (reads a line with `get_line`, prompt `read> `, and prints it back), `reboot`, `halt` (stops the CPU, its general registers zeroed), `stack` (the same dump and trace as F12), `gdt [index]` (the GDTR and each GDT descriptor, decoded, or only the one at `index`), `idt [vector]` (the IDTR and each present IDT gate decoded: vector, Exception or IRQ, handler and symbol, selector, type, DPL; or only one gate), `irq` (each IRQ: masked or not, callback or not, interrupts received), `int <0|3|4|6|13>` (raises that Exception by software: a Kernel panic, or for 3 a Kernel error), `signal list | raise <n> | in <ticks> <n>` (the Signals demo: `list` shows the scheduled Signals, `raise` delivers `User(n)`, `n` from 0 to 29, from the `kmain` loop to a callback that prints `signal received: User(n)`, and `in` does so after `ticks` Ticks, 100 a second), `mem` (the Memory map and the Frame counts), `page <addr>` (physical address, flags and space of a virtual address, or `not mapped`), `heap [k|v]` (the blocks of the Kernel heap or the virtual heap, and its end), `dump <addr> [len]` (a hex and ASCII dump of up to 256 mapped bytes, 128 by default; refuses unmapped memory) and `panic [warn]` (a Kernel panic: message, registers, stack trace and a short stack dump, then the CPU halts with its registers zeroed; with `warn`, a Kernel error that is only reported). Numbers are decimal or `0x` hexadecimal. A command given wrong arguments prints its usage, e.g. `usage: gdt [index]`.

A CPU exception, such as a page fault, shows the same Kernel panic screen with its name (for a page fault, the address and why it faulted); `int3` is only reported as a Kernel error. The two 8259 PICs are remapped at boot (IRQs on vectors 32-47, all masked but the cascade); the IDT has a gate for each of the 16 IRQs and `kmain` turns interrupts on before the Shell loop, and two drivers register a callback: the PIT (IRQ0) counts Ticks, 100 a second (`pit::ticks()`), and the keyboard (IRQ1) queues keys; every other IRQ but the cascade stays masked; the `kmain` loop only drains the key queue, delivers the Signals, prints what Syscalls wrote and waits with `hlt`, it no longer polls. Kernel code registers a callback with `interrupts::register(irq, handler)`; it runs without a lock and prints nothing. For work that may lock or print, a callback calls `signal::raise(sig)` (a lock-free bit in a pending mask) and the `kmain` loop runs the callbacks registered with `signal::register` through `signal::deliver()`; two raises before a delivery give one call. `int 0x80` is the base of the Syscalls (ADR 0015): number in EAX, arguments in EBX, ECX, EDX, ESI, EDI, result in EAX; `write` (fd 1 and 2) queues its bytes for the `kmain` loop to print on the Active Terminal, `getpid` returns 1 and anything else `-ENOSYS`. Before showing anything a panic copies the Kernel stack (4 KiB at most) to `SAVED_STACK`, which stays in memory for a debugger.

## Download the ISO

CI (`.github/workflows/ci.yml`) runs `make lint` once, and `make test` and `make` in both profiles (`debug` and `release`), on every push and pull request. Each finished Milestone is tagged (`kfs-1`, `kfs-2`...) and gets a release-profile `kfs.iso` on the [Releases](../../releases) page, with `kfs.iso.sha256` next to it.

Boot it with `qemu-system-i386 -cdrom kfs.iso`.

To release a Milestone: `git tag kfs-1 && git push origin kfs-1`. The workflow builds the ISO and publishes the release.
