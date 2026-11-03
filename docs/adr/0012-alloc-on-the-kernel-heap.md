# The `alloc` crate runs on the Kernel heap

Now that `kmalloc` exists, `extern crate alloc;` and a `#[global_allocator]` (`memory/allocator`) give the Kernel `Box`, `Vec` and `String`, so later Milestones don't hand-roll fixed-size containers. `.cargo/config.toml` builds `alloc` with `build-std`.

`alloc` is part of the standard library the toolchain builds for our target, like `core`: it is not an external crate, so ADR 0002 still holds, and it adds almost nothing to the ISO (still far under 10 MB).

The allocator calls `kmalloc`, not `vmalloc`: it is the fast path, and Kernel objects have no need of memory that is only virtually contiguous. `vmalloc` stays for big buffers.

Blocks are 16-aligned. For a larger `Layout::align()` it over-allocates, returns the first suitable address a word or more past the block start, and stores the block's address just before it so `dealloc` can give the block back. A failed `kmalloc` returns null; `alloc`'s `handle_alloc_error` then panics, which ends in the Kernel panic of `panic::fatal`.

The one `unsafe` is the `GlobalAlloc` impl, which the trait makes unsafe and which writes through the raw pointers it returns. It sits in `memory/allocator`, outside `arch::x86`, with a SAFETY comment on each use.

What doesn't change: Terminals, the Shell and its history keep their fixed-size arrays, and kernel code still must not allocate in panic, exception or stack-dump paths.
