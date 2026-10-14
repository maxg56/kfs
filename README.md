# kfs

An i386 kernel written from scratch in Rust for the 42 "Kernel From Scratch" series. See `CONTEXT.md` for vocabulary and `docs/adr/` for key decisions.

## Prerequisites (Arch)

```sh
sudo pacman -S --needed rustup nasm grub xorriso mtools qemu-system-x86 gdb
```

`rust-toolchain.toml` pins the nightly; rustup installs it on first build.

## Commands

| Command      | What it does                                                        |
| ------------ | ------------------------------------------------------------------- |
| `make`       | Builds the Kernel and the bootable `kfs.iso`                        |
| `make run`   | Boots `kfs.iso` in QEMU                                             |
| `make debug` | Boots halted with a gdb stub; `gdb -ex 'target remote :1234' build/cargo/i686-kfs/<profile>/kernel` (`debug` or `release`, matching the build) |
| `make re`    | Rebuilds from scratch                                               |

`PROFILE=release make` builds an optimised Kernel. On distros with `grub2-*` tools, override `GRUB_MKRESCUE` and `GRUB_DIR` (e.g. `GRUB_MKRESCUE=grub2-mkrescue GRUB_DIR=/usr/lib/grub/i386-pc make`).

The build prints a future-incompatibility warning for `core` about the `sse` feature: it comes from SIMD intrinsics in `core` on our soft-float target, never used by the Kernel, and is harmless.
