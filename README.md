# kfs

An i386 Kernel written from scratch in Rust, with no external crates. GRUB boots it in QEMU into four Terminals, each with a small debug Shell. It is my work on the 42 school series "Kernel From Scratch", milestones 1 to 4.

![The Kernel in QEMU: the boot banner, then the mem and page commands](docs/images/shell.png)

- **Memory**: paging with the Kernel in the higher half, a bitmap allocator for physical memory, and `kmalloc` and `vmalloc` heaps.
- **Interrupts**: exceptions, timer, keyboard, Signals, and a first `int 0x80` Syscall interface.
- **Debugging**: stack traces with function names, register dumps on a panic, and Shell commands to inspect memory, the GDT and the IDT.
- **Tests**: more than 370, run inside the Kernel under QEMU, in debug and release builds.

There are no processes and no user mode yet: that is the next milestone.

| Milestone | What it added |
| --------- | ------------- |
| KFS-1 | Boot, VGA text, keyboard, Scrollback, four Terminals |
| KFS-2 | GDT, Kernel stack dump, debug Shell |
| KFS-3 | Paging, Physical memory manager, Kernel heap and Virtual heap, CPU Exceptions, Kernel panics |
| KFS-4 | Interrupts (PIC, timer, keyboard), Signals, Syscalls, keyboard layouts |

- [Quick start](#quick-start)
- [Make targets](#make-targets)
- [Using the Kernel](#using-the-kernel): [keys](#keys), [Shell commands](#shell-commands), [keyboard layouts](#keyboard-layouts)
- [CI and releases](#ci-and-releases)
- [Documentation](#documentation)

## Quick start

### Boot a released ISO

Download `kfs.iso` from the [Releases](../../releases) page, then:

```sh
qemu-system-i386 -cdrom kfs.iso
```

### Build from source

On Arch:

```sh
sudo pacman -S --needed python rustup nasm grub xorriso mtools qemu-system-x86 gdb
make run
```

rustup installs the nightly pinned in `rust-toolchain.toml` on the first build. The Kernel uses only `core` and `alloc`, built along with it: there is no external crate to fetch.

On distros that ship `grub2-*` tools, override the GRUB paths:

```sh
GRUB_MKRESCUE=grub2-mkrescue GRUB_DIR=/usr/lib/grub/i386-pc make
```

## Make targets

| Command | What it does |
| ------- | ------------ |
| `make` | Builds the Kernel and the bootable `kfs.iso` |
| `make run` | Boots `kfs.iso` in QEMU |
| `make debug` | Boots halted, with a gdb stub on port 1234 |
| `make test` | Runs every `#[test_case]` in QEMU; fails if one does |
| `make lint` | Checks formatting, clippy and `cargo doc`, warnings as errors |
| `make checklist` | Types the manual-test steps into QEMU and saves a screenshot of each in `build/checklist/`, with what it must show |
| `make clean` | Removes `build/` |
| `make fclean` | Removes `build/` and `kfs.iso` |
| `make re` | Rebuilds from scratch |

Builds use the `debug` profile; `PROFILE=release make` builds an optimised Kernel.

To attach gdb after `make debug` (replace `debug` with `release` for a release build):

```sh
gdb -ex 'target remote :1234' build/cargo/i686-kfs/debug/kernel
```

## Using the Kernel

### Keys

| Key | What it does |
| --- | ------------ |
| F1-F4 | Makes that Terminal the Active Terminal |
| PgUp / PgDn | Scrolls the Active Terminal through its Scrollback |
| F12 | Dumps the Kernel stack, then traces its frames |
| Left / Right, Home / End | Moves the cursor in the Shell line |
| Backspace / Delete | Erases the character before / under the cursor |
| Up / Down | Recalls the previous / next line of the Terminal's Command history |
| Tab | Completes the command name, or lists the candidates |

### Shell commands

Type a command after the `kfs> ` prompt. `help` lists the commands and `help <command>` shows how to use one. Numbers are decimal or `0x` hexadecimal.

**General**

| Command | What it does |
| ------- | ------------ |
| `help [command]` | Lists the commands, or shows how to use one |
| `clear` | Clears the Terminal |
| `echo [text...]` | Prints the text |
| `color <fg> [bg]` | Sets the colours of what follows: 0-15 or a name such as `light-grey`; the background is black if omitted |
| `layout [us\|fr]` | Shows the keyboard layout, or switches it |
| `read` | Reads a line, then prints it back |
| `reboot` | Restarts the machine |
| `halt` | Stops the CPU, its general registers zeroed |

**CPU and interrupts**

| Command | What it does |
| ------- | ------------ |
| `stack` | Same as F12 |
| `gdt [index]` | Shows the GDTR and each GDT descriptor decoded, or only one |
| `idt [vector]` | Shows the IDTR and each present IDT gate decoded, or only one |
| `irq` | Shows each IRQ: masked or not, callback or not, interrupts received |
| `int <0\|3\|4\|6\|13>` | Raises that Exception: a Kernel panic, or for 3 a Kernel error |
| `signal list` | Lists the scheduled Signals |
| `signal raise <n>` | Raises the Signal `User(n)`, `n` from 0 to 29 |
| `signal in <ticks> <n>` | Raises it after that many Ticks (100 a second) |
| `panic [warn]` | Raises a Kernel panic, or with `warn` a Kernel error, which is only reported |

**Memory**

| Command | What it does |
| ------- | ------------ |
| `mem` | Shows the Memory map and the Frame counts |
| `page <addr>` | Shows what a virtual address maps to: physical address, flags and space |
| `heap [k\|v]` | Lists the blocks of the Kernel heap (`k`) or the Virtual heap (`v`), and its end |
| `dump <addr> [len]` | Dumps mapped memory in hex and ASCII: 128 bytes by default, 256 at most |

### Keyboard layouts

The keyboard starts in US QWERTY. `layout fr` switches to French AZERTY from the next key, and `layout us` switches back (in AZERTY, the `a` is on QWERTY's `Q` key).

In AZERTY:

- Digits need Shift.
- AltGr (right Alt) with the digit row, from `2` to `=`, gives ``~ # { [ | ` \ ^ @ ] }``. It also gives `€` on `E` and `¤` on `$`.
- The key between Left Shift and `W` gives `<` and `>`.
- `^` and `¨` are not dead keys: they type the plain character.
- Characters outside ASCII, such as `é` or `€`, are decoded, but the Shell line ignores them and the Terminal can only show a placeholder.

## CI and releases

[CI](.github/workflows/ci.yml) runs on every pull request and every push to `main`: `make lint` once, then `make test` and `make` in both profiles.

Pushing a Milestone tag also builds a release-profile `kfs.iso` and publishes it, with its `kfs.iso.sha256`, on the [Releases](../../releases) page:

```sh
git tag kfs-N && git push origin kfs-N
```

## Documentation

- [`docs/overview.md`](docs/overview.md): repository layout, and how each part of the Kernel works
- [`docs/adr/`](docs/adr/): the decisions and their reasons
- [`CONTEXT.md`](CONTEXT.md): the vocabulary used in the code and the docs

## License

The code is under the [MIT License](LICENSE). The ISO also contains GRUB, which has its own license, the GPLv3 or later.
