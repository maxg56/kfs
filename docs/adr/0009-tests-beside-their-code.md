# Tests beside their code

A module with tests is a folder: `x/mod.rs` holds the code and `x/tests.rs` its tests, declared by `#[cfg(test)] mod tests;` at the bottom of `mod.rs`. A module without tests stays a single `x.rs`. This goes against the Rust 2018 default, where `x.rs` sits next to an `x/` folder holding its submodules; with that layout the tested file and its tests land in different directories.

Three reasons. The tests are found next to the code they check, in the same folder listing, instead of one level apart. A folder is one unit: it is moved, renamed or deleted as a whole, and its size is read at a glance. A review of a change to `x` shows `x/mod.rs` and `x/tests.rs` together, in the same place of the diff.

The cost is many files named `mod.rs`, which editors show by tab title only. The path (`x/mod.rs`) tells them apart, and `file!()` in a panic message now ends in `x/mod.rs`. Modules that are already folders (`gdt/`, `shell/`) are unchanged. A module that gains its first test is turned into a folder in the same commit (`git mv x.rs x/mod.rs`); `mod` declarations and `use` paths don't change.
