//! How an update looks: in its notice, on the button of the settings and in the
//! settings.

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::notification::NotificationType;
use gpui_kit::component::{ActiveTheme, Disableable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Entity, SharedString, TestSupportExt, WeakEntity, Window,
    div, px,
};

use super::{Notice, Offer};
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
            Notice::Running => (NotificationType::Info, false),
            Notice::Stopped => (NotificationType::Error, true),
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

    /// Covers the whole window, so that nothing below hears of the mouse.
    pub(in crate::main_view) fn update_screen(
        &self,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement> {
        self.updating.is_installing().then(|| {
            div()
                .id("updating")
                .aria_label(texts::installing())
                .occlude()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(cx.theme().background.opacity(0.9))
                .child(texts::installing())
                .test_support()
        })
    }
}

/// Empty while a notice disappears that has nothing to say any more.
fn notice_content(main_view: &WeakEntity<MainView>, cx: &App) -> AnyElement {
    let state = main_view
        .read_with(cx, |this, _| {
            let state = &this.updating.state;
            state.text().zip(state.offer())
        })
        .ok()
        .flatten();
    let Some((text, offer)) = state else {
        return div().into_any_element();
    };
    let button = match offer {
        Offer::Update => Button::new("update-now")
            .primary()
            .label(texts::update_now())
            .on_click(act(main_view, MainView::update_now)),
        Offer::Retry => Button::new("update-now")
            .label(texts::retry())
            .on_click(act(main_view, MainView::update_now)),
        Offer::Cancel => Button::new("update-cancel")
            .label(texts::cancel())
            .on_click(act(main_view, MainView::stop_update)),
    };
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap_2()
        .child(line("notice-update", text))
        .child(button.small())
        .into_any_element()
}

/// The part of the settings about updates. Updating closes them, so it has to wait while
/// `keys_changed`: the user would lose the keys that are not saved.
pub fn about(
    main_view: &Entity<MainView>,
    keys_changed: bool,
    cx: &App,
) -> impl IntoElement + use<> {
    let state = &main_view.read(cx).updating.state;
    let main_view = &main_view.downgrade();
    let check = state.can_check().then(|| {
        Button::new("about-check")
            .label(texts::check_for_updates())
            .on_click(act(main_view, MainView::check_now))
    });
    let update = |label| {
        Button::new("about-update-now")
            .label(label)
            .disabled(keys_changed)
            .on_click(act(main_view, |this, window, cx| {
                this.close_dialog(window, cx);
                this.update_now(window, cx);
            }))
    };
    let offer = state.offer();
    let button = offer.map(|offer| match offer {
        Offer::Update => update(texts::update_now()).primary(),
        Offer::Retry => update(texts::retry()),
        Offer::Cancel => Button::new("about-update-cancel")
            .label(texts::cancel())
            .on_click(act(main_view, MainView::stop_update)),
    });
    let must_save = keys_changed && matches!(offer, Some(Offer::Update | Offer::Retry));
    let note = must_save.then(|| line("about-update-keys", texts::keys_not_saved().to_string()));
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap_2()
        .children(state.text().map(|text| line("about-update", text)))
        .children(check)
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .children(button)
                .children(note),
        )
}

fn act(
    main_view: &WeakEntity<MainView>,
    act: impl Fn(&mut MainView, &mut Window, &mut Context<MainView>) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let main_view = main_view.clone();
    move |_, window, cx| {
        main_view.update(cx, |this, cx| act(this, window, cx)).ok();
    }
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
