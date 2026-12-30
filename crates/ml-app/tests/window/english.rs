//! Walks through the app in English and looks for texts that are not.

use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;

use gpui_kit::TestAppContext;

use crate::common::{CHARACTERS, PLATES, Place, Screen};

/// The same characters as in `cargo xtask check-texts`.
fn is_chinese(character: char) -> bool {
    matches!(character,
        '\u{3000}'..='\u{303f}'
        | '\u{3100}'..='\u{312f}'
        | '\u{31a0}'..='\u{31bf}'
        | '\u{3400}'..='\u{4dbf}'
        | '\u{4e00}'..='\u{9fff}'
        | '\u{f900}'..='\u{faff}'
        | '\u{ff00}'..='\u{ffef}'
        | '\u{20000}'..='\u{3ffff}')
}

/// `shown` has to be on the screen, or the step did not get anywhere.
#[track_caller]
fn check(screen: &mut Screen, shown: &'static str) {
    assert!(screen.shows(shown), "{shown} is not there");
    let texts = screen.texts();
    assert!(!texts.is_empty());
    for text in texts {
        assert!(!text.contains(is_chinese), "with {shown}: {text}");
    }
}

#[gpui_kit::test]
fn the_english_app_has_no_chinese(cx: &mut TestAppContext) {
    let place = Place::new();
    fs::write(place.settings_file(), r#"{"language": "en"}"#).unwrap();
    // The first image has a box or a choice, and the label of the second one is in
    // the format of another mode.
    let boxes = "0 0.5 0.5 0.4 0.4";
    let folders = [
        ("a", "mode-box", boxes, "01", "labels-filter"),
        ("b", "mode-char", boxes, "01", "labels-filter"),
        ("c", "mode-attr", "01", boxes, "attributes-filter-toggle"),
    ]
    .map(|(name, mode, first, second, filter)| {
        // The first folder lacks what the other modes need.
        let names = if mode == "mode-box" {
            ("class.name", "car\nbus\n")
        } else {
            CHARACTERS
        };
        let mut files = vec![names, ("0.txt", first), ("1.txt", second)];
        if mode == "mode-attr" {
            files.push(PLATES);
        }
        (place.image_folder(name, &files), mode, filter)
    });

    let mut screen = Screen::start(&place, cx);
    check(&mut screen, "main-message");

    screen.click("toolbar-settings");
    for tab in ["settings-general", "settings-about", "settings-shortcuts"] {
        screen.click(tab);
        check(&mut screen, tab);
    }
    screen.click(("shortcut", 1_usize));
    for key in ["ctrl-k", "g"] {
        screen.press(key);
        check(&mut screen, "settings");
    }
    screen.press("up");
    check(&mut screen, "settings-conflict");
    screen.press("escape");
    screen.let_animations_end();

    for (folder, mode, filter) in &folders {
        screen.open(folder);
        check(&mut screen, "mode-picker");
        if *mode == "mode-box" {
            // The other modes cannot be used.
            check(&mut screen, "mode-reason-attr");
            check(&mut screen, "mode-reason-char");
        }
        screen.click(*mode);
        screen.click("mode-confirm");
        check(&mut screen, "canvas-picture");
        check(&mut screen, "notice-labels");
        // It covers the panel.
        screen.close_notice("notice-labels");
        screen.click(*filter);
        check(&mut screen, filter);
        // Closes the list of classes, or the panel.
        screen.press(if *mode == "mode-attr" { "f" } else { "escape" });
        screen.press("right");
        check(&mut screen, "locked-reason");
        screen.click("locked-start-over");
        check(&mut screen, "locked");
        screen.click("locked-cancel");
        screen.press("left");

        let total = if *mode == "mode-attr" {
            "attributes-total"
        } else {
            screen.click("labels-clear");
            check(&mut screen, "clear");
            screen.click("clear-cancel");
            screen.click("labels-class-settings");
            check(&mut screen, "class-settings");
            screen.click("class-settings-cancel");
            screen.click("labels-class");
            check(&mut screen, "class-picker");
            screen.press("escape");
            "labels-total"
        };
        screen.click(total);
        check(&mut screen, "statistics");
        screen.press("escape");
        screen.let_animations_end();
    }

    let (folder, ..) = &folders[2];
    screen.click("toolbar-delete");
    check(&mut screen, "delete-image");
    // The file is held, so it cannot be moved the first time.
    const FILE_SHARE_READ: u32 = 1;
    let held = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(folder.join("0.bmp"))
        .unwrap();
    screen.click("delete-image-confirm");
    check(&mut screen, "notice-move");
    drop(held);
    // It covers the button on the canvas.
    screen.close_notice("notice-move");
    screen.press("delete");
    assert!(folder.join(".deleted").join("0.bmp").exists());

    screen.click("toolbar-trash");
    check(&mut screen, "canvas-restore");
    fs::write(folder.join("0.txt"), "10").unwrap();
    screen.click("canvas-restore");
    check(&mut screen, "notice-move");
    fs::remove_file(folder.join("0.txt")).unwrap();
    screen.close_notice("notice-move");
    screen.click("canvas-restore");
    check(&mut screen, "main-message");
    screen.click("toolbar-trash");
    screen.close();
}
