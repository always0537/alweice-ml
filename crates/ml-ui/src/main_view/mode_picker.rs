//! Choosing the mode, for a folder on its way and from the toolbar.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::notification::NotificationType;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::{ActiveTheme, Disableable, WindowExt};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, FocusHandle, SharedString, TestSupportExt, Window, div};
use ml_session::{Choice, Fit, ModeId};

use super::MainView;
use super::dialog::{Act, on_click};
use super::notice::{self, LabelsNotice};

use crate::texts;

pub struct Question {
    pub choices: Vec<Choice>,
    pub selected: ModeId,
    /// Whether to say why the selected mode suits the folder.
    pub is_suggestion: bool,
    /// Why the mode used last time cannot be used any more.
    pub lost: Option<String>,
}

/// One mode as it is shown.
struct Line {
    id: ModeId,
    name: SharedString,
    description: SharedString,
    reason: Option<SharedString>,
    disabled: bool,
}

impl MainView {
    /// Nothing changes unless the user confirms.
    pub(super) fn ask_for_mode(
        &mut self,
        question: Question,
        window: &mut Window,
        cx: &mut Context<Self>,
        confirmed: impl FnOnce(&mut Self, ModeId, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let selected = question
            .choices
            .iter()
            .position(|choice| choice.id == question.selected);
        let selected = cx.new(|_| selected.unwrap_or(0));
        let lost = question
            .lost
            .map(|reason| SharedString::from(texts::lost_mode(&reason)));
        let suggested = question.is_suggestion.then_some(question.selected);
        let lines: Rc<[Line]> = question
            .choices
            .into_iter()
            .map(|choice| Line::new(choice, suggested))
            .collect();

        let confirm: Act = Rc::new({
            let (lines, selected) = (lines.clone(), selected.clone());
            let this = cx.weak_entity();
            let confirmed = RefCell::new(Some(confirmed));
            move |window, cx| {
                let line = &lines[*selected.read(cx)];
                if line.disabled {
                    return;
                }
                let Some(confirmed) = confirmed.take() else {
                    return;
                };
                this.update(cx, |this, cx| {
                    this.close_dialog(window, cx);
                    confirmed(this, line.id, window, cx);
                })
                .ok();
            }
        });
        let cancel = self.dialog_closer(cx);
        let focus = cx.focus_handle();
        let selected_is_disabled = lines[*selected.read(cx)].disabled;
        let picker_focus = focus.clone();

        window.open_dialog(cx, move |dialog, _, cx| {
            let on_ok = confirm.clone();
            let on_cancel = cancel.clone();
            dialog
                .title(texts::CHOOSE_MODE)
                .close_button(false)
                .overlay_closable(false)
                .child(body(
                    &lines,
                    &selected,
                    lost.clone(),
                    &confirm,
                    &picker_focus,
                    cx,
                ))
                .footer(
                    DialogFooter::new()
                        .child(
                            Button::new("mode-cancel")
                                .label(texts::CANCEL)
                                .on_click(on_click(&cancel)),
                        )
                        .child(
                            Button::new("mode-confirm")
                                .primary()
                                .label(texts::CONFIRM)
                                .disabled(lines[*selected.read(cx)].disabled)
                                .on_click(on_click(&confirm)),
                        ),
                )
                // Both close the dialog themselves.
                .on_ok(move |_, window, cx| {
                    on_ok(window, cx);
                    false
                })
                .on_cancel(move |_, window, cx| {
                    on_cancel(window, cx);
                    false
                })
        });
        // The dialog focuses its first control. That would be the button that
        // cancels here, and Enter must not do that.
        if selected_is_disabled {
            focus.focus(window, cx);
        }
    }

    pub(super) fn choose_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(opened) = self.session.folder().map(|folder| folder.opened) else {
            return;
        };
        let choices = self.session.mode_choices();
        cx.spawn_in(window, async move |this, cx| {
            let choices = cx.background_spawn(async move { choices() }).await;
            this.update_in(cx, |this, window, cx| {
                // The user may have done something else meanwhile.
                if this.is_busy() || window.has_active_dialog(cx) {
                    return;
                }
                let folder = this.session.folder();
                let Some(mode) = folder
                    .filter(|folder| folder.opened == opened)
                    .and_then(|folder| folder.mode)
                else {
                    return;
                };
                let question = Question {
                    choices,
                    selected: mode,
                    is_suggestion: false,
                    lost: None,
                };
                this.ask_for_mode(question, window, cx, Self::switch_mode);
            })
            .ok();
        })
        .detach();
    }

