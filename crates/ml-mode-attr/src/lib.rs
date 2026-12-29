//! The mode that picks attributes for a whole image.

#[cfg(test)]
mod tests;

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, TestSupportExt, Window, div};
use ml_label::{is_bit_string, parse_plates};
use ml_session::{Fit, Mode, ModeId};
use ml_ui::ModeView;

const PLATES_FILE: &str = "plate.names";
const NOT_READY: &str = "這個模式的標記功能還沒完成";

pub struct AttrMode;

impl Mode for AttrMode {
    fn id(&self) -> ModeId {
        "attr"
    }

    fn name(&self) -> &str {
        "圖片屬性"
    }

    fn description(&self) -> &str {
        "替整張圖片選擇屬性"
    }

    fn fit(&self, root_file: &dyn Fn(&str) -> Option<String>) -> Fit {
        let Some(text) = root_file(PLATES_FILE) else {
            return Fit::Missing(format!("找不到 {PLATES_FILE}"));
        };
        match parse_plates(&text) {
            Ok(_) => Fit::Fits(format!("找到 {PLATES_FILE}")),
            Err(error) => Fit::Missing(format!("{PLATES_FILE} 第 {} 行的格式不對", error.line)),
        }
    }

    fn label_fits(&self, text: &str) -> bool {
        is_bit_string(text)
    }
}

impl ModeView for AttrMode {
    fn right_panel(&self, _: &mut Window, _: &mut App) -> AnyElement {
        div()
            .id("attr-panel")
            .aria_label(NOT_READY)
            .p_3()
            .text_sm()
            .child(NOT_READY)
            .test_support()
            .into_any_element()
    }
}
