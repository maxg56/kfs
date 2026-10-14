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
| `make test`  | Boots a test build in QEMU; each `#[test_case]` reports over serial, and the command fails if any test does |
| `make checklist` | Types the manual-test steps into QEMU and saves a screenshot per step in `build/checklist/`, each with what it must show (`tools/checklist.py`) |
| `make re`    | Rebuilds from scratch                                               |

`PROFILE=release make` builds an optimised Kernel. On distros with `grub2-*` tools, override `GRUB_MKRESCUE` and `GRUB_DIR` (e.g. `GRUB_MKRESCUE=grub2-mkrescue GRUB_DIR=/usr/lib/grub/i386-pc make`).

Cargo's future-incompatibility report is turned off in `.cargo/config.toml`: it only flagged SIMD intrinsics in `core` requesting `sse` on our soft-float target, which the Kernel never uses. Re-enable it there when bumping the nightly.

## Download the ISO

CI (`.github/workflows/ci.yml`) runs `make test` and `make` on every push and pull request. Pushes to `main` and version tags also build a release-profile `kfs.iso`:

- Stable builds: the [Releases](../../releases) page, one release per `v*` tag.
- Latest `main`: the rolling `latest` pre-release on the same page.

Boot it with `qemu-system-i386 -cdrom kfs.iso`; `kfs.iso.sha256` is next to it.

To cut a release: `git tag v1.0 && git push origin v1.0`. The workflow builds the ISO and publishes the release.
