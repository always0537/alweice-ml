//! The color of each class, the same as in other labeling tools that read the
//! same folder.

#[cfg(test)]
mod tests;

use ml_label::REDACT;

/// Red, green and blue.
pub type Rgb = [u8; 3];

pub const WHITE: Rgb = [0xff; 3];

const FIRST_CLASSES: [u32; 30] = [
    0xe6194b, 0x3cb44b, 0xffe119, 0x4363d8, 0xf58231, 0x911eb4, 0x42d4f4, 0xf032e6, 0xbfef45,
    0xfabed4, 0x469990, 0xdcbeff, 0x9a6324, 0xfffac8, 0x800000, 0xaaffc3, 0x808000, 0xffd8b1,
    0x000075, 0xa9a9a9, 0xffffff, 0xe6beff, 0xfabebe, 0x008080, 0xe6194b, 0x3cb44b, 0xffe119,
    0x4363d8, 0xf58231, 0x911eb4,
];

const GOLDEN_RATIO: f64 = 0.618033988749895;
const SATURATION: f64 = 0.8;
const BRIGHTNESS: f64 = 0.95;

pub fn class_color(class: u32) -> Rgb {
    if class == REDACT {
        return WHITE;
    }
    match FIRST_CLASSES.get(class as usize) {
        Some(color) => {
            let [_, red, green, blue] = color.to_be_bytes();
            [red, green, blue]
        }
        // Steps of the golden ratio keep the hues of neighbors far apart.
        None => from_hue((f64::from(class) * GOLDEN_RATIO).fract() * 360.0),
    }
}

/// `hue` is in degrees.
fn from_hue(hue: f64) -> Rgb {
    [5.0, 3.0, 1.0].map(|offset| {
        let k = (offset + hue / 60.0) % 6.0;
        let drop = k.min(4.0 - k).clamp(0.0, 1.0);
        let value = BRIGHTNESS - BRIGHTNESS * SATURATION * drop;
        (value * 255.0).round() as u8
    })
}
