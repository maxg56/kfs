# The heap reaches its memory through a byte slice

The project keeps `unsafe` in `arch::x86` and the drivers. The block allocator core (`memory/blocks`) must read and write block headers inside the heap, which is raw memory. Rather than give the core raw pointers, it works on a `&mut [u8]` handed out by a `Region`, parses headers with `u32::from_le_bytes` and slice indexing, and turns offsets into pointers with `NonNull::from(&mut bytes[i..]).cast()`. It contains no `unsafe`, and runs unchanged on a plain array in the tests.

The one `unsafe` is `arch::x86::paging::kernel_bytes(start, len)`, an `unsafe fn` in `arch::x86` that builds that slice over Kernel space after checking that every Page of the range is mapped writable and outside the Kernel image. Its `# Safety` section asks the caller to be the range's only owner (no other slice or reference to it while the result lives) and not to unmap it meanwhile. Its caller, the `Region` a `Heap` sits on (`memory/heap/pages.rs`), keeps that: the heap holds a single slice, drops the old one before building the new one over the whole heap, and `brk` refuses a shrink that would cut into the bytes the slice covers.

One thing stays loose: the pointers `kmalloc` returns point into the memory the slice covers. The allocator only touches headers, never the payloads it hands out, but in the language's terms the slice and a caller's pointer alias, which the freestanding target tolerates.

We chose this over an `unsafe` core (more `unsafe` blocks, outside `arch::x86`) and over accessors in `arch::x86` taking raw addresses (they'd be unsound as safe functions). The Kernel heap and the Virtual heap are two instances of that one `Heap`, so both reach their bytes this way.
