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

const LOGO: &str = include_str!("../../crates/ml-ui/assets/alweice-mark-white.svg");
const LOGO_SHARE_OF_THE_SIDE: f32 = 0.84;
const SQUARE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
  <rect width="100" height="100" rx="20" fill="#2F8F83"/>
</svg>"##;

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
    let mut picture = Pixmap::new(size, size).ok_or("the icon has no size")?;
    for (drawing, share) in [(SQUARE, 1.0), (LOGO, LOGO_SHARE_OF_THE_SIDE)] {
        let drawing = Tree::from_str(drawing, &Options::default())
            .map_err(|error| format!("cannot read a drawing of the icon: {error}"))?;
        let side = size as f32 * share;
        let margin = (size as f32 - side) / 2.0;
        let place = Transform::from_scale(
            side / drawing.size().width(),
            side / drawing.size().height(),
        )
        .post_translate(margin, margin);
        resvg::render(&drawing, place, &mut picture.as_mut());
    }
    Ok(picture.take_demultiplied())
}
