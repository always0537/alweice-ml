//! Turns image files into pixels that are ready to draw. Everything here is a
//! plain function; running it in the background is up to the caller.

#[cfg(test)]
mod tests;

use std::fs::File;
use std::io::BufReader;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};

/// The longest side of a texture that GPUI can hold.
const MAX_SIDE: u32 = 16384;

const MAX_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// Four bytes per pixel, row by row from the top left, without gaps. Alpha
    /// is not premultiplied.
    pub bgra: Vec<u8>,
    /// The upright size in the file. It differs from `width` and `height` when
    /// the picture was scaled down; coordinates always refer to this size.
    pub original: (u32, u32),
}

/// Carries no reason on purpose: the screen shows the same message for all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureError;

/// Scales the picture down only when a side is longer than GPUI can hold.
pub fn load(path: &Path) -> Result<Picture, PictureError> {
    catch_panic(|| read(path, (MAX_SIDE, MAX_SIDE)))
}

/// Fits the picture into `max` and keeps its proportions. Never enlarges it.
pub fn thumbnail(path: &Path, max: (u32, u32)) -> Result<Picture, PictureError> {
    catch_panic(|| read(path, max))
}

/// A decoder may panic on a broken file. GPUI does not catch panics in
/// background work, so one would close the whole app.
fn catch_panic<T>(work: impl FnOnce() -> Result<T, PictureError>) -> Result<T, PictureError> {
    // Nothing the closure touched is used after a panic.
    catch_unwind(AssertUnwindSafe(work)).unwrap_or(Err(PictureError))
}

fn read(path: &Path, max: (u32, u32)) -> Result<Picture, PictureError> {
    let upright = decode(path)?;
    let original = (upright.width(), upright.height());
    let mut image = DynamicImage::ImageRgba8(upright.into_rgba8());
    // `DynamicImage::thumbnail` would enlarge an image that already fits.
    if original.0 > max.0 || original.1 > max.1 {
        image = image.thumbnail(max.0, max.1);
    }
    let (width, height) = (image.width(), image.height());
    let mut bgra = image.into_rgba8().into_raw();
    for pixel in bgra.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Ok(Picture {
        width,
        height,
        bgra,
        original,
    })
}

fn decode(path: &Path) -> Result<DynamicImage, PictureError> {
    let file = File::open(path).map_err(|_| PictureError)?;
    let file_bytes = file.metadata().map_err(|_| PictureError)?.len();
    let mut reader = ImageReader::new(BufReader::new(file))
        .with_guessed_format()
        .map_err(|_| PictureError)?;
    // The JPEG decoder ignores the limits and reads the whole file into memory.
    if reader.format() == Some(ImageFormat::Jpeg) && file_bytes > MAX_BYTES {
        return Err(PictureError);
    }
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_BYTES);
    reader.limits(limits);

    let mut decoder = reader.into_decoder().map_err(|_| PictureError)?;
    // Only `ImageReader::decode` checks the output size, and it ignores the
    // orientation.
    if !fits_in_memory(decoder.total_bytes(), decoder.dimensions()) {
        return Err(PictureError);
    }
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    // A JPEG that was cut off still loads, with the missing part blank. This is
    // on purpose, although the other formats fail: the readable part is useful.
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| PictureError)?;
    image.apply_orientation(orientation);
    Ok(image)
}

fn fits_in_memory(decoded_bytes: u64, (width, height): (u32, u32)) -> bool {
    let bgra_bytes = (u64::from(width) * u64::from(height)).saturating_mul(4);
    decoded_bytes <= MAX_BYTES && bgra_bytes <= MAX_BYTES
}

/// Multiplies each color by `percent`; 100 changes nothing. Alpha stays.
pub fn brighten(picture: &Picture, percent: u16) -> Picture {
    let scaled: [u8; 256] = std::array::from_fn(|value| {
        let rounded = (value as u32 * u32::from(percent) + 50) / 100;
        rounded.min(255) as u8
    });
    let mut brightened = picture.clone();
    for [blue, green, red, _] in brightened.bgra.as_chunks_mut::<4>().0 {
        for color in [blue, green, red] {
            *color = scaled[usize::from(*color)];
        }
    }
    brightened
}

/// Which pictures to have in memory, most urgent first: the current one, the
/// next 4, then the previous 2. Empty when `current` is not in the list.
pub fn wanted(current: usize, total: usize) -> Vec<usize> {
    if current >= total {
        return Vec::new();
    }
    let next = (current + 1..total).take(4);
    let previous = (0..current).rev().take(2);
    std::iter::once(current)
        .chain(next)
        .chain(previous)
        .collect()
}
