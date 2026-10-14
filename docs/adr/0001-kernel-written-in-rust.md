# Kernel written in Rust

The Kernel is written in Rust (`no_std`, custom i686 target), with assembly limited to the NASM Boot stub and `global_asm!` interrupt stubs — not in C as most 42 KFS projects are. We chose it for memory safety in the memory-management and filesystem Milestones, and as a deliberate personal challenge. Mixed C/Rust was rejected: two ABIs and a moving FFI boundary cost more than they give, and are harder to defend line by line at evaluation.
