//! Packing the open folder into a zip file.

use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use gpui_kit::TestAppContext;
use zip::ZipArchive;

use crate::common::{ALWAYS, Place, Screen, hold, own_label};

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