    fn switch_mode(&mut self, mode: ModeId, window: &mut Window, cx: &mut Context<Self>) {
        self.session.switch_mode(mode);
        notice::clear(window, cx);
        self.check_labels(window, cx);
        cx.notify();
    }

    /// Warns when the label files are not in the format of the current mode.
    pub(super) fn check_labels(&self, window: &mut Window, cx: &mut Context<Self>) {
        let checked = self.opened_mode();
        let look_wrong = self.session.labels_look_wrong();
        cx.spawn_in(window, async move |this, cx| {
            if !cx.background_spawn(async move { look_wrong() }).await {
                return;
            }
            this.update_in(cx, |this, window, cx| {
                let Some(mode) = this.mode().filter(|_| this.opened_mode() == checked) else {
                    return;
                };
                notice::show::<LabelsNotice>(
                    "notice-labels",
                    NotificationType::Warning,
                    texts::labels_look_wrong(mode.name()),
                    window,
                    cx,
                );
            })
            .ok();
        })
        .detach();
    }

    /// Which time a folder was opened, and its mode now.
    fn opened_mode(&self) -> Option<(u64, ModeId)> {
        let folder = self.session.folder()?;
        Some((folder.opened, folder.mode?))
    }
}

impl Line {
    fn new(choice: Choice, suggested: Option<ModeId>) -> Self {
        let (reason, disabled) = match &choice.fit {
            Fit::Fits(reason) if suggested == Some(choice.id) => {
                (Some(texts::suggested(reason)), false)
            }
            Fit::Fits(_) => (None, false),
            Fit::Missing(reason) => (Some(texts::not_usable(reason)), true),
        };
        Self {
            id: choice.id,
            name: choice.name.into(),
            description: choice.description.into(),
            reason: reason.map(Into::into),
            disabled,
        }
    }

    fn radio(&self, cx: &App) -> Radio {
        let muted = cx.theme().muted_foreground;
        Radio::new(SharedString::from(format!("mode-{}", self.id)))
            .label(self.name.clone())
            .disabled(self.disabled)
            .child(div().text_color(muted).child(self.description.clone()))
            .children(self.reason.clone().map(|reason| {
                div()
                    .id(SharedString::from(format!("mode-reason-{}", self.id)))
                    .aria_label(reason.clone())
                    .child(reason)
                    .test_support()
            }))
    }
}

fn body(
    lines: &[Line],
    selected: &Entity<usize>,
    lost: Option<SharedString>,
    confirm: &Act,
    focus: &FocusHandle,
    cx: &App,
) -> impl IntoElement {
    let confirm = confirm.clone();
    let select = selected.clone();
    div()
        .id("mode-picker")
        .track_focus(focus)
        .flex()
        .flex_col()
        .gap_3()
        // A focused radio button keeps Enter for itself.
        .capture_key_down(move |event, window, cx| {
            let key = &event.keystroke;
            if key.key == "enter" && !key.modifiers.modified() {
                cx.stop_propagation();
                window.prevent_default();
                confirm(window, cx);
            }
        })
        .children(lost.map(|lost| {
            div()
                .id("mode-lost")
                .aria_label(lost.clone())
                .text_sm()
                .child(lost)
                .test_support()
        }))
        .child(
            RadioGroup::vertical("mode-choices")
                .selected_index(Some(*selected.read(cx)))
                .on_click(move |index, _, cx| {
                    select.update(cx, |selected, cx| {
                        *selected = *index;
                        cx.notify();
                    });
                })
                .children(lines.iter().map(|line| line.radio(cx))),
        )
        .test_support()
}
