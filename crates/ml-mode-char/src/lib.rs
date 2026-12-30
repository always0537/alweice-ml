//! The mode that draws a box around each character of a license plate.

#[cfg(test)]
mod tests;

use std::rc::Rc;

use gpui_kit::{App, Window};
use ml_box_ui::{BoxWork, COMMANDS, Characters, FIXED_KEYS};
use ml_label::{has_single_character_class, is_yolo, parse_class_names};
use ml_session::{Fit, Mode, ModeId};
use ml_ui::keys::Command;
use ml_ui::{Desk, ModeView, Work, text, text_format};

const CLASSES_FILE: &str = "class.name";

pub struct CharMode;

impl Mode for CharMode {
    fn id(&self) -> ModeId {
        "char"
    }

    fn name(&self) -> &str {
        text("車牌字元", "Plate characters")
    }

    fn description(&self) -> &str {
        text(
            "框出車牌上的每一個字元",
            "Draw a box around each character of a license plate",
        )
    }

    fn fit(&self, root_file: &dyn Fn(&str) -> Option<String>) -> Fit {
        let Some(names) = root_file(CLASSES_FILE) else {
            return Fit::Missing(text_format!(
                "找不到 {CLASSES_FILE}",
                "{CLASSES_FILE} not found"
            ));
        };
        if has_single_character_class(&parse_class_names(&names)) {
            Fit::Fits(text_format!(
                "{CLASSES_FILE} 裡有單一字元的類別",
                "{CLASSES_FILE} has a class with a single character"
            ))
        } else {
            Fit::Missing(text_format!(
                "{CLASSES_FILE} 裡沒有單一字元的類別",
                "{CLASSES_FILE} has no class with a single character"
            ))
        }
    }

    fn label_fits(&self, text: &str) -> bool {
        is_yolo(text)
    }
}

impl ModeView for CharMode {
    fn start(&self, desk: Desk, window: &mut Window, cx: &mut App) -> Rc<dyn Work> {
        BoxWork::start(desk, Characters::Shortcuts, window, cx)
    }

    fn commands(&self) -> &'static [Command] {
        COMMANDS
    }

    fn fixed_keys(&self) -> &'static [&'static str] {
        const KEYS: &[&str] = &[FIXED_KEYS[0], FIXED_KEYS[1], "ctrl-t"];
        KEYS
    }

    fn key_note(&self) -> Option<&'static str> {
        Some(text(
            "打字選類別時，英文字母與數字先當成字元，這裡設的同一個鍵沒有作用。",
            "While typing chooses classes, letters and digits are characters first. The same key set here does nothing.",
        ))
    }
}
