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

#[derive(Default)]
pub struct WorkTime {
    clock: Clock,
    read: Option<Duration>,
    counted: Duration,
    unsaved: Duration,
}

impl WorkTime {
    pub fn start_over(&mut self) {
        self.read = None;
        self.counted = Duration::ZERO;
        self.unsaved = Duration::ZERO;
    }

    pub fn touch(&mut self, now: Duration) {
        self.clock.touch(now);
    }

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

    pub fn take_due(&mut self) -> u64 {
        if self.unsaved < SAVE_EVERY {
            return 0;
        }
        self.take_read()
    }

    pub fn take_read(&mut self) -> u64 {
        if self.is_read() { self.take_all() } else { 0 }
    }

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
        cx.background_executor().now() - self.window_opened
    }

    pub(super) fn touch(&mut self, cx: &App) {
        self.time.touch(self.now(cx));
    }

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
            let milliseconds = read.await.unwrap_or(0);
            this.update(cx, |this, _| this.time.set_read(milliseconds))
                .ok();
        }));
    }

    pub(super) fn save_known_time(&mut self) {
        let milliseconds = self.time.take_read();
        self.save_time(milliseconds);
    }

    pub(super) fn save_all_time(&mut self, cx: &mut Context<Self>) {
        let was_read = self.time.is_read();
        let milliseconds = self.time.take_all();
        self.save_time(milliseconds);
        if !was_read {
            self.read_time(cx);
        }
    }

    fn save_time(&self, milliseconds: u64) {
        if let Some(root) = self.root() {
            self.session.saver().add_elapsed(root, milliseconds);
        }
    }
}
