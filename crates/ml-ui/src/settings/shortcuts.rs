//! The tab where the user chooses keys.

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Disableable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, FocusHandle, Keystroke, Pixels, SharedString, Subscription,
    TestSupportExt, Window, div, px,
};
use ml_files::save_shortcuts;

use super::draft::{Draft, Pressed};
use super::{Settings, line};
use crate::keys::{Command, FIXED_KEYS, KeyProblem, Keys, fixed_label, key_text, set_keys};
use crate::mode_view::ModeView;
use crate::texts;

const KEY_WIDTH: Pixels = px(112.0);

/// Waits for the key of a command.
pub struct Recording {
    command: Command,
    /// What is wrong with the last key.
    refused: Option<KeyProblem>,
    _keys: Subscription,
}

impl Settings {
    /// Calls off the recording when the focus leaves the key.
    pub(super) fn watch_focus(
        focuses: &[FocusHandle; Command::ALL.len()],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        let watch = |(command, focus): (Command, &FocusHandle)| {
            cx.on_blur(focus, window, move |this, _, cx| {
                if this.is_recording(command) {
                    this.recording = None;
                    cx.notify();
                }
            })
        };
        Command::ALL.into_iter().zip(focuses).map(watch).collect()
    }

    fn is_recording(&self, command: Command) -> bool {
        let recording = self.recording.as_ref();
        recording.is_some_and(|recording| recording.command == command)
    }

