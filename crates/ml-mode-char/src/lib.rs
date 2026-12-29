//! The mode that draws a box around each character of a license plate.

#[cfg(test)]
mod tests;

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{AnyView, App, Context, Keystroke, TestSupportExt, Window, div};
use ml_label::{has_single_character_class, is_yolo, parse_class_names};
use ml_session::{Fit, Mode, ModeId};
use ml_ui::{Desk, Mark, ModeView, Tool, Work};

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
    fn start(&self, _: Desk, _: &mut Window, cx: &mut App) -> Rc<dyn Work> {
        Rc::new(CharWork {
            panel: cx.new(|_| Panel).into(),
        })
    }
}

struct CharWork {
    panel: AnyView,
}

impl Work for CharWork {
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
            .id("char-panel")
            .aria_label(NOT_READY)
            .p_3()
            .text_sm()
            .child(NOT_READY)
            .test_support()
    }
}
