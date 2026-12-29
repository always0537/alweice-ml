//! The mode that draws boxes around objects and gives each a class.

#[cfg(test)]
mod tests;

use std::rc::Rc;

use gpui_kit::{App, Window};
use ml_box_ui::{BoxWork, Characters};
use ml_label::is_yolo;
use ml_session::{Fit, Mode, ModeId};
use ml_ui::{Desk, ModeView, Work};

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
    fn start(&self, desk: Desk, window: &mut Window, cx: &mut App) -> Rc<dyn Work> {
        BoxWork::start(desk, Characters::None, window, cx)
    }
}
