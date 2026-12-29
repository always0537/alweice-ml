//! Puts the modes into the main window, and knows where the app keeps its state.

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{App, Entity, Window};
use ml_mode_attr::AttrMode;
use ml_mode_box::BoxMode;
use ml_mode_char::CharMode;
use ml_ui::{MainView, ModeView};

/// The app suggests the first mode that fits a folder, so the one that fits
/// every folder goes last.
pub fn modes() -> Vec<Arc<dyn ModeView>> {
    vec![Arc::new(AttrMode), Arc::new(CharMode), Arc::new(BoxMode)]
}

/// `app_data` is the value of the environment variable `APPDATA`.
pub fn state_file(app_data: impl Into<PathBuf>) -> PathBuf {
    app_data.into().join("Alweice-ML").join("state.json")
}

pub fn main_view(state_file: PathBuf, window: &mut Window, cx: &mut App) -> Entity<MainView> {
    cx.new(|cx| MainView::new(modes(), state_file, window, cx))
}
