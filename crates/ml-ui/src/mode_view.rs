use gpui_kit::{AnyElement, App, Window};
use ml_session::Mode;

/// How a way of labeling looks on screen.
pub trait ModeView: Mode {
    /// The content of the panel on the right.
    fn right_panel(&self, window: &mut Window, cx: &mut App) -> AnyElement;
}
