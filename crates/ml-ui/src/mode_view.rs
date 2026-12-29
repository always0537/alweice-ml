use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{AnyView, App, Entity, Hsla, Keystroke, Window};
use ml_files::ImageFile;
use ml_session::{Mode, Saver};

use crate::canvas::Canvas;
use crate::tool::Tool;

/// How a way of labeling looks on screen. It has no state of its own.
pub trait ModeView: Mode {
    /// Called once each time a folder is opened or the mode changes. The work of
    /// the folder or mode before is dropped by then.
    fn start(&self, desk: Desk, window: &mut Window, cx: &mut App) -> Rc<dyn Work>;
}

/// What a mode gets to work with.
pub struct Desk {
    pub root: PathBuf,
    /// Never empty.
    pub images: Arc<[ImageFile]>,
    /// The folder holds deleted images.
    pub read_only: bool,
    pub saver: Saver,
    pub canvas: Entity<Canvas>,
    /// Call it when `Work::mark` has something else to say.
    pub marks_changed: Rc<dyn Fn(&mut App)>,
}

/// The labeling of one folder in one mode.
///
/// Except in `mark`, nothing of the main window is being updated during a call,
/// so a work can read and update the canvas.
pub trait Work {
    /// This image is the current one now. Also called right after the start.
    fn show(&self, index: usize, window: &mut Window, cx: &mut App);

    /// The thumbnails of these images are on the screen, from top to bottom, so
    /// their labels are wanted first.
    fn see(&self, visible: &[usize], cx: &mut App);

    /// Called once after the start, like `toolbar` and `tool`.
    fn right_panel(&self) -> AnyView;

    fn toolbar(&self) -> Option<AnyView>;

    fn tool(&self) -> Option<Rc<dyn Tool>>;

    /// Called while the thumbnails are drawn.
    fn mark(&self, index: usize, cx: &App) -> Mark;

    /// Whether the key was for the mode. Otherwise the main window gets it.
    fn key(&self, key: &Keystroke, window: &mut Window, cx: &mut App) -> bool;
}

/// What a thumbnail shows of the label.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mark {
    pub boxes: Vec<MarkBox>,
    pub badge: Badge,
}

/// From 0 to 1, as a part of the width or the height of the image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkBox {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub color: Hsla,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Badge {
    #[default]
    None,
    /// A gray dot.
    Empty,
    Count(usize),
}
