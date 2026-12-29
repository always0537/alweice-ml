//! Packing the open folder into a zip file.

use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use gpui_kit::TestAppContext;
use zip::ZipArchive;

use crate::common::{ALWAYS, Place, Screen, hold, lines, own_label, text};

const OLD_ZIP: &[u8] = b"the old zip";

/// Answers the system dialog, without waiting for what comes then. `None` cancels it.
fn choose_zip(screen: &mut Screen, zip: Option<&Path>) {
    screen.click("toolbar-pack");
    let zip = zip.map(Path::to_path_buf);
    screen.cx.simulate_new_path_selection(|_| zip);
}

fn pack_to(screen: &mut Screen, zip: &Path) {
    choose_zip(screen, Some(zip));
    screen.cx.run_until_parked();
}

fn open_zip(zip: &Path) -> ZipArchive<File> {
    ZipArchive::new(File::open(zip).unwrap()).unwrap()
}

/// Other programs cannot even read the file as long as the result exists.
fn lock(file: &Path) -> File {
    OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(file)
        .unwrap()
}

#[gpui_kit::test]
fn a_folder_is_packed(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 3);
    let zip = place.path("b.zip");
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    choose_zip(&mut screen, None);
    screen.cx.run_until_parked();
    assert!(!screen.shows("notice-pack"));

    screen.click("toolbar-pack");
    let mut asked_in = None;
    screen.cx.simulate_new_path_selection(|directory| {
        asked_in = Some(directory.to_path_buf());
        Some(zip.clone())
    });
    screen.cx.run_until_parked();
    assert_eq!(asked_in.as_deref(), folder.parent());
    assert!(!screen.shows("pack-replace"));
    assert_eq!(open_zip(&zip).len(), 6);
    screen.assert_label("notice-pack", "已打包 6 個檔案");
    assert!(!screen.is_disabled("toolbar-pack"));
}

#[gpui_kit::test]
fn an_existing_zip_is_not_replaced_silently(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 1);
    let zip = place.path("b.zip");
    fs::write(&zip, OLD_ZIP).unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    pack_to(&mut screen, &place.path("b"));
    screen.assert_label("pack-replace", "「b.zip」已經存在，要取代它嗎？");
    screen.click("pack-replace-cancel");
    screen.let_animations_end();
    assert!(!screen.shows("pack-replace"));
    assert!(!screen.shows("notice-pack"));
    assert_eq!(fs::read(&zip).unwrap(), OLD_ZIP);

    pack_to(&mut screen, &place.path("b"));
    screen.click("pack-replace-confirm");
    screen.let_animations_end();
    assert!(!screen.shows("pack-replace"));
    assert_eq!(open_zip(&zip).len(), 1);
}

#[gpui_kit::test]
fn the_last_edit_is_packed(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 1);
    let zip = place.path("b.zip");
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    screen.press_without_waiting("x");
    pack_to(&mut screen, &zip);
    let mut label = String::new();
    let mut archive = open_zip(&zip);
    let mut file = archive.by_name("000.txt").unwrap();
    file.read_to_string(&mut label).unwrap();
    assert_eq!(label, format!("{}\nedited", own_label(0)));
}

#[gpui_kit::test]
fn unsaved_labels_stop_the_packing(cx: &mut TestAppContext) {
    let place = Place::new();
    let a = place.labeled_folder("a", 2);
    let b = place.labeled_folder("b", 1);
    let zip = place.path("c.zip");
    let _held = hold(&a.join("001.txt"));
    let mut screen = Screen::start(&place, cx);
    screen.open(&a);
    screen.press("right");
    screen.press("x");

    pack_to(&mut screen, &zip);
    let expected = "這些檔案沒有存成功，所以沒有打包：\n001.txt";
    screen.assert_label("notice-pack", expected);
    assert!(!zip.exists());
    assert!(!screen.is_disabled("toolbar-pack"));

    // The files of another folder do not matter.
    screen.open(&b);
    screen.assert_label("notice-pack", expected);
    pack_to(&mut screen, &zip);
    screen.assert_label("notice-pack", "已打包 2 個檔案");
    assert_eq!(open_zip(&zip).len(), 2);
}

#[gpui_kit::test]
fn a_failed_zip_says_why(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 2);
    let zip = place.path("b.zip");
    fs::write(&zip, OLD_ZIP).unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    let locked = folder.join("001.bmp");
    let _lock = lock(&locked);
    let reason = File::open(&locked).unwrap_err();
    // The system asked about this name.
    pack_to(&mut screen, &zip);
    screen.assert_label("notice-pack", &format!("打包失敗：001.bmp\n{reason}"));
    assert_eq!(fs::read(&zip).unwrap(), OLD_ZIP);
}

#[gpui_kit::test]
fn packing_needs_a_folder(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 1);
    let empty = place.image_folder("empty", 0);
    place.fill_trash(&folder, &["old"]);
    let trash = folder.join(".deleted");
    place.remember_mode(&trash, ALWAYS);
    let mut screen = Screen::start(&place, cx);
    assert!(!screen.shows("toolbar-pack"));

    screen.open(&folder);
    assert!(screen.shows("toolbar-pack"));
    screen.click("toolbar-trash");
    assert!(!screen.shows("toolbar-pack"));
    screen.open(&trash);
    screen.assert_label("canvas-picture", "old.bmp");
    assert!(!screen.shows("toolbar-pack"));

    screen.open(&empty);
    assert!(screen.shows("toolbar-pack"));
}

