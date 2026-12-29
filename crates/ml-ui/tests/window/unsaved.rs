//! What the user is told when files cannot be saved.

use std::fs::{self, File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::thread;

use gpui_kit::test::{TestEventExt, TestQueryExt};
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
