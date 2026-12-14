mod cpu;
pub mod gdt;
pub mod idt;
mod image;
pub mod paging;
pub mod pic;
pub mod port;
mod reset;
mod stack;

#[cfg(not(test))]
pub use cpu::disable_interrupts;
#[cfg(test)]
pub use cpu::{CR0_PG, CR0_WP};
pub use cpu::{Registers, cr0, cr2, cr3, eflags, halt_forever, registers};
#[cfg(test)]
pub use image::CONVENTIONAL_END;
pub use image::{KERNEL_VMA, kernel_image, symbol_table, with_identity};
pub use reset::reboot;
pub use stack::{copy_stack, ebp, esp, stack_bounds, stack_word};