    /// Starts to wait for the key of the command, or stops.
    fn toggle_recording(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        if self.is_recording(command) {
            self.recording = None;
            return;
        }
        self.focuses[command as usize].focus(window, cx);
        let this = cx.weak_entity();
        let own_window = window.window_handle();
        // Before anything else, so that Esc does not close the dialog and Enter does not
        // save. This hears the keys of all windows.
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != own_window {
                return;
            }
            cx.stop_propagation();
            this.update(cx, |this, cx| this.record(&event.keystroke, cx))
                .ok();
        });
        self.recording = Some(Recording {
            command,
            refused: None,
            _keys: keys,
        });
    }

    /// Goes on after a key that cannot be used. It may be held down, and when it is
    /// Enter, the next one would save.
    fn record(&mut self, key: &Keystroke, cx: &mut Context<Self>) {
        let Some(recording) = &mut self.recording else {
            return;
        };
        match self.draft.press(recording.command, key) {
            Pressed::Nothing => return,
            Pressed::Refused(problem) => recording.refused = Some(problem),
            Pressed::Chosen => {
                self.recording = None;
                self.save_problem = None;
            }
        }
        cx.notify();
    }

    /// Also stops waiting for a key: a click on a button does not take the focus away.
    fn reset(&mut self, reset: impl FnOnce(&mut Draft), cx: &mut Context<Self>) {
        reset(&mut self.draft);
        self.recording = None;
        self.save_problem = None;
        cx.notify();
    }

    pub(super) fn can_save(&self, cx: &App) -> bool {
        self.draft.can_save(Keys::current(cx))
    }

    pub(super) fn has_conflict(&self) -> bool {
        !self.draft.problems().is_empty()
    }

    /// Returns whether the keys were saved, and are in use now.
    pub(super) fn save(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.can_save(cx) {
            return false;
        }
        cx.notify();
        let shortcuts = self.draft.shortcuts();
        match save_shortcuts(&self.file, &shortcuts) {
            Ok(()) => {
                set_keys(Keys::new(&shortcuts), cx);
                true
            }
            Err(error) => {
                self.save_problem = Some(error.to_string());
                false
            }
        }
    }

    pub(super) fn shortcuts(&self, cx: &Context<Self>) -> AnyElement {
        let problems = self.draft.problems();
        let row = |command: Command| self.row(command, problems.get(&command), cx);
        let muted = cx.theme().muted_foreground;
        let notes = self.modes.iter().enumerate().filter_map(|(index, mode)| {
            let note = texts::mode_note(mode.name(), mode.key_note()?);
            Some(line(("shortcut-note", index), note).test_support())
        });
        let fixed = FIXED_KEYS.iter().enumerate().map(|(index, key)| {
            let label = fixed_label(key).unwrap_or_default();
            let modes = self.modes_with(|mode| mode.fixed_keys().contains(key));
            let label = texts::with_modes(label, modes.as_deref());
            div()
                .flex()
                .gap_2()
                .child(div().w(KEY_WIDTH).flex_none().child(key_text(key)))
                .child(line(("fixed-key", index), label).test_support())
        });
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().flex().flex_col().children(Command::ALL.map(row)))
            .child(
                div().flex().justify_end().child(
                    Button::new("shortcuts-reset")
                        .small()
                        .label(texts::reset_all_keys())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.reset(Draft::reset_all, cx);
                        })),
                ),
            )
            .children(notes)
            .child(texts::fixed_keys())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .text_xs()
                    .text_color(muted)
                    .children(fixed),
            )
            .into_any_element()
    }

    fn row(
        &self,
        command: Command,
        conflict: Option<&KeyProblem>,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let index = command as usize;
        let recording = self.recording.as_ref();
        let recording = recording.filter(|recording| recording.command == command);
        let refused = recording.and_then(|recording| recording.refused.as_ref());
        let problem = refused.or(conflict).map(|problem| {
            line(("shortcut-problem", index), self.problem_text(problem))
                .text_xs()
                .text_color(cx.theme().danger)
                .test_support()
        });
        let modes = self.modes_of(command).map(|modes| {
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(modes)
        });
        div()
            .py_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(command.label())
                            .children(modes),
                    )
                    .child(self.key_box(command, recording.is_some(), cx))
                    .child(
                        Button::new(("shortcut-reset", index))
                            .small()
                            .ghost()
                            .label(texts::reset_key())
                            .disabled(self.draft.is_default(command))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.reset(|draft| draft.reset(command), cx);
                            })),
                    ),
            )
            .children(problem)
    }

    /// Not a text field: that would let an input method compose text in it.
    fn key_box(
        &self,
        command: Command,
        is_recording: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let text = if is_recording {
            texts::press_a_key().to_string()
        } else {
            key_text(self.draft.key(command))
        };
        let index = command as usize;
        let focused = cx.theme().primary;
        line(("shortcut", index), text)
            .track_focus(&self.focuses[index])
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(KEY_WIDTH)
            .h_6()
            .border_1()
            .border_color(cx.theme().border)
            .rounded_sm()
            .cursor_pointer()
            .focus(|style| style.border_color(focused))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.toggle_recording(command, window, cx);
            }))
            .test_support()
    }

    fn problem_text(&self, problem: &KeyProblem) -> SharedString {
        let text = match problem {
            KeyProblem::Fixed(key) => {
                let label = fixed_label(key).unwrap_or_default();
                let modes = self.modes_with(|mode| mode.fixed_keys().contains(key));
                texts::key_is_fixed(&key_text(key), &texts::quoted(label, modes.as_deref()))
            }
            KeyProblem::NotSingle => texts::only_one_key().to_string(),
            KeyProblem::Used(others) => {
                let others: Vec<_> = others
                    .iter()
                    .map(|other| texts::quoted(other.label(), self.modes_of(*other).as_deref()))
                    .collect();
                texts::key_is_used(&others.join(texts::separator()))
            }
        };
        text.into()
    }

    fn modes_of(&self, command: Command) -> Option<String> {
        self.modes_with(|mode| mode.commands().contains(&command))
    }

    /// The names of the modes that have something. `None` when that makes no
    /// difference: all of them have it, or it belongs to the main window.
    fn modes_with(&self, has: impl Fn(&dyn ModeView) -> bool) -> Option<String> {
        let names: Vec<_> = self
            .modes
            .iter()
            .filter(|mode| has(mode.as_ref()))
            .map(|mode| mode.name())
            .collect();
        let is_part = !names.is_empty() && names.len() < self.modes.len();
        is_part.then(|| names.join(texts::separator()))
    }
}
