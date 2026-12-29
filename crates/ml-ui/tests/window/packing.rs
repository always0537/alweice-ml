//! Packing the open folder into a zip file.

use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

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

/// The names of the files next to the folders of images.
fn files_in(place: &Place) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(place.path(""))
        .unwrap()
        .map(|entry| entry.unwrap())
        .filter(|entry| entry.file_type().unwrap().is_file())
        .map(|entry| entry.file_name().into_string().unwrap())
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
    let zip = place.path("b.zip");
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    for has_old_zip in [false, true] {
        if has_old_zip {
            fs::write(&zip, OLD_ZIP).unwrap();
        }
        let files = files_in(&place);
        start_packing(&mut screen, &zip);
        screen.click_without_waiting("pack-cancel");
        assert!(screen.is_disabled("pack-cancel"));
        screen.cx.run_until_parked();
        screen.assert_label("notice-pack", "已取消打包");
        assert!(screen.shows("toolbar-pack"));
        assert_eq!(files_in(&place), files);
        assert_eq!(
            fs::read(&zip).ok().as_deref(),
            has_old_zip.then_some(OLD_ZIP)
        );
    }
}
