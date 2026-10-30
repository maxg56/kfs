//! The only module allowed to contain inline assembly, and the Kernel stack's raw accessors.

mod cpu;
pub mod gdt;
mod image;
pub mod port;
mod reset;
mod stack;

#[cfg_attr(test, allow(unused_imports))]
pub use cpu::disable_interrupts;
pub use cpu::halt_forever;
#[cfg(test)]
pub use cpu::{CR0_PG, CR0_WP, cr0, cr3};
pub use image::kernel_image;
pub use reset::reboot;
pub use stack::{copy_stack, ebp, esp, stack_bounds, stack_word};
