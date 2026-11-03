//! The only module allowed to contain inline assembly, and the Kernel stack's raw accessors.

mod cpu;
pub mod gdt;
mod image;
pub mod paging;
pub mod port;
mod reset;
mod stack;

#[cfg(test)]
pub use cpu::{CR0_PG, CR0_WP};
pub use cpu::{Registers, cr0, cr2, cr3, disable_interrupts, eflags, halt_forever, registers};
#[cfg(test)]
pub use image::CONVENTIONAL_END;
pub use image::{kernel_image, symbol_table, with_identity};
pub use reset::reboot;
pub use stack::{copy_stack, ebp, esp, stack_bounds, stack_word};
