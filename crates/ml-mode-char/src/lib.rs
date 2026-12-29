//! The mode that draws a box around each character of a license plate.

#[cfg(test)]
mod tests;

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, TestSupportExt, Window, div};
use ml_label::{has_single_character_class, is_yolo, parse_class_names};
use ml_session::{Fit, Mode, ModeId};
use ml_ui::ModeView;

const CLASSES_FILE: &str = "class.name";
const NOT_READY: &str = "這個模式的標記功能還沒完成";

pub struct CharMode;

impl Mode for CharMode {
    fn id(&self) -> ModeId {
        "char"
    }

    fn name(&self) -> &str {
        "車牌字元"
    }

    fn description(&self) -> &str {
        "框出車牌上的每一個字元"
    }

    fn fit(&self, root_file: &dyn Fn(&str) -> Option<String>) -> Fit {
        let Some(text) = root_file(CLASSES_FILE) else {
            return Fit::Missing(format!("找不到 {CLASSES_FILE}"));
        };
        if has_single_character_class(&parse_class_names(&text)) {
            Fit::Fits(format!("{CLASSES_FILE} 裡有單一字元的類別"))
        } else {
            Fit::Missing(format!("{CLASSES_FILE} 裡沒有單一字元的類別"))
        }
    }

    fn label_fits(&self, text: &str) -> bool {
        is_yolo(text)
    }
}

impl ModeView for CharMode {
    fn right_panel(&self, _: &mut Window, _: &mut App) -> AnyElement {
        div()
            .id("char-panel")
            .aria_label(NOT_READY)
            .p_3()
            .text_sm()
            .child(NOT_READY)
            .test_support()
            .into_any_element()
    }
}
