use std::rc::Rc;

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{App, SharedString, TestSupportExt, Window, div};

use crate::dialog::{Act, Buttons, ask, closer};
use crate::texts;

/// Tells why an image cannot be edited, in the panel of any mode.
#[derive(IntoElement)]
pub struct LockedPanel {
    reason: SharedString,
    start_over: Option<Act>,
}

impl LockedPanel {
    pub fn new(reason: SharedString) -> Self {
        Self {
            reason,
            start_over: None,
        }
    }

    /// Offers to replace the label with an empty one, for a file in the format of
    /// another mode. `start_over` is called once the user has confirmed it, and
    /// must not write the file before the first edit: the user is told so.
    pub fn on_start_over(mut self, start_over: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.start_over = Some(Rc::new(start_over));
        self
    }
}

impl RenderOnce for LockedPanel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_2()
            .px_3()
            .py_1()
            .text_sm()
            .child(
                div()
                    .id("locked-reason")
                    .aria_label(self.reason.clone())
                    .text_color(cx.theme().muted_foreground)
                    .child(self.reason)
                    .test_support(),
            )
            .children(self.start_over.map(|start_over| {
                Button::new("locked-start-over")
                    .small()
                    .label(texts::start_over())
                    .on_click(move |_, window, cx| confirm(&start_over, window, cx))
            }))
    }
}

fn confirm(start_over: &Act, window: &mut Window, cx: &mut App) {
    let close = closer(window, cx);
    let confirm: Act = Rc::new({
        let (start_over, close) = (start_over.clone(), close.clone());
        move |window, cx| {
            close(window, cx);
            start_over(window, cx);
        }
    });
    let buttons = Buttons {
        cancel_id: "locked-cancel",
        cancel_label: texts::cancel(),
        cancel: close.clone(),
        escape: close,
        confirm_id: "locked-confirm",
        confirm_label: texts::start_over(),
        confirm,
    };
    ask(
        "locked",
        texts::start_over(),
        texts::start_over_warning(),
        buttons,
        window,
        cx,
    );
}
