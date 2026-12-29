use super::*;

#[test]
fn has_the_saved_id_and_the_texts_on_screen() {
    assert_eq!(BoxMode.id(), "box");
    assert_eq!(BoxMode.name(), "物件框");
    assert_eq!(BoxMode.description(), "框出圖片裡的物件並選擇類別");
}

#[test]
fn accepts_only_its_label_format() {
    for (text, fits) in [("0101", false), ("0 0.5 0.5 0.1 0.1", true)] {
        assert_eq!(BoxMode.label_fits(text), fits, "{text:?}");
    }
}

#[test]
fn fits_every_folder() {
    assert_eq!(
        BoxMode.fit(&|_| None),
        Fit::Fits("任何資料夾都可以用".to_string())
    );
}
