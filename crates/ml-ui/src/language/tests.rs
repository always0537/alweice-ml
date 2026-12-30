use gpui_kit::TestAppContext;

use super::*;
use crate::text_format;

#[test]
fn a_code_that_is_not_known_means_chinese() {
    for (code, expected) in [
        (Some("zh-TW"), Language::Chinese),
        (Some("en"), Language::English),
        (Some("fr"), Language::Chinese),
        (None, Language::Chinese),
    ] {
        assert_eq!(Language::from_code(code), expected, "{code:?}");
    }
}

#[gpui_kit::test]
fn texts_are_in_the_current_language(cx: &mut TestAppContext) {
    let count_text = |count: usize| {
        let images = plural(count, "image", "images");
        text_format!("{count} 張", "{count} {images}")
    };
    let texts = || {
        let counts = [0, 1, 2].map(count_text);
        let with_value = text_format!("{} 個", "{} of them", 5);
        (text("關閉", "Close"), counts, with_value)
    };
    let chinese = (
        "關閉",
        ["0 張", "1 張", "2 張"].map(String::from),
        "5 個".to_string(),
    );
    let english = (
        "Close",
        ["0 images", "1 image", "2 images"].map(String::from),
        "5 of them".to_string(),
    );

    assert_eq!(texts(), chinese);
    cx.update(|cx| set_language(Language::English, cx));
    assert_eq!(texts(), english);
    cx.update(|cx| set_language(Language::Chinese, cx));
    assert_eq!(texts(), chinese);
}

#[test]
fn a_button_without_a_key_does_not_mention_one() {
    for (key, expected) in [(Some("←"), "上一張 (←)"), (None, "上一張")] {
        assert_eq!(with_key("上一張", key), expected);
    }
}
