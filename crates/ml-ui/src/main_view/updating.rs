//! Telling the user about a newer version, and downloading it.
//!
//! The state is only here. The notice, the button of the settings and the settings
//! themselves read it while they are drawn.

mod download;
mod screen;
#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Window};
use ml_update::{Check, Problem, Release, Version};

use super::MainView;
use crate::texts;
use crate::updates::Updates;

pub use screen::about;

use download::Download;

/// Not at once, so that the check does not slow down the start.
const CHECK_AFTER: Duration = Duration::from_secs(5);

pub struct Updating {
    updates: Arc<dyn Updates>,
    state: State,
}

enum State {
    /// Also after the check at the start, when that did not find anything: the user
    /// did not ask for it.
    NotChecked,
    Checking {
        /// Whether the user waits for the result.
        asked: bool,
    },
    UpToDate,
    CheckFailed(Problem),
    New(Release),
    Downloading(Release, Download),
    /// There was no update, and why.
    Stopped(Release, Problem),
}

/// What makes a notice another one. The rest only changes the text in it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Notice {
    New,
    Downloading,
    Stopped,
}

/// What the user can do about a newer version.
#[derive(Clone, Copy)]
enum Offer {
    Update,
    Retry,
    Cancel,
}

impl Updating {
    pub fn new(updates: Arc<dyn Updates>) -> Self {
        Self {
            updates,
            state: State::NotChecked,
        }
    }

    pub fn current(&self) -> &Version {
        self.updates.current()
    }

    /// The version that the user can get.
    fn newer(&self) -> Option<&Version> {
        self.state.release().map(|release| &release.version)
    }
}

impl State {
    fn release(&self) -> Option<&Release> {
        match self {
            Self::NotChecked | Self::Checking { .. } | Self::UpToDate | Self::CheckFailed(_) => {
                None
            }
            Self::New(release) | Self::Downloading(release, _) | Self::Stopped(release, _) => {
                Some(release)
            }
        }
    }

    fn notice(&self) -> Option<Notice> {
        match self {
            Self::NotChecked | Self::Checking { .. } | Self::UpToDate | Self::CheckFailed(_) => {
                None
            }
            Self::New(_) => Some(Notice::New),
            Self::Downloading(..) => Some(Notice::Downloading),
            Self::Stopped(..) => Some(Notice::Stopped),
        }
    }

    fn offer(&self) -> Option<Offer> {
        self.notice().map(|notice| match notice {
            Notice::New => Offer::Update,
            Notice::Downloading => Offer::Cancel,
            Notice::Stopped => Offer::Retry,
        })
    }

    fn can_check(&self) -> bool {
        matches!(
            self,
            Self::NotChecked
                | Self::Checking { asked: false }
                | Self::UpToDate
                | Self::CheckFailed(_)
        )
    }

    fn text(&self) -> Option<String> {
        match self {
            Self::NotChecked | Self::Checking { asked: false } => None,
            Self::Checking { asked: true } => Some(texts::checking_for_updates().to_string()),
            Self::UpToDate => Some(texts::up_to_date().to_string()),
            Self::CheckFailed(problem) => Some(texts::not_checked(&texts::check_problem(problem))),
            Self::New(release) => Some(texts::new_version(&release.version)),
            Self::Downloading(release, download) => Some(texts::downloading(
                &release.version,
                &download.amount.text(),
            )),
            Self::Stopped(_, problem) => Some(texts::not_updated(&texts::update_problem(problem))),
        }
    }
}

impl MainView {
    /// Looks for a newer version a little later, unless the user did it before.
    pub(super) fn check_after_start(window: &Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(CHECK_AFTER).await;
            this.update_in(cx, |this, window, cx| {
                if matches!(this.updating.state, State::NotChecked) {
                    this.check_for_updates(false, window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// The user asks. Waits for the check that runs already, if one does.
    fn check_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &mut self.updating.state {
            State::Checking { asked } => {
                *asked = true;
                cx.notify();
            }
            state if state.can_check() => self.check_for_updates(true, window, cx),
            _ => {}
        }
    }

    fn check_for_updates(&mut self, asked: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.set_updating(State::Checking { asked }, window, cx);
        let updates = self.updating.updates.clone();
        let checked = cx.background_spawn(async move { updates.check() });
        cx.spawn_in(window, async move |this, cx| {
            let result = checked.await;
            this.update_in(cx, |this, window, cx| this.end_check(result, window, cx))
                .ok();
        })
        .detach();
    }

    fn end_check(
        &mut self,
        result: Result<Check, Problem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let State::Checking { asked } = self.updating.state else {
            return;
        };
        let state = match result {
            Ok(Check::New(release)) => State::New(release),
            _ if !asked => State::NotChecked,
            Ok(Check::UpToDate) => State::UpToDate,
            Err(problem) => State::CheckFailed(problem),
        };
        self.set_updating(state, window, cx);
    }

    /// Does nothing while an update is on its way.
    fn update_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let State::New(release) | State::Stopped(release, _) = &self.updating.state {
            self.download_update(release.clone(), window, cx);
        }
    }

    /// The user can start it again later.
    pub(super) fn stop_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let State::Downloading(release, _) = &self.updating.state {
            self.set_updating(State::New(release.clone()), window, cx);
        }
    }

    /// A notice that the user closed stays closed until there is another one to show.
    fn set_updating(&mut self, state: State, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.updating.state.notice();
        self.updating.state = state;
        cx.notify();
        let notice = self.updating.state.notice();
        if notice != before {
            self.show_update_notice(notice, window, cx);
        }
    }
}
