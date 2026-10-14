//! Assembles the Boot stub with NASM and links it into the Kernel using our linker script.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    let boot_src = root.join("boot/boot.asm");
    let linker_script = root.join("linker.ld");
    let boot_obj = PathBuf::from(env::var("OUT_DIR").unwrap()).join("boot.o");

    let status = Command::new("nasm")
        .args(["-f", "elf32", "-o"])
        .arg(&boot_obj)
        .arg(&boot_src)
        .status()
        .expect("failed to run nasm: is it installed?");
    assert!(status.success(), "nasm failed on {}", boot_src.display());

    println!("cargo:rustc-link-arg={}", boot_obj.display());
    println!("cargo:rustc-link-arg=-T{}", linker_script.display());
    // The whole directory, so files boot.asm `%include`s are tracked too.
    println!("cargo:rerun-if-changed={}", root.join("boot").display());
    println!("cargo:rerun-if-changed={}", linker_script.display());
}
