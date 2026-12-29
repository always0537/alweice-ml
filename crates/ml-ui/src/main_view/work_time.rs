//! The time that the user spends on the open folder.

#[cfg(test)]
mod tests;

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, DispatchPhase, MouseDownEvent, MouseMoveEvent, ScrollEvent, Window, canvas,
};
use ml_session::Clock;

use super::MainView;

const TICK: Duration = Duration::from_secs(1);
const SAVE_EVERY: Duration = Duration::from_secs(30);

/// Knows nothing about GPUI or files. Each `now` is the time since the window opened.
#[derive(Default)]
pub struct WorkTime {
    clock: Clock,
    /// What the file of the folder said. `None` until it was read.
    read: Option<Duration>,
    /// What came after that, or since the folder was opened.
    counted: Duration,
    /// The part of `counted` that was not given out to be saved.
    unsaved: Duration,
}

impl WorkTime {
    /// For another folder.
    pub fn start_over(&mut self) {
        self.read = None;
        self.counted = Duration::ZERO;
        self.unsaved = Duration::ZERO;
    }

    /// The user did something.
    pub fn touch(&mut self, now: Duration) {
        self.clock.touch(now);
    }

    /// Has to be called every second, also when the time does not count: otherwise
    /// the next one that does would count the time in between too.
    pub fn tick(&mut self, now: Duration, counts: bool) {
        let step = self.clock.tick(now);
        if counts {
            self.counted += step;
            self.unsaved += step;
        }
    }

    pub fn set_read(&mut self, milliseconds: u64) {
        self.read = Some(Duration::from_millis(milliseconds));
    }

    pub fn is_read(&self) -> bool {
        self.read.is_some()
    }

    pub fn total(&self) -> Duration {
        self.read.unwrap_or_default() + self.counted
    }

    /// The milliseconds to save now, once there are enough.
    pub fn take_due(&mut self) -> u64 {
        if self.unsaved < SAVE_EVERY {
            return 0;
        }
        self.take_read()
    }

    /// The milliseconds to save, but none before the file was read: they would come
    /// back with that and count twice.
    pub fn take_read(&mut self) -> u64 {
        if self.is_read() { self.take_all() } else { 0 }
    }

    /// The milliseconds to save when there may be no other time to do it. If the file
    /// was not read before, it has to be read after they are saved.
    pub fn take_all(&mut self) -> u64 {
        let milliseconds = u64::try_from(self.unsaved.as_millis()).unwrap_or(u64::MAX);
        let taken = Duration::from_millis(milliseconds);
        self.unsaved -= taken;
        if !self.is_read() {
            self.counted -= taken;
        }
        milliseconds
    }
}

impl MainView {
    /// Counts from now on.
    pub(super) fn count_time(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let ticked = this.update(cx, |this, cx| {
                    let counts = this.session.folder().is_some() && !this.session.is_trash();
                    this.time.tick(this.now(cx), counts);
                    let due = this.time.take_due();
                    this.save_time(due);
                });
                if ticked.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    fn now(&self, cx: &App) -> Duration {
        // Not the clock of the system: tests move this one.
        cx.background_executor().now() - self.window_opened
    }

    pub(super) fn touch(&mut self, cx: &App) {
        self.time.touch(self.now(cx));
    }

    /// Hears the mouse in the whole window, also under a dialog or another cover. The
    /// keys come from `offer_keys`.
    pub(super) fn mouse_watcher(cx: &Context<Self>) -> impl IntoElement {
        let this = cx.weak_entity();
        canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                let touch = move |phase, cx: &mut App| {
                    if phase == DispatchPhase::Capture {
                        this.update(cx, |this, cx| this.touch(cx)).ok();
                    }
                };
                let [moved, pressed, scrolled] = [touch.clone(), touch.clone(), touch];
                window.on_mouse_event(move |_: &MouseMoveEvent, phase, _: &mut Window, cx| {
                    moved(phase, cx)
                });
                window.on_mouse_event(move |_: &MouseDownEvent, phase, _: &mut Window, cx| {
                    pressed(phase, cx)
                });
                window.on_mouse_event(move |_: &ScrollEvent, phase, _: &mut Window, cx| {
                    scrolled(phase, cx)
                });
            },
        )
        .absolute()
        .size_0()
    }

    /// Call it when a folder opens.
    pub(super) fn start_time(&mut self, cx: &mut Context<Self>) {
        self.time.start_over();
        self.read_time(cx);
    }

    fn read_time(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root().map(ToOwned::to_owned) else {
            return;
        };
        let saver = self.session.saver();
        self.reading_time = Some(cx.spawn(async move |this, cx| {
            let read = cx.background_spawn(async move { saver.read_elapsed(&root) });
            // What cannot be read is not shown, but the new time still counts.
            let milliseconds = read.await.unwrap_or(0);
            this.update(cx, |this, _| this.time.set_read(milliseconds))
                .ok();
        }));
    }

    /// Before the trash opens.
    pub(super) fn save_known_time(&mut self) {
        let milliseconds = self.time.take_read();
        self.save_time(milliseconds);
    }

    /// Before another folder opens and when the app may end.
    pub(super) fn save_all_time(&mut self, cx: &mut Context<Self>) {
        let was_read = self.time.is_read();
        let milliseconds = self.time.take_all();
        self.save_time(milliseconds);
        if !was_read {
            // The window can still stay open. The read on its way may or may not have
            // what was just saved.
            self.read_time(cx);
        }
    }

    fn save_time(&self, milliseconds: u64) {
        if let Some(root) = self.root() {
            self.session.saver().add_elapsed(root, milliseconds);
        }
    }
}
