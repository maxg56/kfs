# Subject limits

The 42 subject sets hard limits an evaluator can check: the ISO stays under 10 MB, the Kernel targets 32-bit x86 (i386), and it links no host libc or std, only what we write plus `core`. The Makefile keeps the mandatory rules (`all`, `clean`, `fclean`, `re`) and produces `kfs.iso`.

`make` fails if `kfs.iso` is over 10 000 000 bytes (the strict reading of 10 MB). The other limits are held by the target spec (`i686-kfs`), `#![no_std]` and ADR 0002. Don't drop any of them to make something easier.
