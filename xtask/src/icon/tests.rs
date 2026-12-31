use image::ImageFormat;

use super::*;

const ICON: &[u8] = include_bytes!("../../../crates/ml-app/assets/icon.ico");

fn number(at: usize, bytes: usize) -> usize {
    ICON[at..at + bytes]
        .iter()
        .rev()
        .fold(0, |number, byte| number << 8 | usize::from(*byte))
}

fn side(byte: u8) -> u32 {
    if byte == 0 { 256 } else { u32::from(byte) }
}

#[test]
fn the_icon_has_every_size_and_clear_corners() {
    assert_eq!(number(0, 2), 0);
    assert_eq!(number(2, 2), 1);

    let mut sizes = Vec::new();
    for index in 0..number(4, 2) {
        let entry = HEADER_BYTES + ENTRY_BYTES * index;
        let (width, height) = (side(ICON[entry]), side(ICON[entry + 1]));
        let (length, offset) = (number(entry + 8, 4), number(entry + 12, 4));
        let image =
            image::load_from_memory_with_format(&ICON[offset..offset + length], ImageFormat::Png)
                .unwrap()
                .into_rgba8();

        assert_eq!(image.dimensions(), (width, height));
        assert_eq!(width, height);
        for (x, y) in [
            (0, 0),
            (width - 1, 0),
            (0, height - 1),
            (width - 1, height - 1),
        ] {
            let alpha = image.get_pixel(x, y)[3];
            assert!(alpha <= 64, "size {width}, corner {x},{y}: alpha {alpha}");
        }
        sizes.push(width);
    }
    sizes.sort();
    assert_eq!(sizes, SIZES);
}
