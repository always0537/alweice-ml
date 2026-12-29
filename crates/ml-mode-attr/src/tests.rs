use super::*;

#[test]
fn has_the_saved_id_and_the_texts_on_screen() {
    assert_eq!(AttrMode.id(), "attr");
    assert_eq!(AttrMode.name(), "圖片屬性");
    assert_eq!(AttrMode.description(), "替整張圖片選擇屬性");
}

#[test]
fn accepts_only_its_label_format() {
    for (text, fits) in [("0101", true), ("0 0.5 0.5 0.1 0.1", false)] {
        assert_eq!(AttrMode.label_fits(text), fits, "{text:?}");
    }
}

fn fit_with(plates: Option<&str>) -> Fit {
    AttrMode.fit(&|name| {
        assert_eq!(name, "plate.names");
        plates.map(str::to_string)
    })
}

#[test]
fn fits_a_folder_with_valid_plates() {
    assert_eq!(
        fit_with(Some("single text GENDER Male Female")),
        Fit::Fits("找到 plate.names".to_string())
    );
}

#[test]
fn says_what_is_wrong_with_the_plates() {
    let third_line_broken = "single text GENDER Male\nmultiple color TOP Red\nsingle text AGE";
    for (plates, reason) in [
        (None, "找不到 plate.names"),
        (Some(third_line_broken), "plate.names 第 3 行的格式不對"),
        (Some(""), "plate.names 第 1 行的格式不對"),
    ] {
        assert_eq!(fit_with(plates), Fit::Missing(reason.to_string()));
    }
}
