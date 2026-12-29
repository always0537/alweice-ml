use gpui_kit::prelude::*;
use gpui_kit::{Context, TestSupportExt, Window, div};

use crate::texts;

pub struct Panel;

impl Render for Panel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("labels-panel")
            .aria_label(texts::NO_LIST_YET)
            .p_3()
            .text_sm()
            .child(texts::NO_LIST_YET)
            .test_support()
    }
}
