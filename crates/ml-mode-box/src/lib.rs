//! The mode that draws boxes around objects and gives each a class.

#[cfg(test)]
mod tests;

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{AnyView, App, Context, Keystroke, TestSupportExt, Window, div};
use ml_label::is_yolo;
use ml_session::{Fit, Mode, ModeId};
use ml_ui::{Desk, Mark, ModeView, Tool, Work};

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
    fn start(&self, _: Desk, _: &mut Window, cx: &mut App) -> Rc<dyn Work> {
        Rc::new(BoxWork {
            panel: cx.new(|_| Panel).into(),
        })
    }
}

struct BoxWork {
    panel: AnyView,
}

impl Work for BoxWork {
    fn show(&self, _: usize, _: &mut Window, _: &mut App) {}

    fn see(&self, _: Range<usize>, _: &mut App) {}

    fn right_panel(&self) -> AnyView {
        self.panel.clone()
    }

    fn toolbar(&self) -> Option<AnyView> {
        None
    }

    fn tool(&self) -> Option<Rc<dyn Tool>> {
        None
    }

    fn mark(&self, _: usize, _: &App) -> Mark {
        Mark::default()
    }

    fn key(&self, _: &Keystroke, _: &mut Window, _: &mut App) -> bool {
        false
    }
}

struct Panel;

impl Render for Panel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("box-panel")
            .aria_label(NOT_READY)
            .p_3()
            .text_sm()
            .child(NOT_READY)
            .test_support()
    }
}
