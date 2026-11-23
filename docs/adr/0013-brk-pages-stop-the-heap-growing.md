# Pages taken with `kbrk` stop `kmalloc` from growing

`kbrk` and `vbrk` hand their caller the Pages between the old and the new end, like `sbrk`. The block allocator over the same heap needs its region contiguous from the heap's start, so it can only grow at the heap's end. While a caller holds Pages past the blocks, that end is the caller's: growing there used to absorb the caller's Pages into a free block (handed out again by the next `kmalloc`, with a header written over them), a failed grow left those Pages in the region with no header (a Kernel panic at the next walk), and `vfree`'s trim unmapped the caller's Pages instead of the heap's.

So the `Region` a `Heap` sits on (`memory/heap/pages.rs`) now refuses to move the end unless it covers exactly the blocks: with Pages held through `kbrk`, `kmalloc` gives `None` once no free block fits, and `kfree`/`vfree` give nothing back; both work again once the caller shrinks the end back to the blocks. Since `Box`, `Vec` and `String` run on `kmalloc` (ADR 0012), a held `kbrk` Page can turn into an allocation-error Kernel panic: kernel code should use `kmalloc` or `vmalloc`, and keep `kbrk`/`vbrk` for the Shell and the tests.

We chose this over keeping the heap in several runs of blocks (one per stretch between `brk` callers), which the block core, a single contiguous list, can't express without a larger rewrite.
