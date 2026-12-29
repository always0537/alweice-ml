//! What the dialogs share.

use std::rc::Rc;

use gpui_kit::component::WindowExt;
use gpui_kit::{App, ClickEvent, Context, Window};

use super::MainView;

pub type Act = Rc<dyn Fn(&mut Window, &mut App)>;

pub fn on_click(act: &Act) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let act = act.clone();
    move |_, window, cx| act(window, cx)
}

impl MainView {
    /// Letting the dialog close itself leaves nothing focused for a moment, and
    /// keys pressed then would be lost.
    pub(super) fn close_dialog(&self, window: &mut Window, cx: &mut App) {
        window.close_dialog(cx);
        self.focus.focus(window, cx);
    }

    pub(super) fn dialog_closer(&self, cx: &Context<Self>) -> Act {
        let this = cx.weak_entity();
        Rc::new(move |window, cx| {
            this.update(cx, |this, cx| this.close_dialog(window, cx))
                .ok();
        })
    }
}
