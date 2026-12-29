//! Reads image files that each test writes into its own temporary folder.

use std::fs;
use std::path::PathBuf;

use image::codecs::jpeg::JpegEncoder;
use image::{ImageEncoder, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};
use ml_image::{Picture, PictureError, load, thumbnail};
use tempfile::TempDir;

const RED: [u8; 4] = [0, 0, 255, 255];
const BLUE: [u8; 4] = [255, 0, 0, 255];

/// The left half is red and the right half is blue.
fn red_and_blue(width: u32, height: u32) -> RgbImage {
    RgbImage::from_fn(width, height, |x, _| {
        if x < width / 2 {
            Rgb([255, 0, 0])
        } else {
            Rgb([0, 0, 255])
        }
    })
}

fn write(folder: &TempDir, name: &str, bytes: &[u8]) -> PathBuf {
    let path = folder.path().join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn save(folder: &TempDir, name: &str, image: &RgbImage, format: ImageFormat) -> PathBuf {
    let path = folder.path().join(name);
    image.save_with_format(&path, format).unwrap();
    path
}

fn jpeg_with_exif(image: &RgbImage, exif: Vec<u8>) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut bytes, 100);
    encoder.set_exif_metadata(exif).unwrap();
    encoder.encode_image(image).unwrap();
    bytes
}

/// A TIFF header and one entry: the orientation tag.
fn exif_orientation(value: u8) -> Vec<u8> {
    let mut exif = b"II\x2A\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
    exif.extend([value, 0, 0, 0, 0, 0, 0, 0]);
    exif
}

fn size(picture: &Picture) -> (u32, u32) {
    (picture.width, picture.height)
}

#[track_caller]
fn assert_pixel(picture: &Picture, x: u32, y: u32, expected: [u8; 4]) {
    let start = (y * picture.width + x) as usize * 4;
    let actual = &picture.bgra[start..start + 4];
    // JPEG is lossy.
    let close = actual
        .iter()
        .zip(expected)
        .all(|(a, e)| a.abs_diff(e) <= 40);
    assert!(close, "({x}, {y}) is {actual:?}, not {expected:?}");
}

#[test]
fn load_reads_every_format() {
    let folder = TempDir::new().unwrap();
    let image = red_and_blue(32, 16);
    for (name, format) in [
        ("a.jpg", ImageFormat::Jpeg),
        ("a.png", ImageFormat::Png),
        ("a.bmp", ImageFormat::Bmp),
        ("a.webp", ImageFormat::WebP),
        ("a.tiff", ImageFormat::Tiff),
    ] {
        let path = save(&folder, name, &image, format);
        let picture = load(&path).unwrap_or_else(|_| panic!("cannot load {name}"));
        assert_eq!(size(&picture), (32, 16), "{name}");
        assert_eq!(picture.original, (32, 16), "{name}");
        assert_eq!(picture.bgra.len(), 32 * 16 * 4, "{name}");
        assert_pixel(&picture, 2, 8, RED);
        assert_pixel(&picture, 29, 8, BLUE);
    }
}

#[test]
fn load_keeps_the_row_order_and_the_alpha() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("a.png");
    let mut image = RgbaImage::new(2, 2);
    image.put_pixel(0, 0, Rgba([1, 2, 3, 128]));
    image.put_pixel(1, 0, Rgba([4, 5, 6, 0]));
    image.put_pixel(0, 1, Rgba([7, 8, 9, 255]));
    image.put_pixel(1, 1, Rgba([10, 11, 12, 1]));
    image.save(&path).unwrap();

    assert_eq!(
        load(&path).unwrap().bgra,
        [3, 2, 1, 128, 6, 5, 4, 0, 9, 8, 7, 255, 12, 11, 10, 1]
    );
}

#[test]
fn load_goes_by_the_content() {
    let folder = TempDir::new().unwrap();
    let path = save(&folder, "a.jpg", &red_and_blue(6, 4), ImageFormat::Png);
    assert_eq!(size(&load(&path).unwrap()), (6, 4));
}

#[test]
fn load_applies_the_orientation() {
    let folder = TempDir::new().unwrap();
    let bytes = jpeg_with_exif(&red_and_blue(6, 4), exif_orientation(6));
    let picture = load(&write(&folder, "a.jpg", &bytes)).unwrap();

    assert_eq!(size(&picture), (4, 6));
    assert_eq!(picture.original, (4, 6));
    assert_pixel(&picture, 1, 0, RED);
    assert_pixel(&picture, 1, 5, BLUE);
}

