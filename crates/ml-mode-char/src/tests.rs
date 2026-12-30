use super::*;

#[test]
fn has_the_saved_id_and_the_texts_on_screen() {
    assert_eq!(CharMode.id(), "char");
    assert_eq!(CharMode.name(), "車牌字元");
    assert_eq!(CharMode.description(), "框出車牌上的每一個字元");
}

#[test]
fn accepts_only_its_label_format() {
    for (text, fits) in [("0101", false), ("0 0.5 0.5 0.1 0.1", true)] {
        assert_eq!(CharMode.label_fits(text), fits, "{text:?}");
    }
}

fn fit_with(classes: Option<&str>) -> Fit {
    CharMode.fit(&|name| {
        assert_eq!(name, "class.name");
        classes.map(str::to_string)
    })
}

#[test]
fn fits_a_folder_with_a_single_character_class() {
    assert_eq!(
        fit_with(Some("car\nA\n")),
        Fit::Fits("class.name 裡有單一字元的類別".to_string())
    );
}

#[test]
fn says_what_is_wrong_with_the_classes() {
    for (classes, reason) in [
        (None, "找不到 class.name"),
        (Some("car\n"), "class.name 裡沒有單一字元的類別"),
    ] {
        assert_eq!(fit_with(classes), Fit::Missing(reason.to_string()));
    }
}

#[test]
fn pausing_the_characters_is_one_more_fixed_key() {
    let expected = [FIXED_KEYS, &["ctrl-t"]].concat();
    assert_eq!(CharMode.fixed_keys(), expected);
}
