use super::port;
use core::arch::asm;

const PS2_COMMAND: u16 = 0x64;
/// Status bit: the controller's input buffer is full, so it isn't ready for a command.
const PS2_INPUT_FULL: u8 = 1 << 1;
/// 8042 command that pulses the CPU reset line.
const PS2_RESET: u8 = 0xFE;
/// Status reads before sending the reset anyway, so a missing controller can't hang us.
const PS2_RETRIES: usize = 100_000;

/// Restarts the machine through the 8042 reset line, or by a triple fault if that does nothing.
pub fn reboot() -> ! {
    // The keyboard's IRQ1 callback reads this controller's ports; keep it from running
    // between our status read and our command. Nothing turns them back on: we reset.
    super::disable_interrupts();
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
