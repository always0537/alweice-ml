//! What color the text of an item in `plate.names` means.

#[cfg(test)]
mod tests;

/// Red, green, blue and how opaque it is.
pub type Rgba = [u8; 4];

/// `None` when the text is not a color. Knows `255,0,0` and the colors of CSS.
pub fn parse_color(text: &str) -> Option<Rgba> {
    if let Some([red, green, blue]) = parse_numbers(text) {
        return Some([red, green, blue, u8::MAX]);
    }
    let color: svgtypes::Color = text.parse().ok()?;
    Some([color.red, color.green, color.blue, color.alpha])
}

fn parse_numbers(text: &str) -> Option<[u8; 3]> {
    let mut parts = text.split(',').map(parse_number);
    let numbers = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(numbers)
}

/// Numbers over 255 count as 255, however long they are.
fn parse_number(text: &str) -> Option<u8> {
    let is_number = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    // Only a number that is too large can still fail.
    is_number.then(|| text.parse().unwrap_or(u8::MAX))
}
