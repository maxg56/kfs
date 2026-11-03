/// Splits `line` into the command name and its arguments, with the spaces around both trimmed; `None` if `line` is blank.
///
/// # Examples
///
/// ```ignore
/// assert_eq!(parse("  gdt   4  2 "), Some(("gdt", "4  2")));
/// assert_eq!(parse("   "), None);
/// ```
pub fn parse(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let (name, args) = line.split_once(' ').unwrap_or((line, ""));
    Some((name, args.trim_start()))
}

/// A decimal (`31`) or hexadecimal (`0x1f`, `0X1F`) number; `None` if empty, signed,
/// not a number or too large for a `u32`.
pub fn parse_number(word: &str) -> Option<u32> {
    let (digits, radix) = match word.strip_prefix("0x").or_else(|| word.strip_prefix("0X")) {
        Some(hex) => (hex, 16),
        None => (word, 10),
    };
    if digits.starts_with('+') {
        return None; // `from_str_radix` would take it
    }
    u32::from_str_radix(digits, radix).ok()
}

#[cfg(test)]
mod tests;
