//! The mode that picks attributes for a whole image.

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the panel that draws the colors comes next")
)]
mod color;
#[cfg(test)]
mod tests;

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{AnyView, App, Context, Keystroke, TestSupportExt, Window, div};
use ml_label::{is_bit_string, parse_plates};
use ml_session::{Fit, Mode, ModeId};
use ml_ui::{Desk, Mark, ModeView, Tool, Work};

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
    fn start(&self, _: Desk, _: &mut Window, cx: &mut App) -> Rc<dyn Work> {
        Rc::new(AttrWork {
            panel: cx.new(|_| Panel).into(),
        })
    }
}

struct AttrWork {
    panel: AnyView,
}

impl Work for AttrWork {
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
            .id("attr-panel")
            .aria_label(NOT_READY)
            .p_3()
            .text_sm()
            .child(NOT_READY)
            .test_support()
    }
}
