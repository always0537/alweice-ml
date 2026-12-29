//! Draws the panel in a window of its own, without showing it.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::Root;
use gpui_kit::prelude::*;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, App, Context, TestAppContext, Window, px, size};
use ml_ui::LockedPanel;

const REASON: &str = "some reason";

struct Host {
    /// How often it was started over. `None` when that is not offered.
    started_over: Option<Rc<Cell<usize>>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let panel = LockedPanel::new(REASON.into());
        match self.started_over.clone() {
            Some(count) => panel.on_start_over(move |_, _| count.set(count.get() + 1)),
            None => panel,
        }
    }
}

struct Screen<'a> {
    cx: &'a mut TestAppContext,
    window: AnyWindowHandle,
}

impl<'a> Screen<'a> {
    fn open(started_over: Option<Rc<Cell<usize>>>, cx: &'a mut TestAppContext) -> Self {
        cx.update(gpui_kit::init);
        cx.update(|cx| cx.set_reduce_motion(true));
        let window = cx.open_window(size(px(600.0), px(400.0)), |window, cx| {
            let host = cx.new(|_| Host { started_over });
            Root::new(host, window, cx)
        });
        Self {
            cx,
            window: window.into(),
        }
    }

    fn frame<T>(&mut self, act: impl FnOnce(&mut Window, &mut App) -> T) -> T {
        let result = self
            .cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                act(window, cx)
            })
            .unwrap();
        self.cx.run_until_parked();
        result
    }

    fn click(&mut self, id: &'static str) {
        self.frame(|window, cx| window.click(id, cx));
    }

    fn shows(&mut self, id: &'static str) -> bool {
        self.frame(|window, _| window.try_find(id).is_some())
    }

    #[track_caller]
    fn assert_label(&mut self, id: &'static str, expected: &str) {
        let label = self.frame(|window, _| Some(window.try_find(id)?.label()?.to_string()));
        assert_eq!(label.as_deref(), Some(expected), "{id}");
    }
}

#[gpui_kit::test]
fn there_is_only_a_reason_when_nothing_can_be_done(cx: &mut TestAppContext) {
    let mut screen = Screen::open(None, cx);
    screen.assert_label("locked-reason", REASON);
    assert!(!screen.shows("locked-start-over"));
}

#[gpui_kit::test]
fn starting_over_needs_a_confirmation(cx: &mut TestAppContext) {
    let count = Rc::new(Cell::new(0));
    let mut screen = Screen::open(Some(count.clone()), cx);
    screen.assert_label("locked-reason", REASON);

    screen.click("locked-start-over");
    screen.assert_label(
        "locked",
        "標註檔原本的內容會被換掉，而且不能用復原救回。還沒編輯之前，檔案不會變。",
    );
    screen.click("locked-cancel");
    assert!(!screen.shows("locked"));
    assert_eq!(count.get(), 0);

    screen.click("locked-start-over");
    screen.click("locked-confirm");
    assert!(!screen.shows("locked"));
    assert_eq!(count.get(), 1);

    screen.click("locked-start-over");
    screen.frame(|window, cx| window.press("enter", cx));
    assert!(!screen.shows("locked"));
    assert_eq!(count.get(), 2);
}
