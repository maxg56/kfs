use core::arch::asm;

/// CR0's Write Protect bit: ring 0 honours read-only pages too.
#[cfg_attr(not(test), allow(dead_code))]
pub const CR0_WP: u32 = 1 << 16;
/// CR0's Paging bit: virtual addresses go through the Page Directory in CR3.
#[cfg_attr(not(test), allow(dead_code))]
pub const CR0_PG: u32 = 1 << 31;

/// EFLAGS' Interrupt Flag: set, the CPU takes maskable interrupts.
const EFLAGS_IF: u32 = 1 << 9;

/// Stops this CPU from taking maskable interrupts (`cli`) until something runs `sti`.
pub fn disable_interrupts() {
    // SAFETY: `cli` only stops this CPU from taking maskable interrupts.
    unsafe { asm!("cli", options(nomem, nostack)) };
}

/// Lets this CPU take maskable interrupts (`sti`).
///
/// The caller must have a handler behind every vector that can fire; the interrupt
/// window opens after the next instruction.
pub fn enable_interrupts() {
    // SAFETY: `sti` itself only changes EFLAGS.IF; what an interrupt then runs is the IDT's
    // business, and the Kernel enables them only once its IRQ gates are installed.
    unsafe { asm!("sti", options(nomem, nostack)) };
}

/// Whether this CPU takes maskable interrupts now (EFLAGS.IF).
pub fn interrupts_enabled() -> bool {
    eflags() & EFLAGS_IF != 0
}

/// Runs `f` with interrupts off, then puts EFLAGS.IF back as it was: calls nest, and
/// `f` finding interrupts already off leaves them off.
pub fn without_interrupts<R>(f: impl FnOnce() -> R) -> R {
    let were_enabled = interrupts_enabled();
    disable_interrupts();
    let result = f();
    if were_enabled {
        enable_interrupts();
    }
    result
}

/// Waits for the next interrupt unless `work_pending` says there is already something to
/// do, without losing a wakeup: it runs `work_pending` with interrupts off, then either
/// `sti; hlt` (the CPU takes no interrupt between the two, so one that arrived since the
/// check wakes the `hlt` at once) or just `sti`. Returns with interrupts on.
pub fn wait_for_interrupt_unless(work_pending: impl FnOnce() -> bool) {
    disable_interrupts();
    if work_pending() {
        enable_interrupts();
        return;
    }
    // SAFETY: `sti; hlt` only enables interrupts and stops this CPU until one arrives; the
    // IDT's gates run what it raises, as for `enable_interrupts`. Kmain calls this after
    // the IRQ gates are installed.
    unsafe { asm!("sti", "hlt", options(nomem, nostack)) };
}

/// Stops this CPU for good: interrupts off, then `hlt` in a loop; never returns.
pub fn halt_forever() -> ! {
    loop {
        // SAFETY: `cli; hlt` only stops this CPU; nothing is left to run.
        unsafe { asm!("cli", "hlt", options(nomem, nostack)) };
    }
}

/// The general registers, in the order `pushad` leaves them on the stack (lowest address
/// first), so a copy of what an exception stub pushed has the same layout.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Registers {
    /// EDI as it was when `pushad` ran.
    pub edi: u32,
    /// ESI as it was when `pushad` ran.
    pub esi: u32,
    /// EBP as it was when `pushad` ran.
    pub ebp: u32,
    /// ESP before the `pushad`.
    pub esp: u32,
    /// EBX as it was when `pushad` ran.
    pub ebx: u32,
    /// EDX as it was when `pushad` ran.
    pub edx: u32,
    /// ECX as it was when `pushad` ran.
    pub ecx: u32,
    /// EAX as it was when `pushad` ran.
    pub eax: u32,
}

/// The general registers as the caller has them; ESP and EBP are its own, as it is inlined,
/// and the register the compiler picks to hold the result's address reads as that address.
#[inline(always)]
pub fn registers() -> Registers {
    let mut regs = Registers::default();
    // SAFETY: `pushad` then eight `pop`s leave the stack and every register as they were,
    // and the pops write only `regs`, in `pushad`'s order (`pop` keeps the flags).
    unsafe {
        asm!(
            "pushad",
            "pop dword ptr [{0}]",
            "pop dword ptr [{0} + 4]",
            "pop dword ptr [{0} + 8]",
            "pop dword ptr [{0} + 12]",
            "pop dword ptr [{0} + 16]",
            "pop dword ptr [{0} + 20]",
            "pop dword ptr [{0} + 24]",
            "pop dword ptr [{0} + 28]",
            in(reg) &raw mut regs,
            options(preserves_flags),
        )
    };
    regs
}

/// EFLAGS as the caller has it, read with `pushfd`.
#[inline(always)]
pub fn eflags() -> u32 {
    let eflags;
    // SAFETY: `pushfd; pop` only copies EFLAGS into a register and leaves the stack as it was.
    unsafe { asm!("pushfd", "pop {}", out(reg) eflags, options(nomem, preserves_flags)) };
    eflags
}

/// CR0: protected mode (bit 0), paging (bit 31) and the other control flags.
pub fn cr0() -> u32 {
    let cr0;
    // SAFETY: reading a control register in ring 0 has no side effect.
    unsafe { asm!("mov {}, cr0", out(reg) cr0, options(nomem, nostack, preserves_flags)) };
    cr0
}

/// CR2: the linear address the last page fault was raised for.
pub fn cr2() -> u32 {
    let cr2;
    // SAFETY: reading a control register in ring 0 has no side effect.
    unsafe { asm!("mov {}, cr2", out(reg) cr2, options(nomem, nostack, preserves_flags)) };
    cr2
}

/// CR3: the physical address of the Page Directory in use, and its cache flags.
pub fn cr3() -> u32 {
    let cr3;
    // SAFETY: reading a control register in ring 0 has no side effect.
    unsafe { asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack, preserves_flags)) };
    cr3
}

/// Switches to the Page Directory at the physical address `directory`, flushing the TLB.
///
/// # Safety
///
/// `directory` holds a valid Page Directory that maps everything the Kernel uses from
/// now on: its code, stack and statics where they run, and whatever it reaches next.
pub unsafe fn load_cr3(directory: u32) {
    // SAFETY: forwarded from the caller.
    unsafe { asm!("mov cr3, {}", in(reg) directory, options(nostack, preserves_flags)) };
}

#[cfg(test)]
pub mod tests;
