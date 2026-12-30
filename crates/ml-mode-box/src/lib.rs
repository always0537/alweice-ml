//! The mode that draws boxes around objects and gives each a class.

#[cfg(test)]
mod tests;

use std::rc::Rc;

use gpui_kit::{App, Window};
use ml_box_ui::{BoxWork, COMMANDS, Characters, FIXED_KEYS};
use ml_label::is_yolo;
use ml_session::{Fit, Mode, ModeId};
use ml_ui::keys::Command;
use ml_ui::{Desk, ModeView, Work, text};

pub struct BoxMode;

impl Mode for BoxMode {
    fn id(&self) -> ModeId {
        "box"
    }

    fn name(&self) -> &str {
        text("物件框", "Object boxes")
    }

    fn description(&self) -> &str {
        text(
            "框出圖片裡的物件並選擇類別",
            "Draw boxes around objects and choose their classes",
        )
    }

    /// Every folder fits, so there is always a mode to suggest.
    fn fit(&self, _: &dyn Fn(&str) -> Option<String>) -> Fit {
        Fit::Fits(text("任何資料夾都可以用", "Works with any folder").to_string())
    }

    fn label_fits(&self, text: &str) -> bool {
        is_yolo(text)
    }
}

impl ModeView for BoxMode {
    fn start(&self, desk: Desk, window: &mut Window, cx: &mut App) -> Rc<dyn Work> {
        BoxWork::start(desk, Characters::None, window, cx)
    }

    fn commands(&self) -> &'static [Command] {
        COMMANDS
    }

    fn fixed_keys(&self) -> &'static [&'static str] {
        FIXED_KEYS
    }
}
