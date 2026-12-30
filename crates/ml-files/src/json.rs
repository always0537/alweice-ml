use serde_json::{Map, Value};

pub fn parse_object(text: &str) -> Map<String, Value> {
    // Some editors add a byte order mark, which serde_json does not accept.
    // Taking such a file for a broken one would erase it on the next save.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    serde_json::from_str(text).unwrap_or_default()
}

pub fn object_text(object: Map<String, Value>) -> String {
    format!("{:#}", Value::Object(object))
}
