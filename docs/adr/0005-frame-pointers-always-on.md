# Frame pointers always on

The target spec (`i686-kfs.json`) sets `"frame-pointer": "always"`, so every function, `core` included (built with `build-std`), keeps EBP as its frame pointer: its prologue pushes the caller's EBP and points EBP at it. Release builds would otherwise drop frame pointers to free a register, and the stack trace (`stack::trace`, F12, later the Shell's `stack` command and the panic screen) could not walk the chain of saved EBPs there. JSON has no comments, so this ADR is that value's explanation.

The Boot stub zeroes EBP before calling `kmain`, so the frame `kmain` pushes ends the chain with a 0 the walk stops on, instead of whatever GRUB left in EBP. Hand-written assembly entry points must likewise push a frame or pass the saved EBP to `stack::trace_from`, or the chain breaks there: the Exception stubs (ADR 0008) push one whose return address is the faulting EIP, and KFS-4 interrupt stubs must do the same.

The cost is one register fewer for the optimiser and three instructions per function (`push ebp`, `mov ebp, esp`, then `pop ebp` or `leave`); nothing measured needs them. Dropping the flag means replacing the walk with DWARF unwinding, which the stripped Kernel image doesn't carry.
