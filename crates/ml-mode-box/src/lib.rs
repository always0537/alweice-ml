//! The mode that draws boxes around objects and gives each a class.

#[cfg(test)]
mod tests;

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, TestSupportExt, Window, div};
use ml_label::is_yolo;
use ml_session::{Fit, Mode, ModeId};
use ml_ui::ModeView;

const NOT_READY: &str = "這個模式的標記功能還沒完成";

pub struct BoxMode;

impl Mode for BoxMode {
    fn id(&self) -> ModeId {
        "box"
    }

    fn name(&self) -> &str {
        "物件框"
    }

    fn description(&self) -> &str {
        "框出圖片裡的物件並選擇類別"
    }

    /// Every folder fits, so there is always a mode to suggest.
    fn fit(&self, _: &dyn Fn(&str) -> Option<String>) -> Fit {
        Fit::Fits("任何資料夾都可以用".to_string())
    }

    fn label_fits(&self, text: &str) -> bool {
        is_yolo(text)
    }
}

impl ModeView for BoxMode {
    fn right_panel(&self, _: &mut Window, _: &mut App) -> AnyElement {
        div()
            .id("box-panel")
            .aria_label(NOT_READY)
            .p_3()
            .text_sm()
            .child(NOT_READY)
            .test_support()
            .into_any_element()
    }
}
