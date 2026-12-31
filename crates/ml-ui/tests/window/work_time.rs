use std::fs;
use std::path::Path;
use std::time::Duration;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestEventExt;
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

    fn work(&mut self, seconds: u64) {
        for _ in 0..seconds {
            self.move_mouse();
            self.pass(1);
        }
    }

    fn elapsed(&mut self) -> u128 {
        let seat = self.log.seat();
        self.cx.read(|cx| seat.read(cx).elapsed(cx)).as_millis()
    }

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
fn time_is_saved_at_the_right_moments(cx: &mut TestAppContext) {
    let place = Place::new();
    let a = place.known_folder("a", 2);
    let b = place.known_folder("b", 2);
    place.fill_trash(&b, &["old"]);
    let trash = b.join(".deleted");
    place.remember_mode(&trash, ALWAYS);
    let mut screen = Screen::start(&place, cx);
    screen.open(&a);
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
