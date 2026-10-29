//! The only module allowed to contain inline assembly, and the Kernel stack's raw accessors.

pub mod gdt;
pub mod port;

use core::arch::asm;

/// Masks maskable interrupts on this CPU.
#[cfg_attr(test, allow(dead_code))]
pub fn disable_interrupts() {
    // SAFETY: `cli` only stops this CPU from taking maskable interrupts.
    unsafe { asm!("cli", options(nomem, nostack)) };
}

/// Disables interrupts and halts the CPU for good.
pub fn halt_forever() -> ! {
    loop {
        // SAFETY: `cli; hlt` only stops this CPU; nothing is left to run.
        unsafe { asm!("cli", "hlt", options(nomem, nostack)) };
    }
}

/// 8042 keyboard controller command and status port.
const PS2_COMMAND: u16 = 0x64;
/// Status bit: the controller's input buffer is full, so it isn't ready for a command.
const PS2_INPUT_FULL: u8 = 1 << 1;
/// 8042 command that pulses the CPU reset line.
const PS2_RESET: u8 = 0xFE;
/// Status reads before sending the reset anyway, so a missing controller can't hang us.
const PS2_RETRIES: usize = 100_000;

/// Restarts the machine through the 8042 reset line, or by a triple fault if that does nothing.
pub fn reboot() -> ! {
    for _ in 0..PS2_RETRIES {
        // SAFETY: reading the 8042 status has no side effect.
        if unsafe { port::inb(PS2_COMMAND) } & PS2_INPUT_FULL == 0 {
            break;
        }
        core::hint::spin_loop();
    }
    // SAFETY: the machine is meant to reset; nothing after this needs to survive.
    unsafe { port::outb(PS2_COMMAND, PS2_RESET) };
    // An empty IDT (limit 0, base 0) makes `int3` fault with no handler: double, then
    // triple fault, which resets the CPU.
    let empty_idt = [0u16; 3];
    // SAFETY: as above; this never returns.
    unsafe { asm!("lidt [{}]", "int3", in(reg) &empty_idt, options(noreturn)) }
}

unsafe extern "C" {
    // The Boot stub's stack (boot/boot.asm); only their addresses mean anything.
    static stack_bottom: u8;
    static stack_top: u8;
}

/// The Kernel stack's bounds `(bottom, top)`, both 16-byte aligned; it grows down from `top`.
pub fn stack_bounds() -> (usize, usize) {
    (
        &raw const stack_bottom as usize,
        &raw const stack_top as usize,
    )
}

/// The caller's stack pointer.
#[inline(always)]
pub fn esp() -> usize {
    let esp;
    // SAFETY: copying ESP into a register has no side effect.
    unsafe { asm!("mov {}, esp", out(reg) esp, options(nomem, nostack, preserves_flags)) };
    esp
}

/// The caller's EBP, its frame pointer: the target spec keeps one in every function.
#[inline(always)]
pub fn ebp() -> usize {
    let ebp;
    // SAFETY: copying EBP into a register has no side effect.
    unsafe { asm!("mov {}, ebp", out(reg) ebp, options(nomem, nostack, preserves_flags)) };
    ebp
}

/// Copies the Kernel stack's words from `addr` up to its top into `buf`, as many as fit,
/// and returns how many it copied; `addr` is first clamped to the stack and rounded down
/// to a word.
pub fn copy_stack(addr: usize, buf: &mut [u32]) -> usize {
    let (bottom, top) = stack_bounds();
    let start = addr.clamp(bottom, top) & !(size_of::<u32>() - 1);
    let count = buf.len().min((top - start) / size_of::<u32>());
    for (i, word) in buf[..count].iter_mut().enumerate() {
        // SAFETY: the address lies in the Boot stub's stack, which the Kernel owns for
        // its whole run; it is word-aligned and initialised (GRUB zeroes .bss), and any
        // bits are a valid u32. Live frames there (`buf` among them) change under us, so
        // each word is read once through a raw pointer, never a reference.
        *word = unsafe { ((start + i * size_of::<u32>()) as *const u32).read_volatile() };
    }
    count
}

/// The Kernel stack's word at `addr`, or `None` if `addr` isn't a word-aligned address in it.
pub fn stack_word(addr: usize) -> Option<u32> {
    let (bottom, top) = stack_bounds();
    if !(bottom..top).contains(&addr) || !addr.is_multiple_of(size_of::<u32>()) {
        return None;
    }
    // SAFETY: as in `copy_stack`: a word-aligned, initialised address in the Kernel's own
    // stack (`top` is word-aligned too, so the whole word is inside), read once through a
    // raw pointer since a live frame may change it.
    Some(unsafe { (addr as *const u32).read_volatile() })
}
