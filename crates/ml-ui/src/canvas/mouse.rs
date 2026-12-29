//! The buttons and moves of the mouse. The functions that call the tool take the
//! entity: a tool reads and notifies the canvas, which panics during an update.

use std::rc::Rc;

use gpui_kit::{
    App, Context, CursorStyle, DispatchPhase, Entity, Hitbox, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Window,
};

use super::Canvas;
use crate::tool::{Place, Tool};
use crate::view::Point;

/// In canvas pixels. A mouse that moved further is dragging, not clicking.
const CLICK_DISTANCE: f64 = 3.0;

/// The left button is down.
pub struct Press {
    at: Point,
    /// The second press of a double click.
    is_double: bool,
}

/// The right or the middle button is down.
pub struct Drag {
    button: MouseButton,
    start: Point,
    last: Point,
    is_panning: bool,
}

/// What the canvas knows about the mouse apart from the buttons.
#[derive(Default)]
pub struct Hover {
    /// Whether the tool heard of the mouse last by `mouse_move`, and not by
    /// `mouse_left`.
    tool_has_mouse: bool,
    was_in_window: bool,
    left_window: bool,
    /// Of the frame on the screen.
    hitbox: Option<Hitbox>,
}

impl Canvas {
    /// `None` until the picture is ready.
    pub(super) fn tool(&self) -> Option<(Rc<dyn Tool>, Place)> {
        Some((self.tool.clone()?, self.place()?))
    }

    /// For another image or tool, or when the main window lets nobody edit. The tool
    /// hears of it once this update is over.
    pub(crate) fn drop_buttons(&mut self, cx: &mut Context<Self>) {
        self.press = None;
        self.drag = None;
        if let Some((tool, _)) = self.tool() {
            cx.defer(move |cx| tool.cancel(cx));
        }
    }

    pub(super) fn forget_hover(&mut self) {
        self.hover.tool_has_mouse = false;
    }

    fn start_drag(&mut self, event: &MouseDownEvent) {
        if self.ready().is_none() {
            return;
        }
        let at = self.in_canvas(event.position);
        self.drag = Some(Drag {
            button: event.button,
            start: at,
            last: at,
            is_panning: event.button == MouseButton::Middle,
        });
    }

    /// Returns whether the picture is being panned.
    fn pan_to(&mut self, at: Point, cx: &mut Context<Self>) -> bool {
        let view = self.current_view();
        let (Some(drag), Some(view)) = (&mut self.drag, view) else {
            return false;
        };
        drag.is_panning |= !is_near(at, drag.start);
        if !drag.is_panning {
            return false;
        }
        self.view = Some(view.pan(Point {
            x: at.x - drag.last.x,
            y: at.y - drag.last.y,
        }));
        drag.last = at;
        cx.notify();
        true
    }

    /// `None` keeps the cursor as it is.
    fn cursor(&self, window: &Window, cx: &App) -> Option<CursorStyle> {
        let (tool, place) = self.tool()?;
        if self.drag.as_ref().is_some_and(|drag| drag.is_panning) {
            return Some(CursorStyle::ClosedHand);
        }
        let position = window.mouse_position();
        place.area.contains(&position).then(|| {
            let at = self.in_canvas(position);
            tool.cursor(at, window.modifiers(), &place, cx)
        })
    }
}

fn is_near(a: Point, b: Point) -> bool {
    (a.x - b.x).hypot(a.y - b.y) <= CLICK_DISTANCE
}

/// Whether the mouse just left the window. It is not enough that it is outside
/// now: that is also so before it ever came in.
pub fn has_left(was_in_window: bool, is_in_window: bool) -> bool {
    was_in_window && !is_in_window
}

pub fn left_down(this: &Entity<Canvas>, event: &MouseDownEvent, window: &mut Window, cx: &mut App) {
    lose_press(this, cx);
    let at = this.read(cx).in_canvas(event.position);
    let tool = this.update(cx, |canvas, _| {
        canvas.ready()?;
        canvas.press = Some(Press {
            at,
            is_double: event.click_count == 2,
        });
        canvas.tool()
    });
    if let Some((tool, place)) = tool {
        tool.mouse_down(at, event.modifiers, &place, window, cx);
    }
}

pub fn right_down(this: &Entity<Canvas>, event: &MouseDownEvent, cx: &mut App) {
    let tool = this.read(cx).tool();
    if !tool.is_some_and(|(tool, _)| tool.right_down(cx)) {
        this.update(cx, |canvas, _| canvas.start_drag(event));
    }
}

pub fn middle_down(this: &Entity<Canvas>, event: &MouseDownEvent, cx: &mut App) {
    this.update(cx, |canvas, _| canvas.start_drag(event));
}

/// The release can get lost, for example when another window takes over the
/// mouse. The user did not finish then.
fn lose_press(this: &Entity<Canvas>, cx: &mut App) {
    let had_press = this.update(cx, |canvas, _| canvas.press.take().is_some());
    if had_press && let Some((tool, _)) = this.read(cx).tool() {
        tool.cancel(cx);
    }
}

