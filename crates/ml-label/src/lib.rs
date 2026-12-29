//! The text formats of label files, and the math of their boxes. This crate only
//! works on strings and numbers; reading and writing the files is up to the
//! caller.

mod boxes;
mod choices;
#[cfg(test)]
mod tests;

pub use boxes::{BoxLabels, LabelBox, REDACT};
pub use choices::{Choices, ChoicesError, parse_choices};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plate {
    pub name: String,
    pub multiple: bool,
    pub color: bool,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlateError {
    /// Counts from 1 and includes blank lines.
    pub line: usize,
    /// For developers; not meant to be shown on screen.
    pub reason: String,
}

pub fn parse_class_names(text: &str) -> Vec<String> {
    without_bom(text)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// Labels refer to classes by their position, so the new class goes last and the
/// text before it stays as it is. The caller checks that the name is one trimmed,
/// non-empty line that is not in the list yet.
pub fn append_class_name(text: &str, name: &str) -> String {
    let line_break = if without_bom(text).is_empty() || text.ends_with('\n') {
        ""
    } else if text.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    format!("{text}{line_break}{name}")
}

pub fn has_single_character_class(names: &[String]) -> bool {
    names
        .iter()
        .any(|name| name.len() == 1 && name.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// One plate per line, such as `single text GENDER Male Female`. Names and items
/// become upper case, like in other labeling tools that read the same folder.
pub fn parse_plates(text: &str) -> Result<Vec<Plate>, PlateError> {
    let mut plates = Vec::new();
    for (index, line) in without_bom(text).lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let plate = parse_plate(line).map_err(|reason| PlateError {
            line: index + 1,
            reason,
        })?;
        plates.push(plate);
    }
    if plates.is_empty() {
        return Err(PlateError {
            line: 1,
            reason: "no plate is defined".to_string(),
        });
    }
    Ok(plates)
}

fn parse_plate(line: &str) -> Result<Plate, String> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    let [count, kind, name, items @ ..] = fields.as_slice() else {
        return Err(too_few_fields(fields.len()));
    };
    if items.is_empty() {
        return Err(too_few_fields(fields.len()));
    }
    let multiple = match count.to_lowercase().as_str() {
        "single" => false,
        "multiple" => true,
        _ => return Err(format!("expected `single` or `multiple`, found `{count}`")),
    };
    let color = match kind.to_lowercase().as_str() {
        "text" => false,
        "color" => true,
        _ => return Err(format!("expected `text` or `color`, found `{kind}`")),
    };
    Ok(Plate {
        name: name.to_uppercase(),
        multiple,
        color,
        items: items.iter().map(|item| item.to_uppercase()).collect(),
    })
}

fn too_few_fields(found: usize) -> String {
    format!("expected at least 4 fields, found {found}")
}

/// Whether the first line with text is a YOLO box: a class index, then four
/// numbers from 0 to 1. More columns may follow, because some tools add a
/// timestamp.
pub fn is_yolo(text: &str) -> bool {
    let Some(line) = without_bom(text)
        .lines()
        .find(|line| !line.trim().is_empty())
    else {
        return false;
    };
    let fields: Vec<&str> = line.split_whitespace().collect();
    let [class, x, y, width, height, ..] = fields.as_slice() else {
        return false;
    };
    class.parse::<u64>().is_ok() && [x, y, width, height].into_iter().all(|n| is_ratio(n))
}

fn is_ratio(field: &str) -> bool {
    // "NaN" parses as a number, but no range contains it.
    field
        .parse::<f64>()
        .is_ok_and(|number| (0.0..=1.0).contains(&number))
}

/// Whether the text is only 0s and 1s, ignoring whitespace. Text such as
/// `0 1 1 1 1` is also a YOLO box, and counts as that instead.
pub fn is_bit_string(text: &str) -> bool {
    let mut characters = without_bom(text)
        .chars()
        .filter(|c| !c.is_whitespace())
        .peekable();
    characters.peek().is_some() && characters.all(|c| matches!(c, '0' | '1')) && !is_yolo(text)
}

/// `str::trim` keeps a byte order mark, because it is not whitespace.
fn without_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}
