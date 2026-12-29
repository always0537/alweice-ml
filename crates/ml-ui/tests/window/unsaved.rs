//! What the user is told when files cannot be saved.

use std::fs::{self, File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::thread;

use gpui_kit::test::{TestEventExt, TestQueryExt, TestWindowExt};
use gpui_kit::{MouseButton, TestAppContext};

use crate::common::{MODE_FILE, Place, Screen};

/// Other programs can only read the file as long as the result exists.
fn hold(file: &Path) -> File {
    const FILE_SHARE_READ: u32 = 1;
    OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(file)
        .unwrap()
}

/// Writes happen on a real thread, so waiting for the window is not enough.
fn wait_until(screen: &mut Screen, condition: impl Fn(&mut Screen) -> bool) {
    screen.cx.run_until_parked();
    while !condition(screen) {
        thread::yield_now();
        screen.cx.run_until_parked();
    }
}

fn notice(files: &str) -> String {
    format!("這些檔案沒有存成功：\n{files}")
}

fn wait_for_notice(screen: &mut Screen, files: &str) {
    let expected = notice(files);
    wait_until(screen, |screen| {
        screen.label("notice-save").as_deref() == Some(&expected)
    });
}

/// Like `known_folder`, with a label file for each image.
fn labeled_folder(place: &Place, name: &str, count: usize) -> PathBuf {
    let folder = place.known_folder(name, count);
    for index in 0..count {
        fs::write(folder.join(format!("{index:03}.txt")), "always").unwrap();
    }
    folder
}

#[gpui_kit::test]
fn failed_saves_stay_on_the_screen(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = labeled_folder(&place, "a", 2);
    let _held = ["000.txt", "001.txt"].map(|name| hold(&folder.join(name)));
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    screen.press("right");
    screen.press("x");
    wait_for_notice(&mut screen, "001.txt");
    screen.press("left");
    screen.press("x");
    wait_for_notice(&mut screen, "001.txt\n000.txt");

    screen.let_animations_end();
    screen.assert_label("notice-save", &notice("001.txt\n000.txt"));
    let count = screen.frame(|window, _| {
        window
            .elements()
            .iter()
            .filter(|element| {
                let label = element.label();
                label.is_some_and(|label| label.starts_with(&notice("")))
            })
            .count()
    });
    assert_eq!(count, 1);
}

#[gpui_kit::test]
fn the_notice_goes_away_once_saved(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = labeled_folder(&place, "a", 1);
    let label = folder.join("000.txt");
    let held = hold(&label);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("x");
    wait_for_notice(&mut screen, "000.txt");

    drop(held);
    screen.press("x");
    wait_until(&mut screen, |screen| {
        screen.let_animations_end();
        !screen.shows("notice-save")
    });
    screen.close();
    assert_eq!(fs::read_to_string(label).unwrap(), "always\nedited\nedited");
}

#[gpui_kit::test]
fn the_notice_survives_another_folder(cx: &mut TestAppContext) {
    let place = Place::new();
    let a = labeled_folder(&place, "a", 1);
    let b = labeled_folder(&place, "b", 1);
    fs::write(b.join(MODE_FILE), "").unwrap();
    let _held = [&a, &b].map(|folder| hold(&folder.join("000.txt")));
    let mut screen = Screen::start(&place, cx);
    screen.open(&a);
    screen.press("x");
    wait_for_notice(&mut screen, "000.txt");

    screen.open(&b);
    screen.press("x");
    let from_b = format!("{}\n000.txt", a.join("000.txt").display());
    wait_for_notice(&mut screen, &from_b);

    screen.click("toolbar-mode");
    screen.click("mode-needs-file");
    screen.click("mode-confirm");
    screen.let_animations_end();
    screen.assert_label("notice-save", &notice(&from_b));

    screen.open(&a);
    let from_a = format!("000.txt\n{}", b.join("000.txt").display());
    screen.assert_label("notice-save", &notice(&from_a));
}

#[gpui_kit::test]
fn the_notice_cannot_be_closed(cx: &mut TestAppContext) {
    let place = Place::new();
    let gone = place.path("gone");
    let folder = labeled_folder(&place, "a", 1);
    let _held = hold(&folder.join("000.txt"));
    let mut screen = Screen::start(&place, cx);

    /// Tries both ways to close a notice. Returns whether it has a button.
    fn try_to_close(screen: &mut Screen, id: &'static str) -> bool {
        screen.let_animations_end();
        let center = screen.bounds(id).center();
        screen.frame(|window, cx| window.pointer_move(center, None, cx));
        let has_button = screen.shows("close");
        screen.frame(|window, cx| {
            window.pointer_down(center, MouseButton::Middle, cx);
            window.pointer_up(center, MouseButton::Middle, cx);
        });
        screen.let_animations_end();
        has_button
    }

    // Shows that the same steps close another notice.
    screen.choose(&gone);
    screen.cx.run_until_parked();
    assert!(try_to_close(&mut screen, "notice-folder"));
    assert!(!screen.shows("notice-folder"));

    screen.open(&folder);
    screen.press("x");
    wait_for_notice(&mut screen, "000.txt");
    assert!(!try_to_close(&mut screen, "notice-save"));
    screen.assert_label("notice-save", &notice("000.txt"));
}

#[gpui_kit::test]
fn a_position_that_fails_is_not_mentioned(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 2);
    let settings = folder.join(".labeler.conf");
    fs::write(&settings, "{}").unwrap();
    let mut permissions = fs::metadata(&settings).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&settings, permissions).unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    screen.press("right");
    // Files are written one after the other, so the position was tried before.
    screen.press("x");
    wait_until(&mut screen, |_| folder.join("001.txt").exists());
    assert!(!screen.shows("notice-save"));
    screen.close();
    assert_eq!(fs::read_to_string(&settings).unwrap(), "{}");
}

