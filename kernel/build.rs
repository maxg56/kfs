//! Assembles the Boot stub and the Symbol table with NASM and links them into the Kernel
//! using our linker script.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let linker_script = root.join("linker.ld");
    let boot_obj = out_dir.join("boot.o");
    let symbols_obj = out_dir.join("symbols.o");

    // The Symbol table the Makefile built from the first link (ADR 0008). Without it
    // (cargo test, rust-analyzer) an empty file stands in: no names.
    let symbols = env::var_os("KFS_SYMBOLS")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let empty = out_dir.join("no-symbols.bin");
            fs::write(&empty, []).unwrap();
            empty
        });

    assemble(&root.join("boot/boot.asm"), &boot_obj, &[]);
    let define = format!("-dSYMBOLS=\"{}\"", symbols.display());
    assemble(&root.join("boot/symbols.asm"), &symbols_obj, &[&define]);

    println!("cargo:rustc-link-arg={}", boot_obj.display());
    println!("cargo:rustc-link-arg={}", symbols_obj.display());
    println!("cargo:rustc-link-arg=-T{}", linker_script.display());
    // The whole directory, so files boot.asm `%include`s are tracked too.
    println!("cargo:rerun-if-changed={}", root.join("boot").display());
    println!("cargo:rerun-if-changed={}", linker_script.display());
    println!("cargo:rerun-if-env-changed=KFS_SYMBOLS");
    println!("cargo:rerun-if-changed={}", symbols.display());
}

fn assemble(src: &Path, obj: &Path, defines: &[&str]) {
    let status = Command::new("nasm")
        .args(["-f", "elf32", "-o"])
        .arg(obj)
        .args(defines)
        .arg(src)
        .status()
        .expect("failed to run nasm: is it installed?");
    assert!(status.success(), "nasm failed on {}", src.display());
}
