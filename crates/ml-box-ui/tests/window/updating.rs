//! An update that is about to install while the user is in the middle of something.

use std::time::Duration;

use gpui_kit::TestAppContext;
use ml_files::read_class_settings;

use crate::common::{Place, Screen, text};

const NOTICE: &str = "notice-update";
const DOWNLOADED: &str = "已下載 1.3.0，關掉開著的視窗、等目前的工作做完就會安裝";
const FILTER: &str = "labels-filter";

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];
/// On the tag of `A`.
const TAG: (f64, f64) = (11.0, 11.0);

impl Screen<'_> {
    /// Downloads the newer version while the system dialog holds it up, so that `open`
    /// comes before it is installed. Then checks that the update waits.
    fn update_during(&mut self, open: impl FnOnce(&mut Self)) {
        self.click("toolbar-open");
        self.click("update-now");
        self.assert_label(NOTICE, DOWNLOADED);
        open(self);
        self.cx.simulate_path_prompt_response(|_| None);
        self.wait(1_000);
        assert!(!self.shows("updating"));
        self.assert_label(NOTICE, DOWNLOADED);
    }

    fn wait(&mut self, milliseconds: u64) {
        let time = Duration::from_millis(milliseconds);
        self.cx.executor().advance_clock(time);
        self.cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn the_update_waits_for_open_windows(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A)]);
    let names = ("class.name", "car\nbus\nvan\n");
    let folder = place.image_folder("a", 1, &[("0.txt", &labels), names]);
    let mut screen = Screen::open(&place, &folder, cx);
    screen.updates.publish();
    screen.click("toolbar-settings");
    screen.click("settings-about");
    screen.click("about-check");
    screen.click("settings-close");

    screen.update_during(|screen| {
        screen.click("labels-class-settings");
        screen.click(("class-enabled", 2_u32));
    });
    screen.click("class-settings-save");
    assert!(!screen.shows("class-settings"));
    screen.click("update-cancel");

    screen.update_during(|screen| {
        screen.right_click_at(TAG.0, TAG.1);
        assert!(screen.shows("class-picker"));
    });
    screen.press("down");
    screen.press("enter");
    let changed = text(&[(1, A)]);
    screen.assert_saved("0.txt", Some(&changed));
    screen.click("update-cancel");

    screen.update_during(|screen| {
        screen.click(FILTER);
        assert!(screen.has_item("bus"));
    });
    screen.pick("bus");
    screen.wait(1_000);
    assert!(!screen.shows("updating"), "the list is still open");
    screen.press("escape");
    screen.assert_label(FILTER, "bus");

    // Now nothing is in the way, not even a box that is being drawn.
    screen.down(50.0, 40.0);
    screen.drag_to(70.0, 60.0);
    for _ in 0..100 {
        if !screen.shows("updating") {
            screen.wait(10);
        }
    }
    assert!(screen.shows("updating"));
    screen.up(70.0, 60.0);
    screen.press("delete");
    screen.assert_saved("0.txt", Some(&changed));
    screen.wait(1_000);
    assert!(screen.is_gone());
    screen.assert_saved("0.txt", Some(&changed));
    let disabled = read_class_settings(&folder).unwrap().disabled;
    assert_eq!(disabled, ["van"]);
}
