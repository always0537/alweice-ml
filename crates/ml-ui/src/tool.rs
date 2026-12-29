use gpui_kit::{App, Bounds, CursorStyle, Modifiers, Pixels, Window};

use crate::view::{Point, View};

/// Where the picture is while a tool is used.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub view: View,
    /// The size in the file.
    pub image: (u32, u32),
    /// The canvas, in window coordinates.
    pub area: Bounds<Pixels>,
}

/// What a mode does with the mouse on the canvas and draws over the picture.
///
/// `at` is in canvas coordinates. Nothing is called before the picture is ready,
/// except that `cancel` for one picture may come when the next is on its way.
/// Neither the canvas nor the main view is being updated during a call, so a tool
/// can read the canvas, and it notifies the canvas when it looks different.
pub trait Tool {
    /// Over the picture. Cut off at the edge of the canvas.
    fn draw(&self, place: &Place, window: &mut Window, cx: &mut App);

    /// The left button. Moves and the release follow even outside the canvas.
    fn mouse_down(
        &self,
        at: Point,
        modifiers: Modifiers,
        place: &Place,
        window: &mut Window,
        cx: &mut App,
    );

    /// Not called while the picture is being panned.
    fn mouse_move(
        &self,
        at: Point,
        modifiers: Modifiers,
        place: &Place,
        window: &mut Window,
        cx: &mut App,
    );

    fn mouse_up(&self, at: Point, place: &Place, window: &mut Window, cx: &mut App);

    /// `true` keeps the right button: no panning and no `right_click`.
    fn right_down(&self, cx: &mut App) -> bool;

    /// The right button was released without panning.
    fn right_click(&self, at: Point, place: &Place, window: &mut Window, cx: &mut App);

    /// What was going on does not count.
    fn cancel(&self, cx: &mut App);

    /// The mouse left the canvas or the window.
    fn mouse_left(&self, cx: &mut App);

    fn cursor(&self, at: Point, modifiers: Modifiers, place: &Place, cx: &App) -> CursorStyle;
}