#[test]
fn load_ignores_a_broken_orientation() {
    let folder = TempDir::new().unwrap();
    for exif in [exif_orientation(9), b"not exif".to_vec()] {
        let bytes = jpeg_with_exif(&red_and_blue(6, 4), exif);
        let picture = load(&write(&folder, "a.jpg", &bytes)).unwrap();
        assert_eq!(size(&picture), (6, 4));
    }
}

#[test]
fn load_shows_the_readable_part_of_a_cut_jpeg() {
    let folder = TempDir::new().unwrap();
    let image = red_and_blue(320, 240);
    let whole = fs::read(save(&folder, "whole.jpg", &image, ImageFormat::Jpeg)).unwrap();
    let picture = load(&write(&folder, "cut.jpg", &whole[..whole.len() / 2])).unwrap();

    assert_eq!(size(&picture), (320, 240));
    assert_eq!(picture.original, (320, 240));
    assert_pixel(&picture, 2, 2, RED);
    assert_pixel(&picture, 317, 2, BLUE);
    // The cut reached the pixels, not only the end marker.
    let last_row = (239 * 320 + 2) * 4;
    let red = picture.bgra[last_row + 2];
    assert!(red < 200, "the last row is still red: {red}");
}

#[test]
fn load_shrinks_what_the_gpu_cannot_hold() {
    let folder = TempDir::new().unwrap();
    let path = save(&folder, "a.png", &red_and_blue(16385, 2), ImageFormat::Png);
    let picture = load(&path).unwrap();

    assert_eq!(picture.width, 16384);
    assert!(picture.height >= 1);
    assert_eq!(picture.original, (16385, 2));
    assert_eq!(
        picture.bgra.len(),
        picture.width as usize * picture.height as usize * 4
    );
    assert_pixel(&picture, 0, 0, RED);
    assert_pixel(&picture, 16383, 0, BLUE);
}

fn broken_files(folder: &TempDir) -> [PathBuf; 4] {
    let image = red_and_blue(64, 64);
    let whole = fs::read(save(folder, "whole.png", &image, ImageFormat::Png)).unwrap();
    [
        folder.path().join("missing.png"),
        write(folder, "empty.png", b""),
        write(folder, "text.jpg", b"this is not an image"),
        write(folder, "cut.png", &whole[..whole.len() / 2]),
    ]
}

#[test]
fn load_fails_on_broken_files() {
    let folder = TempDir::new().unwrap();
    for path in broken_files(&folder) {
        assert_eq!(load(&path), Err(PictureError), "{}", path.display());
    }
}

#[test]
fn thumbnail_keeps_the_ratio() {
    let folder = TempDir::new().unwrap();
    let path = save(&folder, "a.png", &red_and_blue(400, 200), ImageFormat::Png);
    let picture = thumbnail(&path, (100, 100)).unwrap();

    assert_eq!(size(&picture), (100, 50));
    assert_eq!(picture.original, (400, 200));
    assert_eq!(picture.bgra.len(), 100 * 50 * 4);
    assert_pixel(&picture, 0, 0, RED);
    assert_pixel(&picture, 99, 49, BLUE);
}

#[test]
fn thumbnail_of_small_and_thin_images() {
    let folder = TempDir::new().unwrap();
    let small = save(&folder, "small.png", &red_and_blue(6, 4), ImageFormat::Png);
    let picture = thumbnail(&small, (100, 100)).unwrap();
    assert_eq!(size(&picture), (6, 4));
    assert_eq!(picture.original, (6, 4));

    let thin = save(
        &folder,
        "thin.png",
        &red_and_blue(1000, 1),
        ImageFormat::Png,
    );
    let picture = thumbnail(&thin, (100, 100)).unwrap();
    assert_eq!(size(&picture), (100, 1));
    assert_eq!(picture.original, (1000, 1));
}

#[test]
fn thumbnail_applies_the_orientation() {
    let folder = TempDir::new().unwrap();
    let bytes = jpeg_with_exif(&red_and_blue(60, 40), exif_orientation(6));
    let picture = thumbnail(&write(&folder, "a.jpg", &bytes), (30, 30)).unwrap();

    assert_eq!(size(&picture), (20, 30));
    assert_eq!(picture.original, (40, 60));
    assert_pixel(&picture, 10, 2, RED);
    assert_pixel(&picture, 10, 27, BLUE);
}

#[test]
fn thumbnail_fails_on_broken_files() {
    let folder = TempDir::new().unwrap();
    for path in broken_files(&folder) {
        let result = thumbnail(&path, (100, 100));
        assert_eq!(result, Err(PictureError), "{}", path.display());
    }
}
