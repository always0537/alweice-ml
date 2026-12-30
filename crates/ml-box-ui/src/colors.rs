#[cfg(test)]
mod tests;

use ml_label::REDACT;
use ml_ui::colors;
pub use ml_ui::colors::{Rgb, WHITE};

pub fn class_color(class: u32) -> Rgb {
    if class == REDACT {
        WHITE
    } else {
        colors::class_color(class)
    }
}
