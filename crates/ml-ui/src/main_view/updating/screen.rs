//! How an update looks: in its notice, on the button of the settings and in the
//! settings.

use gpui_kit::component::ActiveTheme;
use gpui_kit::component::button::Button;
use gpui_kit::component::notification::NotificationType;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, SharedString, TestSupportExt, WeakEntity, Window, div, px,
};

use super::Notice;
use crate::main_view::{MainView, notice};
use crate::texts;

impl MainView {
    pub(super) fn show_update_notice(
        &self,
        notice: Option<Notice>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(notice) = notice else {
            notice::clear_update(window, cx);
            return;
        };
        let (type_, closable) = match notice {
            Notice::New => (NotificationType::Info, true),
        };
        let this = cx.weak_entity();
        let content = move |cx: &mut App| notice_content(&this, cx);
        notice::show_update(type_, closable, content, window, cx);
    }

    /// For the button of the settings.
    pub(in crate::main_view) fn settings_text(&self) -> String {
        match self.updating.newer() {
            Some(version) => texts::settings_with_update(version),
            None => texts::settings().to_string(),
        }
    }

    /// A dot in the corner of the button of the settings.
    pub(in crate::main_view) fn settings_badge(
        &self,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement> {
        self.updating.newer().map(|_| {
            div()
                .id("settings-badge")
                .absolute()
                .top(px(1.0))
                .right(px(1.0))
                .size(px(7.0))
                .rounded_full()
                .bg(cx.theme().primary)
                .test_support()
        })
    }
}

/// Empty while a notice disappears that has nothing to say any more.
fn notice_content(this: &WeakEntity<MainView>, cx: &App) -> AnyElement {
    let text = this.upgrade().and_then(|this| {
        let state = &this.read(cx).updating.state;
        state.notice().and_then(|_| state.text())
    });
    div()
        .children(text.map(|text| line("notice-update", text)))
        .into_any_element()
}

/// The part of the settings about updates.
pub fn about(main_view: &Entity<MainView>, cx: &App) -> impl IntoElement + use<> {
    let state = &main_view.read(cx).updating.state;
    let check = state.can_check().then(|| {
        let main_view = main_view.downgrade();
        Button::new("about-check")
            .label(texts::check_for_updates())
            .on_click(move |_, window, cx| {
                main_view
                    .update(cx, |this, cx| this.check_now(window, cx))
                    .ok();
            })
    });
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap_2()
        .children(state.text().map(|text| line("about-update", text)))
        .children(check)
}

fn line(id: &'static str, text: String) -> impl IntoElement {
    let text = SharedString::from(text);
    div()
        .id(id)
        .aria_label(text.clone())
        .text_sm()
        .child(text)
        .test_support()
}
