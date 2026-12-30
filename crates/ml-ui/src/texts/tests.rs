use super::*;

#[test]
fn file_size_picks_the_unit() {
    for (bytes, expected) in [
        (0, "0 B"),
        (1023, "1023 B"),
        (1024, "1.0 KB"),
        (1536, "1.5 KB"),
        (1024 * 1024 - 1, "1024.0 KB"),
        (1024 * 1024, "1.0 MB"),
        (2500 * 1024 * 1024, "2500.0 MB"),
    ] {
        assert_eq!(file_size(bytes), expected);
    }
}

#[test]
fn the_list_tells_when_images_are_left_out() {
    for (listed, all, title, count) in [
        (10, 10, "圖片列表", "10 張"),
        (3, 10, "篩選結果", "3 張 / 10 張"),
        (0, 10, "篩選結果", "0 張 / 10 張"),
        // Two were deleted.
        (8, 8, "圖片列表", "8 張"),
        (0, 0, "圖片列表", "0 張"),
    ] {
        assert_eq!(list_title(listed, all), title);
        assert_eq!(image_count(listed, all), count);
    }
}
