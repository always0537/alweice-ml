//! Going to another image of the open folder.

#[cfg(test)]
mod tests;

use std::rc::Rc;

use gpui_kit::component::WindowExt;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Focusable, TestSupportExt, Window, div};
use ml_files::ImageFile;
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
        self.change_session(
            |session| {
                go(session);
            },
            window,
            cx,
        );
    }

    /// Shows what is different after the change.
    pub(super) fn change_session(
        &mut self,
        change: impl FnOnce(&mut Session),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.current();
        change(&mut self.session);
        self.show_current(cx);
        if self.current() != before {
            self.show_in_work(window, cx);
        }
    }

    pub(super) fn current_file(&self) -> Option<&ImageFile> {
        let folder = self.session.folder()?;
        folder.images.get(folder.index?)
    }

    /// Which time the folder was opened, and the index of the current image.
    pub(super) fn current(&self) -> Option<(u64, usize)> {
        let folder = self.session.folder()?;
        Some((folder.opened, folder.index?))
    }

    pub(super) fn ask_for_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let total = self.session.folder().map_or(0, |folder| folder.shown.len());
        if total == 0 {
            return;
        }
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder(texts::image_numbers(total)));
        let confirm: Act = Rc::new({
            let input = input.clone();
            let this = cx.weak_entity();
            move |window, cx| {
                let Some(row) = image_row(&input.read(cx).value(), total) else {
                    return;
                };
                this.update(cx, |this, cx| {
                    this.close_dialog(window, cx);
                    this.go(|session| session.go_to_place(row + 1), window, cx);
                })
                .ok();
            }
        });
        let buttons = Buttons {
            cancel_id: "goto-cancel",
            cancel_label: texts::cancel(),
            cancel: self.dialog_closer(cx),
            escape: self.dialog_closer(cx),
            confirm_id: "goto-confirm",
            confirm_label: texts::go_to(),
            confirm,
        };
        let focus = input.focus_handle(cx);
        window.open_dialog(cx, move |dialog, _, cx| {
            let can_confirm = image_row(&input.read(cx).value(), total).is_some();
            let body = div()
                .id("goto")
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Input::new(&input)
                        .id("goto-input")
                        .aria_label(texts::go_to()),
                )
                .child(div().flex_none().child(texts::out_of(total)))
                .test_support();
            buttons.add_to(dialog.title(texts::go_to()).child(body), can_confirm)
        });
        focus.focus(window, cx);
    }
}

/// Which of the listed images `text` means, which counts from 1. `None` when there
/// is no such image.
fn image_row(text: &str, total: usize) -> Option<usize> {
    let number: usize = text.trim().parse().ok()?;
    (1..=total).contains(&number).then(|| number - 1)
}
