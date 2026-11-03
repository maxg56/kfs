//! Tab completion of the command name being typed.

use core::fmt::Write as _;

use super::commands;
use crate::terminal::Writer;

/// What Tab adds at the cursor: the rest of the longest prefix shared by the `names`
/// that start with the word before it, and whether only one name does. `None` if no
/// name does, or if the cursor isn't at the end of the line's first word.
pub fn complete<'n>(
    line: &str,
    cursor: usize,
    names: impl Iterator<Item = &'n str>,
) -> Option<(&'n str, bool)> {
    let (word, after) = line.split_at(cursor);
    if word.contains(' ') || after.starts_with(|c| c != ' ') {
        return None;
    }
    let mut matches = names.filter(|name| name.starts_with(word));
    let mut common = &matches.next()?[word.len()..];
    let mut unique = true;
    for name in matches {
        unique = false;
        let shared = common
            .bytes()
            .zip(name[word.len()..].bytes())
            .take_while(|(a, b)| a == b)
            .count();
        common = &common[..shared];
    }
    Some((common, unique))
}

/// Prints, on a line of its own, the command names that start with `word`.
pub fn list(word: &str) {
    let mut out = Writer;
    let _ = out.write_char('\n');
    for name in commands::names().filter(|name| name.starts_with(word)) {
        let _ = write!(out, "{name}  ");
    }
    let _ = out.write_char('\n');
}

#[cfg(test)]
mod tests;
