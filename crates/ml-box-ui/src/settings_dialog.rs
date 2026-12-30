//! The dialog that turns classes off and sets their shortcuts.

use std::rc::Rc;

use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{ActiveTheme, Disableable, Sizable, WindowExt};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, FocusHandle, KeyDownEvent, Pixels, SharedString, TestSupportExt, Window,
    div, px,
};
use ml_label::REDACT;
use ml_ui::dialog::{Act, Buttons, closer, on_enter};
use ml_ui::keys::Keys;

use crate::board::Board;
use crate::colors::class_color;
use crate::paint::dot;
use crate::settings::Draft;
use crate::texts;

const WIDTH: Pixels = px(440.0);
const MAX_LIST_HEIGHT: Pixels = px(400.0);

/// Nothing changes unless the user saves.
pub fn open(board: &Board, window: &mut Window, cx: &mut App) {
    let list = cx.new(|cx| {
        let classes = &board.state.read(cx).classes;
        let draft = Draft::new(
            classes.names.clone(),
            classes.settings.clone(),
            Keys::current(cx).clone(),
        );
        List::new(draft, cx)
    });
    let close = closer(window, cx);
    let save: Act = Rc::new({
        let (board, list, close) = (board.clone(), list.clone(), close.clone());
        move |window, cx| {
            let settings = list.read(cx).draft.settings().clone();
            close(window, cx);
            board.save_class_settings(settings, cx);
        }
    });
    let buttons = Buttons {
        cancel_id: "class-settings-cancel",
        cancel_label: texts::cancel(),
        cancel: close.clone(),
        escape: close,
        confirm_id: "class-settings-save",
        confirm_label: texts::save(),
        confirm: save,
    };
    let focus = cx.focus_handle();
    let body_focus = focus.clone();
    window.open_dialog(cx, move |dialog, _, cx| {
        let body = div()
            .id("class-settings")
            .track_focus(&body_focus)
            .capture_key_down(on_enter(&buttons.confirm))
            .child(list.clone())
            .test_support();
        let dialog = dialog.w(WIDTH).title(title(&list, cx)).child(body);
        buttons.add_to(dialog, true)
    });
    // Otherwise the dialog focuses one of its buttons, and Enter would press it.
    focus.focus(window, cx);
}

fn title(list: &Entity<List>, cx: &App) -> impl IntoElement + use<> {
    let button = |id, text, enabled| {
        let list = list.clone();
        Button::new(id)
            .small()
            .label(text)
            .on_click(move |_, _, cx| {
                list.update(cx, |list, cx| {
                    list.draft.set_all_enabled(enabled);
                    cx.notify();
                });
            })
    };
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(texts::class_settings())
        .child(
            div()
                .flex_1()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(texts::class_settings_hint()),
        )
        .child(button("class-settings-all", texts::enable_all(), true))
        .child(button("class-settings-none", texts::disable_all(), false))
}

struct List {
    draft: Draft,
    /// For the shortcut of each class. The last one is for the redaction.
    shortcuts: Vec<FocusHandle>,
}

impl List {
    fn new(draft: Draft, cx: &mut Context<Self>) -> Self {
        let shortcuts = (0..=draft.names().len())
            .map(|_| cx.focus_handle().tab_stop(true))
            .collect();
        Self { draft, shortcuts }
    }

    /// `name` is `None` for the redaction, which cannot be turned off.
    fn row(
        &self,
        class: u32,
        name: Option<&String>,
        focus: &FocusHandle,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_enabled = name.is_none_or(|name| self.draft.is_enabled(name));
        let shown = name.map_or(texts::REDACT, String::as_str).to_string();
        let muted = cx.theme().muted_foreground;
        let turned = name.cloned();
        div()
            .py_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Checkbox::new(("class-enabled", class))
                            .accessibility_label(shown.clone())
                            .checked(is_enabled)
                            .disabled(name.is_none())
                            .on_click(cx.listener(move |this, enabled: &bool, _, cx| {
                                if let Some(name) = &turned {
                                    this.draft.set_enabled(name, *enabled);
                                    cx.notify();
                                }
                            })),
                    )
                    .child(dot(class_color(class)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .when(!is_enabled, |this| this.line_through().text_color(muted))
                            .child(shown),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(muted)
                            .child(texts::class_number(class)),
                    )
                    .child(self.shortcut(class, focus, cx)),
            )
            .children(self.draft.problem(class).map(|problem| {
                let text = SharedString::from(texts::shortcut_problem(problem));
                div()
                    .id(("class-shortcut-problem", class))
                    .aria_label(text.clone())
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child(text)
                    .test_support()
            }))
    }

    /// Not a text field: that would let an input method compose text in it.
    fn shortcut(
        &self,
        class: u32,
        focus: &FocusHandle,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let shortcut = self.draft.shortcut(class);
        let text = shortcut.map_or(texts::NO_SHORTCUT.to_string(), String::from);
        let focused = cx.theme().primary;
        div()
            .id(("class-shortcut", class))
            .aria_label(text.clone())
            .track_focus(focus)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size_6()
            .border_1()
            .border_color(cx.theme().border)
            .rounded_sm()
            .cursor_pointer()
            .focus(|style| style.border_color(focused))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                if this.draft.press(class, &event.keystroke) {
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(text)
            .test_support()
    }
}

impl Render for List {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let names = self.draft.names();
        let classes = (0..).zip(names.iter().map(Some)).chain([(REDACT, None)]);
        let rows: Vec<_> = classes
            .zip(&self.shortcuts)
            .map(|((class, name), focus)| self.row(class, name, focus, cx))
            .collect();
        div()
            .id("class-settings-list")
            .max_h(MAX_LIST_HEIGHT)
            .overflow_y_scroll()
            .text_sm()
            .children(names.is_empty().then_some(texts::no_classes()))
            .children(rows)
    }
}
