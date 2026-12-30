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

pub trait ModeView: Mode {
    fn start(&self, desk: Desk, window: &mut Window, cx: &mut App) -> Rc<dyn Work>;

    fn commands(&self) -> &'static [Command];

    fn fixed_keys(&self) -> &'static [&'static str];

    fn key_note(&self) -> Option<&'static str> {
        None
    }
}

pub struct Desk {
    pub root: PathBuf,
    pub images: Arc<[ImageFile]>,
    pub removed: Vec<usize>,
    pub read_only: bool,
    pub saver: Saver,
    pub canvas: Entity<Canvas>,
    pub marks_changed: Rc<dyn Fn(&mut App)>,
    #[allow(clippy::type_complexity)]
    pub list_only: Rc<dyn Fn(Option<Vec<usize>>, &mut App)>,
    pub elapsed: Rc<dyn Fn(&App) -> Duration>,
}

pub trait Work {
    fn show(&self, index: usize, window: &mut Window, cx: &mut App);

    fn see(&self, visible: &[usize], cx: &mut App);

    fn removed(&self, index: usize, cx: &mut App);

    fn returned(&self, index: usize, cx: &mut App);

    fn added(&self, images: Arc<[ImageFile]>, cx: &mut App);

    fn right_panel(&self) -> AnyView;

    fn toolbar(&self) -> Option<AnyView>;

    fn filter_panel(&self) -> Option<AnyView> {
        None
    }

    fn tool(&self) -> Option<Rc<dyn Tool>>;

    fn mark(&self, index: usize, cx: &App) -> Mark;

    fn key(&self, key: &Keystroke, window: &mut Window, cx: &mut App) -> bool;

    fn takes_key(&self, _key: &str, _: &App) -> bool {
        false
    }

    fn toggle_filter(&self, _: &mut App) -> bool {
        false
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mark {
    pub boxes: Vec<MarkBox>,
    pub badge: Badge,
}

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
    Empty,
    Count(usize),
}
