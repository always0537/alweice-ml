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
