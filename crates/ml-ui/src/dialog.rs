use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dialog::{Dialog, DialogFooter, DialogId};
use gpui_kit::component::{Disableable, WindowExt};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, FocusHandle, KeyDownEvent, SharedString, TestSupportExt, Window,
    div,
};

pub type Act = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct Buttons {
    pub cancel_id: &'static str,
    pub cancel_label: &'static str,
    pub cancel: Act,
    pub escape: Act,
    pub confirm_id: &'static str,
    pub confirm_label: &'static str,
    pub confirm: Act,
}

impl Buttons {
    pub fn add_to(&self, dialog: Dialog, can_confirm: bool) -> Dialog {
        self.add_with_note(dialog, can_confirm, None)
    }

    pub fn add_with_note(
        &self,
        dialog: Dialog,
        can_confirm: bool,
        note: Option<AnyElement>,
    ) -> Dialog {
        let (enter, escape) = (self.confirm.clone(), self.escape.clone());
        dialog
            .close_button(false)
            .overlay_closable(false)
            .footer(
                DialogFooter::new()
                    .children(note)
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

pub fn ask(
    id: &'static str,
    title: &'static str,
    text: impl Into<SharedString>,
    buttons: Buttons,
    window: &mut Window,
    cx: &mut App,
) -> DialogId {
    let focus = cx.focus_handle();
    let body_focus = focus.clone();
    let text = text.into();
    let dialog = window.open_dialog(cx, move |dialog, _, _| {
        let body = div()
            .id(id)
            .track_focus(&body_focus)
            .aria_label(text.clone())
            .child(text.clone())
            .test_support();
        buttons.add_to(dialog.title(title).child(body), true)
    });
    // Otherwise the dialog focuses the button that cancels, and Enter would press
    // it.
    focus.focus(window, cx);
    dialog
}

pub fn on_enter(confirm: &Act) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    let confirm = confirm.clone();
    move |event, window, cx| {
        let key = &event.keystroke;
        if key.key == "enter" && !key.modifiers.modified() {
            cx.stop_propagation();
            window.prevent_default();
            confirm(window, cx);
        }
    }
}

pub fn closer(window: &Window, cx: &App) -> Act {
    let focus = window.focused(cx);
    Rc::new(move |window, cx| close(focus.as_ref(), window, cx))
}

/// Letting the dialog close itself leaves nothing focused for a moment, and keys
/// pressed then would be lost.
pub fn close(focus: Option<&FocusHandle>, window: &mut Window, cx: &mut App) {
    window.close_dialog(cx);
    if let Some(focus) = focus.filter(|_| !window.has_active_dialog(cx)) {
        focus.focus(window, cx);
    }
}