fn read(folder: &Path, name: &str) -> String {
    fs::read_to_string(folder.join(name)).unwrap()
}

/// Opens the folder, adds a line to the first labels and tries to close the
/// window.
fn edit_and_close<'a>(
    place: &Place,
    folder: &Path,
    count: usize,
    cx: &'a mut TestAppContext,
) -> Screen<'a> {
    let mut screen = Screen::start(place, cx);
    screen.open(folder);
    for _ in 0..count {
        screen.press("x");
        screen.press("right");
    }
    assert!(!screen.try_to_close());
    screen
}

#[gpui_kit::test]
fn closing_asks_about_failed_saves(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = labeled_folder(&place, "a", 2);
    let _held = ["000.txt", "001.txt"].map(|name| hold(&folder.join(name)));
    let mut screen = edit_and_close(&place, &folder, 2, cx);
    screen.assert_label("unsaved", "000.txt\n001.txt");

    assert!(!screen.try_to_close());
    screen.assert_label("unsaved", "000.txt\n001.txt");
    screen.press("escape");
    screen.let_animations_end();
    assert!(!screen.shows("unsaved"), "there was a second dialog");
}

#[gpui_kit::test]
fn retrying_closes_once_everything_is_saved(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = labeled_folder(&place, "a", 2);
    let [first, second] = ["000.txt", "001.txt"].map(|name| hold(&folder.join(name)));
    let mut screen = edit_and_close(&place, &folder, 2, cx);

    // Enter does the same as the button.
    screen.press("enter");
    screen.assert_label("unsaved", "000.txt\n001.txt");

    drop(first);
    screen.click("unsaved-retry");
    screen.assert_label("unsaved", "001.txt");
    assert_eq!(read(&folder, "000.txt"), "always\nedited");
    assert_eq!(read(&folder, "001.txt"), "always");

    drop(second);
    screen.press("enter");
    assert!(screen.is_gone());
    assert_eq!(read(&folder, "001.txt"), "always\nedited");
}

#[gpui_kit::test]
fn giving_up_closes_the_window(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = labeled_folder(&place, "a", 1);
    let _held = hold(&folder.join("000.txt"));
    let mut screen = edit_and_close(&place, &folder, 1, cx);

    screen.click("unsaved-discard");
    assert!(screen.is_gone());
    assert_eq!(read(&folder, "000.txt"), "always");
}

#[gpui_kit::test]
fn escape_goes_back_to_the_app(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = labeled_folder(&place, "a", 2);
    let _held = hold(&folder.join("000.txt"));
    let mut screen = edit_and_close(&place, &folder, 1, cx);

    screen.press("escape");
    assert!(!screen.shows("unsaved"));
    wait_for_notice(&mut screen, "000.txt");
    screen.press("home");
    screen.assert_label("canvas-picture", "000.bmp");

    assert!(!screen.try_to_close());
    screen.assert_label("unsaved", "000.txt");
}

#[gpui_kit::test]
fn escape_goes_back_to_the_dialog_below(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = labeled_folder(&place, "a", 2);
    let _held = hold(&folder.join("000.txt"));
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("x");
    screen.press("ctrl-f");

    assert!(!screen.try_to_close());
    assert!(screen.shows("unsaved"));
    screen.press("escape");
    assert!(!screen.shows("unsaved"));
    screen.frame(|window, cx| window.input("2", cx));
    screen.press("enter");
    assert!(!screen.shows("goto"));
    screen.assert_label("canvas-picture", "001.bmp");
}

#[gpui_kit::test]
fn the_last_edit_is_checked_too(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = labeled_folder(&place, "a", 1);
    let _held = hold(&folder.join("000.txt"));
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    screen.press_without_waiting("x");
    assert!(!screen.try_to_close());
    screen.assert_label("unsaved", "000.txt");
}

#[gpui_kit::test]
fn quitting_writes_what_is_left(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = labeled_folder(&place, "a", 1);
    // Large, so that it is not written before the test looks at it.
    let before = "a".repeat(32 << 20);
    fs::write(folder.join("000.txt"), &before).unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    // Dropping the view writes everything too, but only the handler for quitting
    // does it while something still holds the view.
    let _view = screen.log.main_view();
    screen.press_without_waiting("x");
    screen.cx.quit();
    // Without `assert_eq`, which would print it all.
    assert!(read(&folder, "000.txt") == before + "\nedited");
}
