#[cfg(test)]
mod tests;

pub type Rgba = [u8; 4];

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

fn parse_number(text: &str) -> Option<u8> {
    let is_number = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then(|| text.parse().unwrap_or(u8::MAX))
}
