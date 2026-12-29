use gpui_kit::TestAppContext;

use crate::common::{Place, Screen, text};

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];
const B: [f64; 4] = [50.0, 10.0, 70.0, 30.0];

#[gpui_kit::test]
fn a_shortcut_changes_the_class(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = format!("{} 0.9", text(&[(0, A)]));
    let files = [
        ("0.txt", &*labels),
        ("class.name", "car\nbus\n"),
        (".labeler.conf", r#"{"classShortcuts": {"1": "b"}}"#),
    ];
    let folder = place.image_folder("a", 1, &files);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.click_at(20.0, 20.0);
    screen.press("b");
    screen.assert_saved("0.txt", Some(&text(&[(1, A)])));
    screen.press("ctrl-z");
    screen.assert_saved("0.txt", Some(&labels));

    // Nothing is selected any more, so it is for the next box.
    screen.press("b");
    screen.assert_saved("0.txt", Some(&labels));
    screen.drag((50.0, 10.0), (70.0, 30.0));
    let both = format!("{labels}\n{}", text(&[(1, B)]));
    screen.assert_saved("0.txt", Some(&both));
    screen.close();
}
