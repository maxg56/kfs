# `SpinLock` turns interrupts off while it is held

A spinlock does not usually touch EFLAGS.IF. Ours does: `lock` saves IF, runs `cli` and takes the lock, and dropping the guard puts IF back as it was (a `sti` only if it was set). `without_interrupts` in `arch::x86` does the same for a closure. Saving instead of running `sti` blindly makes the calls nest: with two guards held, only the outermost drop turns interrupts back on, and code that already ran with interrupts off keeps them off. `force_unlock` leaves IF alone: it serves the Kernel panic, which has already run `cli`, and the lost guard's saved IF must not turn interrupts back on.

Why: KFS-4 adds IRQ handlers. State shared with a handler (callbacks, the signal mask, tick counters) must not be interrupted halfway by it, and normal code that holds a lock must not be interrupted at all, or the interrupted section and the handler's work interleave. Turning interrupts off for the length of the critical section is the cheapest way to get that on one CPU.

This does not lift the lock rule. A handler still takes no lock and prints nothing: `cli` protects normal code from being interrupted inside a section, it doesn't make a lock safe to take from a handler (a lock held through `force_unlock`'s caller, or by code that ran before a guard's `cli`, would still leave the handler spinning). Handlers hand work over through lock-free structures such as `KeyQueue`.

The cost is IRQ latency: an interrupt that arrives while a lock is held waits until the guard drops. Critical sections here are short (a Terminal write, a heap block walk), and the keyboard and PIT tolerate it; a long section under a lock now delays the Tick too. Guards must drop in reverse order of locking, which scoped guards do; dropping an outer guard first would turn interrupts on while the inner one is still held.

Tests that set IF run with every IRQ masked at the PICs (`with_irqs_masked`): a test that sets IF would otherwise let a real IRQ (the PIT's IRQ0, say) reach a callback or an unexpected stub in the middle of it.
