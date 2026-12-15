// Test-only until Kernel code also reports over serial.
pub mod keyboard;
pub mod pit;
#[cfg(test)]
pub mod serial;
pub mod vga;
