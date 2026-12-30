use gpui_kit::{App, Bounds, CursorStyle, Modifiers, Pixels, Window};

use crate::view::{Point, View};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub view: View,
    pub image: (u32, u32),
    pub area: Bounds<Pixels>,
}

pub trait Tool {
    fn draw(&self, place: &Place, window: &mut Window, cx: &mut App);

    fn mouse_down(
        &self,
        at: Point,
        modifiers: Modifiers,
        place: &Place,
        window: &mut Window,
        cx: &mut App,
    );

    fn mouse_move(
        &self,
        at: Point,
        modifiers: Modifiers,
        place: &Place,
        window: &mut Window,
        cx: &mut App,
    );

    fn mouse_up(&self, at: Point, place: &Place, window: &mut Window, cx: &mut App);

    fn right_down(&self, cx: &mut App) -> bool;

    fn right_click(&self, at: Point, place: &Place, window: &mut Window, cx: &mut App);

    fn cancel(&self, cx: &mut App);

    fn mouse_left(&self, cx: &mut App);

    fn cursor(&self, at: Point, modifiers: Modifiers, place: &Place, cx: &App) -> CursorStyle;
}
