use super::is_download_name;

#[test]
fn only_the_exact_name_is_a_download() {
    assert!(is_download_name("download-1-1"));
    assert!(is_download_name("download-31240-12"));
    for name in [
        "download-old",
        "download-1",
        "download-1-",
        "download--1",
        "download-1-1-1",
        "download-+1-1",
        "download-1-1.bak",
        "my-download-1-1",
        "Download-1-1",
    ] {
        assert!(!is_download_name(name), "{name}");
    }
}
