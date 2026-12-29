use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;

use crate::common::{Place, Screen};

const UNDO: &str = "labels-undo";
const REDO: &str = "labels-redo";
const VISIBILITY: &str = "labels-visibility";
const CROSSHAIR: &str = "labels-crosshair";
const ERASE: &str = "labels-erase";
const SETTINGS: &str = "labels-class-settings";
const CLASS: &str = "labels-class";

impl Screen<'_> {
    fn is_on(&mut self, id: &'static str) -> bool {
        self.frame(|window, _| window.find(id).checked()) == Some(true)
    }

    /// Whether undo and redo can be pressed.
    fn steps(&mut self) -> (bool, bool) {
        (self.is_enabled(UNDO), self.is_enabled(REDO))
    }
}

#[gpui_kit::test]
fn the_toolbar_and_the_keys_agree(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 2, &[]);
    let mut screen = Screen::open(&place, &folder, cx);
    for (id, text) in [
        (UNDO, "復原 (Ctrl+Z)"),
        (REDO, "重做 (Ctrl+Y)"),
        (VISIBILITY, "標籤可見性 (H)：全顯示"),
        (CROSSHAIR, "十字準線 (G)"),
        (ERASE, "範圍刪除模式 (E)"),
        (SETTINGS, "類別設定"),
    ] {
        screen.assert_label(id, text);
    }
    assert_eq!(screen.steps(), (false, false));

    screen.drag((10.0, 10.0), (50.0, 50.0));
    assert_eq!(screen.steps(), (true, false));
    let buttons = |screen: &mut Screen, id, _| screen.click(id);
    let keys = |screen: &mut Screen, _, key| screen.press(key);
    type Way = fn(&mut Screen, &'static str, &'static str);
    for way in [buttons as Way, keys] {
        way(&mut screen, UNDO, "ctrl-z");
        assert_eq!(screen.steps(), (false, true));
        screen.assert_saved("0.txt", None);
        way(&mut screen, REDO, "ctrl-y");
        assert_eq!(screen.steps(), (true, false));

        for (text, is_on) in [("僅框", true), ("全隱藏", true), ("全顯示", false)] {
            way(&mut screen, VISIBILITY, "h");
            screen.assert_label(VISIBILITY, &format!("標籤可見性 (H)：{text}"));
            assert_eq!(screen.is_on(VISIBILITY), is_on, "{text}");
        }
        for (id, key) in [(CROSSHAIR, "g"), (ERASE, "e")] {
            let before = screen.is_on(id);
            assert_eq!(before, id == CROSSHAIR);
            way(&mut screen, id, key);
            assert_eq!(screen.is_on(id), !before, "{id}");
            way(&mut screen, id, key);
            assert_eq!(screen.is_on(id), before, "{id}");
        }
    }

    // The steps belong to the image, the rest to the folder.
    for key in ["h", "g", "e", "right"] {
        screen.press(key);
    }
    assert_eq!(screen.steps(), (false, false));
    screen.assert_label(VISIBILITY, "標籤可見性 (H)：僅框");
    assert!(!screen.is_on(CROSSHAIR));
    assert!(screen.is_on(ERASE));
    screen.press("left");
    assert_eq!(screen.steps(), (true, false));

    screen.open_folder(&folder);
    assert_eq!(screen.steps(), (false, false));
    screen.assert_label(VISIBILITY, "標籤可見性 (H)：全顯示");
    assert!(screen.is_on(CROSSHAIR));
    assert!(!screen.is_on(ERASE));
    screen.close();
}

#[gpui_kit::test]
fn deleted_images_have_no_box_tools(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder(".deleted", 1, &[]);
    let mut screen = Screen::open(&place, &folder, cx);
    screen.assert_label("labels-panel", "標註列表還沒完成");
    for id in [UNDO, REDO, VISIBILITY, CROSSHAIR, ERASE, SETTINGS, CLASS] {
        assert!(!screen.shows(id), "{id}");
    }
    screen.close();
}
