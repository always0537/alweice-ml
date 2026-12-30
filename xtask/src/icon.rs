#[cfg(test)]
mod tests;

use std::fs;

use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};

use crate::workspace_root;

/// The sizes Windows asks for at its usual display scales.
const SIZES: [u32; 14] = [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256];

const HEADER_BYTES: usize = 6;
const ENTRY_BYTES: usize = 16;

const LOGO: &str = include_str!("../../crates/ml-app/assets/logo/alweice-mark.svg");
const LOGO_WITH_THICK_LINES: &str =
    include_str!("../../crates/ml-app/assets/logo/alweice-mark-small.svg");
const LARGEST_SIZE_WITH_THICK_LINES: u32 = 48;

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
            .write_image(&draw(size)?, size, size, ExtendedColorType::Rgba8)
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

fn draw(size: u32) -> Result<Vec<u8>, String> {
    let logo = if size <= LARGEST_SIZE_WITH_THICK_LINES {
        LOGO_WITH_THICK_LINES
    } else {
        LOGO
    };
    let logo = Tree::from_str(logo, &Options::default())
        .map_err(|error| format!("cannot read the logo: {error}"))?;
    let mut picture = Pixmap::new(size, size).ok_or("the icon has no size")?;
    let scale = Transform::from_scale(
        size as f32 / logo.size().width(),
        size as f32 / logo.size().height(),
    );
    resvg::render(&logo, scale, &mut picture.as_mut());
    Ok(picture.take_demultiplied())
}
