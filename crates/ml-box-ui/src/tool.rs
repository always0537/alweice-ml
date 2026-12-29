use gpui_kit::{App, CursorStyle, Modifiers, Window};
use ml_ui::view::Point;
use ml_ui::{Place, Tool};

use crate::board::Board;
use crate::gesture::Gesture;
use crate::paint::paint;
use crate::scene::shapes;

pub struct BoxTool(pub Board);

impl Tool for BoxTool {
    fn draw(&self, place: &Place, window: &mut Window, cx: &mut App) {
        let shapes = self.0.look(place, cx, shapes);
        paint(shapes, place.area, window, cx);
    }

    fn mouse_down(
        &self,
        at: Point,
        modifiers: Modifiers,
        place: &Place,
        _: &mut Window,
        cx: &mut App,
    ) {
        self.0.hear(place, cx, |gesture, picture| {
            gesture.mouse_down(at, modifiers.control, picture)
        });
    }

    fn mouse_move(
        &self,
        at: Point,
        modifiers: Modifiers,
        place: &Place,
        _: &mut Window,
        cx: &mut App,
    ) {
        self.0.hear(place, cx, |gesture, picture| {
            gesture.mouse_move(at, modifiers.control, picture);
            None
        });
    }

    fn mouse_up(&self, at: Point, place: &Place, _: &mut Window, cx: &mut App) {
        self.0
            .hear(place, cx, |gesture, picture| gesture.mouse_up(at, picture));
    }

    fn right_down(&self, cx: &mut App) -> bool {
        self.0.tell(cx, Gesture::right_down)
    }

    fn right_click(&self, at: Point, place: &Place, _: &mut Window, cx: &mut App) {
        self.0.hear(place, cx, |gesture, picture| {
            gesture.right_click(at, picture)
        });
    }

    fn cancel(&self, cx: &mut App) {
        self.0.tell(cx, Gesture::cancel);
    }

    fn mouse_left(&self, cx: &mut App) {
        self.0.tell(cx, Gesture::mouse_left);
    }

    fn cursor(&self, at: Point, modifiers: Modifiers, place: &Place, cx: &App) -> CursorStyle {
        self.0.look(place, cx, |gesture, picture| {
            gesture.cursor(at, modifiers.control, picture)
        })
    }
}
