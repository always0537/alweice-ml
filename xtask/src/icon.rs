//! Draws the icon of the program: a picture with a labeling box on it.

#[cfg(test)]
mod tests;

use std::fs;
use std::ops::Range;

use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};

use crate::workspace_root;

/// The sizes Windows asks for at its usual display scales.
const SIZES: [u32; 14] = [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256];

const HEADER_BYTES: usize = 6;
const ENTRY_BYTES: usize = 16;

type Color = [u8; 3];

const BACKGROUND: Color = [0x26, 0x32, 0x38];
const SKY: Color = [0x90, 0xCA, 0xF9];
const MOUNTAIN: Color = [0x4C, 0x8C, 0x50];
const BOX: Color = [0xFF, 0xA7, 0x26];

// Positions and lengths are parts of the width of the icon.
const CORNER_RADIUS: f32 = 0.18;
const PICTURE_X: Range<f32> = 0.11..0.89;
const PICTURE_Y: Range<f32> = 0.17..0.83;
const BOX_X: Range<f32> = 0.40..0.82;
const BOX_Y: Range<f32> = 0.34..0.76;
const BOX_LINE: f32 = 0.075;
/// A thinner line is hard to see in the smallest icon.
const MIN_BOX_LINE_PIXELS: f32 = 1.5;

/// Each pixel is the average of this many points in each direction, which
/// makes the edges smooth.
const POINTS: u32 = 8;

pub fn write() -> Result<(), String> {
    let path = workspace_root()?.join("crates/ml-app/assets/icon.ico");
    fs::write(&path, icon()?).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

fn icon() -> Result<Vec<u8>, String> {
    let mut entries = Vec::new();
    let mut images = Vec::new();
    for size in SIZES {
        let mut png = Vec::new();
        PngEncoder::new(&mut png)
            .write_image(&draw(size), size, size, ExtendedColorType::Rgba8)
            .map_err(|error| format!("cannot write the icon of {size} pixels: {error}"))?;

        // One byte cannot hold 256, so the format writes it as 0.
        let side = u8::try_from(size).unwrap_or(0);
        let offset = HEADER_BYTES + ENTRY_BYTES * SIZES.len() + images.len();
        // Width, height, no palette, a reserved byte, 1 plane, 32 bits per pixel.
        entries.extend([side, side, 0, 0, 1, 0, 32, 0]);
        entries.extend((png.len() as u32).to_le_bytes());
        entries.extend((offset as u32).to_le_bytes());
        images.extend(png);
    }

    // A reserved number, the type (1 is an icon), and the number of images.
    let mut icon = Vec::new();
    for number in [0, 1, SIZES.len() as u16] {
        icon.extend(number.to_le_bytes());
    }
    icon.extend(entries);
    icon.extend(images);
    Ok(icon)
}

/// The pixels of one size as RGBA.
fn draw(size: u32) -> Vec<u8> {
    let box_line = BOX_LINE.max(MIN_BOX_LINE_PIXELS / size as f32);
    let place = |point: u32| (point as f32 + 0.5) / (size * POINTS) as f32;
    let mut pixels = Vec::new();
    for y in 0..size {
        for x in 0..size {
            let mut sum = [0; 3];
            let mut covered = 0;
            for point_y in y * POINTS..(y + 1) * POINTS {
                for point_x in x * POINTS..(x + 1) * POINTS {
                    if let Some(color) = color_at(place(point_x), place(point_y), box_line) {
                        covered += 1;
                        for (sum, part) in sum.iter_mut().zip(color) {
                            *sum += u32::from(part);
                        }
                    }
                }
            }
            // Transparent points must not darken the edge, so the color is the
            // average of the covered points only.
            pixels.extend(sum.map(|sum| (sum / covered.max(1)) as u8));
            pixels.push((covered * 255 / (POINTS * POINTS)) as u8);
        }
    }
    pixels
}

/// `None` is outside the rounded corners.
fn color_at(x: f32, y: f32, box_line: f32) -> Option<Color> {
    let past_corner = |at: f32| (CORNER_RADIUS - at.min(1.0 - at)).max(0.0);
    if past_corner(x).hypot(past_corner(y)) > CORNER_RADIUS {
        return None;
    }
    let in_box = BOX_X.contains(&x) && BOX_Y.contains(&y);
    let inside_line = (BOX_X.start + box_line..BOX_X.end - box_line).contains(&x)
        && (BOX_Y.start + box_line..BOX_Y.end - box_line).contains(&y);
    Some(if in_box && !inside_line {
        BOX
    } else if !(PICTURE_X.contains(&x) && PICTURE_Y.contains(&y)) {
        BACKGROUND
    } else if is_mountain(x, y) {
        MOUNTAIN
    } else {
        SKY
    })
}

fn is_mountain(x: f32, y: f32) -> bool {
    // Peak x, peak y, and how far the side goes out for each step down.
    [(0.33, 0.42, 0.75), (0.66, 0.52, 0.8)]
        .iter()
        .any(|(peak_x, peak_y, slope)| (x - peak_x).abs() < (y - peak_y) * slope)
}
