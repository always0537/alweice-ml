//! From the wish to update until the installer takes over.

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::WindowExt;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Task, Window};
use ml_update::{Problem, Release};

use super::State;
use crate::dialog::{self, Act, Buttons};
use crate::main_view::unsaved::not_saved;
use crate::main_view::working::has_focus;
use crate::main_view::{KEY_CONTEXT, MainView};
use crate::texts;
use crate::updates::Start;

const LOOK_EVERY: Duration = Duration::from_millis(200);

/// Saving holds up the window, so the screen that covers it has to be drawn before.
const DRAW_FIRST: Duration = Duration::from_millis(50);

pub struct Waiting {
    /// `None` only for a moment, when it is taken out.
    start: Option<Start>,
    /// `None` while the user is being asked something.
    _look: Option<Task<()>>,
}

/// Why there was no update.
pub enum Reason {
    Problem(Problem),
    /// These files could not be saved.
    Unsaved {
        files: Vec<PathBuf>,
        root: Option<PathBuf>,
    },
}

impl Reason {
    pub fn text(&self) -> String {
        match self {
            Self::Problem(problem) => texts::update_problem(problem),
            Self::Unsaved { files, root } => not_saved(files, root.as_deref()),
        }
    }
}

impl MainView {
    /// Asks about what is in the way, or takes the next step when nothing is.
    pub(super) fn go_on_updating(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.update_after_packing(window, cx) || self.ask_about_others(window, cx) {
            return;
        }
        match &self.updating.state {
            State::Asking(release) => self.download_update(release.clone(), window, cx),
            State::Waiting(..) => self.cover(window, cx),
            _ => {}
        }
    }

    /// What was in the way is gone. Something else can be there now, so this starts to
    /// look again.
    pub(in crate::main_view) fn update_answered(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match &self.updating.state {
            State::Asking(_) => self.go_on_updating(window, cx),
            State::Waiting(..) => self.look_until_free(window, cx),
            _ => {}
        }
    }

    pub(super) fn wait_to_install(
        &mut self,
        release: Release,
        start: Start,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let waiting = Waiting {
            start: Some(start),
            _look: None,
        };
        self.set_updating(State::Waiting(release, waiting), window, cx);
        self.look_until_free(window, cx);
    }

    fn look_until_free(&mut self, window: &Window, cx: &mut Context<Self>) {
        let look = cx.spawn_in(window, async move |this, cx| {
            loop {
                let goes_on = this.update_in(cx, |this, window, cx| {
                    let is_free = this.is_free(window, cx);
                    if is_free {
                        this.go_on_updating(window, cx);
                    }
                    is_free
                });
                if goes_on.unwrap_or(true) {
                    return;
                }
                cx.background_executor().timer(LOOK_EVERY).await;
            }
        });
        if let State::Waiting(_, waiting) = &mut self.updating.state {
            waiting._look = Some(look);
        }
    }

    /// Whether nothing is open that the user could still want to finish. A dialog can
    /// have settings that are not saved, and the window to choose a class would hear the
    /// keys even when it is covered.
    fn is_free(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // What has just opened and got the focus is in no context before it is drawn.
        let is_opening = window
            .focused(cx)
            .is_some_and(|focus| !focus.is_rendered(window));
        // The focus can also be outside, for example in a notice.
        let contexts = window.context_stack();
        let is_inside = contexts.iter().any(|context| context.contains(KEY_CONTEXT));
        !self.is_busy()
            && !window.has_active_dialog(cx)
            && !is_opening
            && (!is_inside || has_focus(&contexts))
    }

    /// Whether other windows of the app are open. Asks the user to close them then.
    fn ask_about_others(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.updating.updates.is_alone() {
            return false;
        }
        let act = |act: fn(&mut Self, &mut Window, &mut Context<Self>)| -> Act {
            let this = cx.weak_entity();
            Rc::new(move |window, cx| {
                this.update(cx, |this, cx| act(this, window, cx)).ok();
            })
        };
        let buttons = Buttons {
            cancel_id: "update-others-cancel",
            cancel_label: texts::cancel_update(),
            cancel: act(Self::stop_update),
            escape: act(Self::stop_update),
            confirm_id: "update-others-retry",
            confirm_label: texts::retry(),
            confirm: act(Self::look_for_others),
        };
        let (title, text) = (texts::others_open(), texts::close_others());
        let dialog = dialog::ask("update-others", title, text, buttons, window, cx);
        self.updating.others = Some(dialog);
        true
    }

    fn look_for_others(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.updating.updates.is_alone() {
            return;
        }
        if let Some(dialog) = self.updating.others.take() {
            window.close_dialog_by_id(dialog, cx);
            self.update_answered(window, cx);
        }
    }

    /// From here on the user cannot do anything, so that nothing changes after it was
    /// saved.
    fn cover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let State::Waiting(release, waiting) = &mut self.updating.state else {
            return;
        };
        let (release, Some(start)) = (release.clone(), waiting.start.take()) else {
            return;
        };
        self.set_updating(State::Installing(release), window, cx);
        // The screen does not keep the release of the mouse from the canvas.
        self.canvas.update(cx, |canvas, cx| canvas.drop_buttons(cx));
        // A button is pressed when the key goes up, and this one may be down.
        self.focus.focus(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(DRAW_FIRST).await;
            this.update_in(cx, |this, window, cx| this.install(start, window, cx))
                .ok();
        })
        .detach();
    }

    fn install(&mut self, start: Start, window: &mut Window, cx: &mut Context<Self>) {
        self.session.remember_folder();
        self.session.saver().retry();
        let files = self.save_everything(window, cx);
        if !files.is_empty() {
            let root = self.root().map(ToOwned::to_owned);
            self.end_update(Reason::Unsaved { files, root }, window, cx);
            return;
        }
        let started = cx.background_spawn(async move { start() });
        cx.spawn_in(window, async move |this, cx| {
            let result = started.await;
            this.update_in(cx, |this, window, cx| match result {
                // The installer waits until the app has ended.
                Ok(()) => window.remove_window(),
                Err(problem) => this.end_update(Reason::Problem(problem), window, cx),
            })
            .ok();
        })
        .detach();
    }

    /// Without an update. The user can go on and try again.
    pub(super) fn end_update(
        &mut self,
        reason: Reason,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(release) = self.updating.state.release().cloned() {
            let state = match reason {
                Reason::Problem(Problem::Cancelled) => State::New(release),
                reason => State::Stopped(release, reason),
            };
            self.set_updating(state, window, cx);
        }
    }
}
