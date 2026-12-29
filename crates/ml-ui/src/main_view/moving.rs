//! Going to another image of the open folder.

#[cfg(test)]
mod tests;

use std::rc::Rc;

use gpui_kit::component::WindowExt;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Focusable, TestSupportExt, Window, div};
use ml_session::Session;

use super::MainView;
use crate::dialog::{Act, Buttons};
use crate::texts;

impl MainView {
    /// `go` is one of the functions of the session that move.
    pub(super) fn go(
        &mut self,
        go: impl FnOnce(&mut Session) -> bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if go(&mut self.session) {
            self.show_current(cx);
            self.show_in_work(window, cx);
        }
    }

    pub(super) fn ask_for_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let total = self
            .session
            .folder()
            .map_or(0, |folder| folder.images.len());
        if total == 0 {
            return;
        }
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder(texts::image_numbers(total)));
        let confirm: Act = Rc::new({
            let input = input.clone();
            let this = cx.weak_entity();
            move |window, cx| {
                let Some(index) = image_index(&input.read(cx).value(), total) else {
                    return;
                };
                this.update(cx, |this, cx| {
                    this.close_dialog(window, cx);
                    this.go(|session| session.go_to(index), window, cx);
                })
                .ok();
            }
        });
        let buttons = Buttons {
            cancel_id: "goto-cancel",
            cancel_label: texts::CANCEL,
            cancel: self.dialog_closer(cx),
            escape: self.dialog_closer(cx),
            confirm_id: "goto-confirm",
            confirm_label: texts::GO_TO,
            confirm,
        };
        let focus = input.focus_handle(cx);
        window.open_dialog(cx, move |dialog, _, cx| {
            let can_confirm = image_index(&input.read(cx).value(), total).is_some();
            let body = div()
                .id("goto")
                .flex()
                .items_center()
                .gap_2()
                .child(Input::new(&input).id("goto-input").aria_label(texts::GO_TO))
                .child(div().flex_none().child(texts::out_of(total)))
                .test_support();
            buttons.add_to(dialog.title(texts::GO_TO).child(body), can_confirm)
        });
        focus.focus(window, cx);
    }
}

/// `None` unless `text` is the number of an image, counted from 1.
fn image_index(text: &str, total: usize) -> Option<usize> {
    let number: usize = text.trim().parse().ok()?;
    (1..=total).contains(&number).then(|| number - 1)
}
