//! The text formats of label files. This crate only works on strings; reading
//! the files is up to the caller.

#[cfg(test)]
mod tests;

/// One class per line. Blank lines are skipped.
pub fn parse_class_names(text: &str) -> Vec<String> {
    without_bom(text)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// Whether any class is a single character from 0-9 or a-z, in either case.
pub fn has_single_character_class(names: &[String]) -> bool {
    names
        .iter()
        .any(|name| name.len() == 1 && name.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// `str::trim` keeps a byte order mark, because it is not whitespace.
fn without_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}