fn wait_for_label(screen: &mut Screen, id: &'static str, label: &str) {
    while screen.label(id).as_deref() != Some(label) {
        assert!(screen.cx.executor().tick(), "{id} never said {label}");
    }
}

/// Starts packing and stops right before the first file is looked for.
fn start_packing(screen: &mut Screen, zip: &Path) {
    choose_zip(screen, Some(zip));
    wait_for_label(screen, "pack-progress", "正在存檔…");
    assert!(!screen.shows("pack-cancel"));
    wait_for_label(screen, "pack-progress", "打包中…");
}

/// A folder of its own for the zip. The app saves its state next to the folders of
/// images at any time, and that also makes a temporary file.
fn zip_folder(place: &Place) -> PathBuf {
    let folder = place.path("out");
    fs::create_dir(&folder).unwrap();
    folder
}

fn files_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[gpui_kit::test]
fn the_user_can_go_on_while_packing(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 3);
    let zip = place.path("b.zip");
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    start_packing(&mut screen, &zip);
    assert!(!screen.shows("toolbar-pack"));
    assert!(!screen.is_disabled("pack-cancel"));
    screen.press_without_waiting("right");
    screen.press_without_waiting("x");
    screen.assert_label("toolbar-position", "2 / 3");
    let edited = format!("{}\nedited", own_label(1));
    assert_eq!(screen.labels()[1], lines(&edited));
    screen.assert_label("pack-progress", "打包中…");

    screen.cx.run_until_parked();
    screen.assert_label("notice-pack", "已打包 6 個檔案");
    assert!(!screen.shows("pack-progress"));
    assert!(screen.shows("toolbar-pack"));
    screen.close();
    assert_eq!(text(folder.join("001.txt")), Some(edited));
}

#[gpui_kit::test]
fn packing_can_be_cancelled(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    let out = zip_folder(&place);
    let zip = out.join("b.zip");
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    for has_old_zip in [false, true] {
        if has_old_zip {
            fs::write(&zip, OLD_ZIP).unwrap();
        }
        let files = files_in(&out);
        start_packing(&mut screen, &zip);
        screen.click_without_waiting("pack-cancel");
        assert!(screen.is_disabled("pack-cancel"));
        screen.cx.run_until_parked();
        screen.assert_label("notice-pack", "已取消打包");
        assert!(screen.shows("toolbar-pack"));
        assert_eq!(files_in(&out), files);
        assert_eq!(
            fs::read(&zip).ok().as_deref(),
            has_old_zip.then_some(OLD_ZIP)
        );
    }
}

const CLOSE_WARNING: &str = "現在關閉會取消打包，不會留下沒做完的檔案。";

#[gpui_kit::test]
fn closing_asks_about_the_packing(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    let zip = place.path("b.zip");
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    start_packing(&mut screen, &zip);
    for by_key in [true, false] {
        for _ in 0..2 {
            assert!(!screen.try_to_close());
            screen.assert_label("pack-close", CLOSE_WARNING);
        }
        if by_key {
            screen.press_without_waiting("escape");
        } else {
            screen.click_without_waiting("pack-close-continue");
        }
        assert!(!screen.shows("pack-close"), "there was a second dialog");
    }
    assert!(!screen.is_disabled("pack-cancel"));
    // The window has the focus again.
    screen.press_without_waiting("right");
    screen.assert_label("toolbar-position", "2 / 3");

    // The packing ends before the user answers.
    assert!(!screen.try_to_close());
    screen.cx.run_until_parked();
    assert!(!screen.shows("pack-close"));
    assert!(!screen.is_gone());
    screen.assert_label("notice-pack", "已打包 3 個檔案");
    assert_eq!(open_zip(&zip).len(), 3);
    screen.press("right");
    screen.assert_label("toolbar-position", "3 / 3");
    screen.close();
}

/// Decides to close, tries it once more and lets the packing stop.
fn cancel_and_close(screen: &mut Screen) {
    assert!(!screen.try_to_close());
    screen.click_without_waiting("pack-close-cancel");
    assert!(!screen.shows("pack-close"));
    assert!(!screen.try_to_close());
    assert!(!screen.shows("pack-close"));
    assert!(!screen.is_gone());
    screen.cx.run_until_parked();
}

#[gpui_kit::test]
fn closing_can_cancel_the_packing(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    let out = zip_folder(&place);

    start_packing(&mut screen, &out.join("b.zip"));
    cancel_and_close(&mut screen);
    assert!(screen.is_gone());
    assert!(files_in(&out).is_empty());
}

#[gpui_kit::test]
fn closing_can_cancel_before_the_packing(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    let out = zip_folder(&place);

    choose_zip(&mut screen, Some(&out.join("b.zip")));
    wait_for_label(&mut screen, "pack-progress", "正在存檔…");
    cancel_and_close(&mut screen);
    assert!(screen.is_gone());
    assert!(files_in(&out).is_empty());
}

#[gpui_kit::test]
fn failed_saves_are_asked_about_after_the_packing(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 3);
    let zip = place.path("b.zip");
    let _held = hold(&folder.join("000.txt"));
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    start_packing(&mut screen, &zip);
    // Too late to stop the packing.
    screen.press_without_waiting("x");
    cancel_and_close(&mut screen);
    assert!(!screen.is_gone());
    screen.assert_label("unsaved", "000.txt");
    screen.assert_label("notice-pack", "已取消打包");
    assert!(!zip.exists());
}
