//! What the dialogs share.

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dialog::{Dialog, DialogFooter};
use gpui_kit::component::{Disableable, WindowExt};
use gpui_kit::prelude::*;
use gpui_kit::{App, ClickEvent, Context, Window};

use super::MainView;

pub type Act = Rc<dyn Fn(&mut Window, &mut App)>;

/// The buttons of a dialog. Enter presses the one that confirms.
pub struct Buttons {
    pub cancel_id: &'static str,
    pub cancel_label: &'static str,
    pub cancel: Act,
    /// What Esc does. Has to close the dialog.
    pub escape: Act,
    pub confirm_id: &'static str,
    pub confirm_label: &'static str,
    /// Has to close the dialog, or do nothing when it cannot confirm.
    pub confirm: Act,
}

impl Buttons {
    pub fn add_to(&self, dialog: Dialog, can_confirm: bool) -> Dialog {
        let (enter, escape) = (self.confirm.clone(), self.escape.clone());
        dialog
            .close_button(false)
            .overlay_closable(false)
            .footer(
                DialogFooter::new()
                    .child(
                        Button::new(self.cancel_id)
                            .label(self.cancel_label)
                            .on_click(on_click(&self.cancel)),
                    )
                    .child(
                        Button::new(self.confirm_id)
                            .primary()
                            .label(self.confirm_label)
                            .disabled(!can_confirm)
                            .on_click(on_click(&self.confirm)),
                    ),
            )
            // `false`, because both close the dialog themselves.
            .on_ok(move |_, window, cx| {
                enter(window, cx);
                false
            })
            .on_cancel(move |_, window, cx| {
                escape(window, cx);
                false
            })
    }
}

fn on_click(act: &Act) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let act = act.clone();
    move |_, window, cx| act(window, cx)
}

impl MainView {
    /// Letting the dialog close itself leaves nothing focused for a moment, and
    /// keys pressed then would be lost.
    pub(super) fn close_dialog(&self, window: &mut Window, cx: &mut App) {
        window.close_dialog(cx);
        // The dialog below has the focus back already.
        if !window.has_active_dialog(cx) {
            self.focus.focus(window, cx);
        }
    }

    pub(super) fn dialog_closer(&self, cx: &Context<Self>) -> Act {
        let this = cx.weak_entity();
        Rc::new(move |window, cx| {
            this.update(cx, |this, cx| this.close_dialog(window, cx))
                .ok();
        })
    }
}