fn mouse_moved(this: &Entity<Canvas>, event: &MouseMoveEvent, window: &mut Window, cx: &mut App) {
    // With several buttons held the event names only one of them, so another
    // button does not mean that this one was released.
    if event.pressed_button.is_none() {
        this.update(cx, |canvas, cx| {
            if canvas.drag.take().is_some() {
                // The cursor still shows the drag.
                cx.notify();
            }
        });
        lose_press(this, cx);
    }
    let at = this.read(cx).in_canvas(event.position);
    if this.update(cx, |canvas, cx| canvas.pan_to(at, cx)) {
        return;
    }
    let canvas = this.read(cx);
    let is_over = canvas
        .hover
        .hitbox
        .as_ref()
        .is_some_and(|hitbox| hitbox.is_hovered(window));
    if !is_over && canvas.press.is_none() {
        tell_mouse_left(this, cx);
        return;
    }
    let Some((tool, place)) = canvas.tool() else {
        return;
    };
    this.update(cx, |canvas, cx| {
        canvas.hover.tool_has_mouse = true;
        // The cursor is only set while drawing.
        cx.notify();
    });
    tool.mouse_move(at, event.modifiers, &place, window, cx);
}

fn mouse_released(this: &Entity<Canvas>, event: &MouseUpEvent, window: &mut Window, cx: &mut App) {
    if event.button == MouseButton::Left {
        left_up(this, event, window, cx);
        return;
    }
    let ended = this.update(cx, |canvas, cx| {
        let ended = canvas.drag.take_if(|drag| drag.button == event.button);
        if ended.is_some() {
            cx.notify();
        }
        ended
    });
    if ended.is_some_and(|drag| !drag.is_panning)
        && let Some((tool, place)) = this.read(cx).tool()
    {
        let at = this.read(cx).in_canvas(event.position);
        tool.right_click(at, &place, window, cx);
    }
}

fn left_up(this: &Entity<Canvas>, event: &MouseUpEvent, window: &mut Window, cx: &mut App) {
    let Some(press) = this.update(cx, |canvas, _| canvas.press.take()) else {
        return;
    };
    let at = this.read(cx).in_canvas(event.position);
    if let Some((tool, place)) = this.read(cx).tool() {
        tool.mouse_up(at, &place, window, cx);
    }
    this.update(cx, |canvas, cx| {
        // Not before the tool is done: it would find the mouse over another
        // part of the picture.
        if press.is_double && is_near(at, press.at) {
            canvas.fit(cx);
        }
        // Also when nothing changed: `check_mouse` waited for the release.
        cx.notify();
    });
}

/// Once each time. Waits for the picture when that is not ready.
fn tell_mouse_left(this: &Entity<Canvas>, cx: &mut App) {
    let canvas = this.read(cx);
    if !canvas.hover.tool_has_mouse {
        return;
    }
    if let Some((tool, _)) = canvas.tool() {
        this.update(cx, |canvas, _| canvas.forget_hover());
        tool.mouse_left(cx);
    }
}

/// No mouse event tells that the mouse left the window, or that something came
/// to lie over the canvas.
fn check_mouse(this: &Entity<Canvas>, window: &mut Window, cx: &mut App) {
    let canvas = this.read(cx);
    if canvas.press.is_some() || canvas.drag.is_some() {
        return;
    }
    let is_over = !canvas.hover.left_window
        && canvas
            .hover
            .hitbox
            .as_ref()
            .is_some_and(|hitbox| hitbox.is_hovered_at(window.mouse_position(), window));
    if !is_over {
        tell_mouse_left(this, cx);
    }
}

/// Call it while painting. A drag goes on outside the canvas, so this listens to
/// the whole window.
pub fn listen(this: &Entity<Canvas>, hitbox: Hitbox, window: &mut Window, cx: &mut App) {
    match this.read(cx).cursor(window, cx) {
        // The mouse may be outside the canvas.
        Some(CursorStyle::ClosedHand) => window.set_window_cursor_style(CursorStyle::ClosedHand),
        Some(style) => window.set_cursor_style(style, &hitbox),
        None => {}
    }

    let is_in_window = window.is_window_hovered();
    let tool_has_mouse = this.update(cx, |canvas, _| {
        let hover = &mut canvas.hover;
        hover.left_window =
            !is_in_window && (hover.left_window || has_left(hover.was_in_window, is_in_window));
        hover.was_in_window = is_in_window;
        hover.hitbox = Some(hitbox);
        hover.tool_has_mouse
    });
    if tool_has_mouse {
        let this = this.clone();
        // Asking for another frame does nothing while this one is drawn.
        window.defer(cx, move |window, cx| check_mouse(&this, window, cx));
    }

    let canvas = this.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture {
            mouse_moved(&canvas, event, window, cx);
        }
    });
    let canvas = this.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture {
            mouse_released(&canvas, event, window, cx);
        }
    });
}
