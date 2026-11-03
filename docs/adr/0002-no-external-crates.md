# No external crates

The Kernel depends on `core` and `alloc` only (plus `compiler_builtins`, all built by `build-std`; ADR 0012); spinlocks, port I/O, bitflags and Multiboot parsing are hand-written. 42 subjects forbid external libraries, and an evaluator may treat crates like `spin`, `x86` or `multiboot` as such — so don't "fix" this by adding them.
