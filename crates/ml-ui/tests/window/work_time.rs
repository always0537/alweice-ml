//! Counting the time that the user works.

use std::fs;
use std::path::Path;
use std::time::Duration;

use gpui_kit::test::{TestEventExt, TestWindowExt};
use gpui_kit::{MouseButton, ScrollDelta, TestAppContext, point, px};
use ml_files::{add_elapsed, read_elapsed};

use crate::common::{ALWAYS, Place, Screen};

impl Screen<'_> {
    fn move_mouse(&mut self) {
        let at = self.bounds("canvas").center();
        self.frame(|window, cx| window.pointer_move(at, None, cx));
    }

    fn pass(&mut self, seconds: u64) {
        for _ in 0..seconds {
            self.cx.executor().advance_clock(Duration::from_secs(1));
            self.cx.run_until_parked();
        }
    }

    /// The mouse moves often enough.
    fn work(&mut self, seconds: u64) {
        for _ in 0..seconds {
            self.move_mouse();
            self.pass(1);
        }
    }

    /// What the mode is told, in milliseconds.
    fn elapsed(&mut self) -> u128 {
        let seat = self.log.seat();
        self.cx.read(|cx| seat.read(cx).elapsed(cx)).as_millis()
    }

    /// What is in the file, once everything is written.
    fn saved(&mut self, folder: &Path) -> u64 {
        let seat = self.log.seat();
        self.cx.read(|cx| seat.read(cx).saver.settle_all());
        read_elapsed(folder).unwrap()
    }
}

#[gpui_kit::test]
fn time_goes_on_after_reopening(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 2);
    add_elapsed(&folder, 100_000).unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    assert_eq!(screen.elapsed(), 100_000);
    screen.move_mouse();
    screen.pass(8);
    let first = screen.elapsed();
    // Nobody knows how much of the first second was work.
    assert!((107_000..=108_000).contains(&first), "{first}");
    assert_eq!(read_elapsed(&folder).unwrap(), 100_000);

    screen.open(&folder);
    assert_eq!(screen.elapsed(), first);
    screen.move_mouse();
    screen.pass(5);
    assert_eq!(screen.elapsed(), first + 5_000);
    screen.close();
    assert_eq!(u128::from(read_elapsed(&folder).unwrap()), first + 5_000);
}

#[gpui_kit::test]
fn any_input_counts(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    let mut check = |name: &str, act: &dyn Fn(&mut Screen)| {
        screen.pass(15);
        let before = screen.elapsed();
        screen.pass(2);
        assert_eq!(screen.elapsed(), before, "before {name}");
        act(&mut screen);
        screen.pass(2);
        assert_eq!(screen.elapsed(), before + 2_000, "{name}");
    };
    check("a key", &|screen| screen.press("right"));
    check("the wheel", &|screen| {
        screen.frame(|window, cx| {
            let delta = ScrollDelta::Lines(point(0.0, 1.0));
            window.scroll("canvas", delta, cx);
        });
    });
    check("a button", &|screen| {
        // Where the mouse is already, so that it does not move.
        let at = screen.bounds("canvas").center();
        screen.frame(|window, cx| window.pointer_down(at, MouseButton::Left, cx));
    });
    check("a key for a dialog", &|screen| screen.press("ctrl-f"));
    check("the mouse over a dialog", &|screen| {
        assert!(screen.shows("goto"));
        let at = screen.bounds("goto").center() + point(px(1.0), px(0.0));
        screen.frame(|window, cx| window.pointer_move(at, None, cx));
    });
}

#[gpui_kit::test]
fn time_is_saved_at_the_right_moments(cx: &mut TestAppContext) {
    let place = Place::new();
    let a = place.known_folder("a", 2);
    let b = place.known_folder("b", 2);
    place.fill_trash(&b, &["old"]);
    let trash = b.join(".deleted");
    place.remember_mode(&trash, ALWAYS);
    let mut screen = Screen::start(&place, cx);
    screen.open(&a);
    // Starts the clock.
    screen.pass(1);

    screen.work(29);
    assert_eq!(screen.saved(&a), 0);
    screen.work(1);
    assert_eq!(screen.saved(&a), 30_000);

    screen.work(3);
    assert_eq!(screen.saved(&a), 30_000);
    screen.open(&b);
    assert_eq!(screen.saved(&a), 33_000);

    screen.work(4);
    screen.click("toolbar-trash");
    assert_eq!(screen.saved(&b), 4_000);
    screen.work(40);
    assert_eq!(screen.elapsed(), 4_000);
    assert_eq!(screen.saved(&b), 4_000);
    screen.click("toolbar-trash");
    screen.work(2);
    assert_eq!(screen.elapsed(), 6_000);

    screen.open(&trash);
    screen.work(40);
    assert_eq!(screen.elapsed(), 0);
    screen.open(&a);
    screen.work(5);
    screen.close();
    assert_eq!(read_elapsed(&a).unwrap(), 38_000);
    assert_eq!(read_elapsed(&b).unwrap(), 6_000);
    assert!(!fs::exists(trash.join(".labeler.conf")).unwrap());
}

#[gpui_kit::test]
fn time_is_saved_when_the_app_quits(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 1);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.pass(1);
    screen.work(3);

    let _view = screen.log.main_view();
    screen.cx.quit();
    assert_eq!(read_elapsed(&folder).unwrap(), 3_000);
}
