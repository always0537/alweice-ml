use std::fs;
use std::path::{Path, PathBuf};

use gpui_kit::TestAppContext;
use gpui_kit::test::TestQueryExt;

use crate::common::{MODE_FILE, Place, Screen, hold};

fn notice(files: &str) -> String {
    format!("這些檔案沒有存成功：\n{files}")
}

fn wait_for_notice(screen: &mut Screen, files: &str) {
    let expected = notice(files);
    screen.wait_until(|screen| screen.label("notice-save").as_deref() == Some(&expected));
}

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
    let other = labeled_folder(&place, "b", 1);
    fs::write(other.join(MODE_FILE), "").unwrap();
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
    screen.close_notice("notice-save");
    screen.assert_label("notice-save", &notice("001.txt\n000.txt"));

    screen.open(&other);
    screen.click("toolbar-mode");
    screen.click("mode-needs-file");
    screen.click("mode-confirm");
    screen.let_animations_end();
    let [first, second] = ["001.txt", "000.txt"].map(|name| folder.join(name));
    let from_other = notice(&format!("{}\n{}", first.display(), second.display()));
    screen.assert_label("notice-save", &from_other);
}

fn read(folder: &Path, name: &str) -> String {
    fs::read_to_string(folder.join(name)).unwrap()
}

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
fn retrying_closes_once_everything_is_saved(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = labeled_folder(&place, "a", 2);
    let [first, second] = ["000.txt", "001.txt"].map(|name| hold(&folder.join(name)));
    let mut screen = edit_and_close(&place, &folder, 2, cx);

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

    assert!(!screen.try_to_close());
    screen.press("escape");
    screen.let_animations_end();
    assert!(!screen.shows("unsaved"), "there was a second dialog");
    wait_for_notice(&mut screen, "000.txt");
    screen.press("home");
    screen.assert_label("canvas-picture", "000.bmp");

    assert!(!screen.try_to_close());
    screen.assert_label("unsaved", "000.txt");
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
    let before = "a".repeat(32 << 20);
    fs::write(folder.join("000.txt"), &before).unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    let _view = screen.log.main_view();
    screen.press_without_waiting("x");
    screen.cx.quit();
    assert!(read(&folder, "000.txt") == before + "\nedited");
}
