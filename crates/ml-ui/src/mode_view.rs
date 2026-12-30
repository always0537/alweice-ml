use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{AnyView, App, Entity, Hsla, Keystroke, Window};
use ml_files::ImageFile;
use ml_session::{Mode, Saver};

use crate::canvas::Canvas;
use crate::keys::Command;
use crate::tool::Tool;

/// How a way of labeling looks on screen. It has no state of its own.
pub trait ModeView: Mode {
    /// Called once each time a folder is opened or the mode changes. The work of
    /// the folder or mode before is dropped by then.
    fn start(&self, desk: Desk, window: &mut Window, cx: &mut App) -> Rc<dyn Work>;

    /// What the user can do in this mode, also what the main window does.
    fn commands(&self) -> &'static [Command];

    /// The ones of `keys::FIXED_KEYS` that only do something in this mode.
    fn fixed_keys(&self) -> &'static [&'static str];

    /// What the user should know when choosing keys for this mode.
    fn key_note(&self) -> Option<&'static str> {
        None
    }
}

/// What a mode gets to work with.
pub struct Desk {
    pub root: PathBuf,
    /// Never empty.
    pub images: Arc<[ImageFile]>,
    /// The ones of `images` that were deleted since the folder was opened. Their
    /// labels must not be read or edited.
    pub removed: Vec<usize>,
    /// The folder holds deleted images.
    pub read_only: bool,
    pub saver: Saver,
    pub canvas: Entity<Canvas>,
    /// Call it when `Work::mark` has something else to say.
    pub marks_changed: Rc<dyn Fn(&mut App)>,
    /// Lists only these images, or all of them for `None`. Can be called at any
    /// time, also while the user looks at the deleted images; it takes effect a
    /// little later.
    #[allow(clippy::type_complexity)]
    pub list_only: Rc<dyn Fn(Option<Vec<usize>>, &mut App)>,
    /// The time spent on this folder so far.
    pub elapsed: Rc<dyn Fn(&App) -> Duration>,
}

/// The labeling of one folder in one mode.
///
/// Except in `mark` and `takes_key`, nothing of the main window is being updated during a call,
/// so a work can read and update the canvas.
pub trait Work {
    /// This image is the current one now. Also called right after the start.
    fn show(&self, index: usize, window: &mut Window, cx: &mut App);

    /// The thumbnails of these images are on the screen, from top to bottom, so
    /// their labels are wanted first.
    fn see(&self, visible: &[usize], cx: &mut App);

    /// The files of this image are about to be moved away. From now on nothing may
    /// edit its label: that would write the file again. Like `returned`, it can be
    /// called twice in a row.
    fn removed(&self, index: usize, cx: &mut App);

    /// The files of a removed image are back, or were never moved. Its label has to
    /// be read again.
    fn returned(&self, index: usize, cx: &mut App);

    /// There are more images now. `images` begins with the ones known so far.
    fn added(&self, images: Arc<[ImageFile]>, cx: &mut App);

    /// Called once after the start, like `toolbar` and `tool`.
    fn right_panel(&self) -> AnyView;

    fn toolbar(&self) -> Option<AnyView>;

    /// Between the canvas and the right panel, for a mode with a filter that needs the
    /// room. The view draws nothing and takes no width while the panel is closed. Also
    /// called once after the start.
    fn filter_panel(&self) -> Option<AnyView> {
        None
    }

    fn tool(&self) -> Option<Rc<dyn Tool>>;

    /// Called while the thumbnails are drawn.
    fn mark(&self, index: usize, cx: &App) -> Mark;

    /// Whether the key was for the mode. Otherwise the main window gets it.
    fn key(&self, key: &Keystroke, window: &mut Window, cx: &mut App) -> bool;

    /// Whether `key` would say so now, for a key that is pressed without others. Called
    /// while the toolbar is drawn, so like `mark` it cannot read the main window.
    fn takes_key(&self, _key: &str, _: &App) -> bool {
        false
    }

    /// Opens or closes the filter panel. Returns whether there is one.
    fn toggle_filter(&self, _: &mut App) -> bool {
        false
    }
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
