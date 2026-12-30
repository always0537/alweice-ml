//! Puts the modes into the main window, and knows where the app keeps its files.

pub mod running;
#[cfg(test)]
mod tests;
mod updates;

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::assets::{Assets, icon_assets};
use gpui_kit::prelude::*;
use gpui_kit::{App, AssetSource, Entity, Result, SharedString, Window};
use ml_mode_attr::AttrMode;
use ml_mode_box::BoxMode;
use ml_mode_char::CharMode;
use ml_ui::{Files, MainView, ModeView, Updates};

pub use updates::OnlineUpdates;

icon_assets!(
    MoreIcons,
    [
        ArchiveRestore,
        BrushCleaning,
        Crosshair,
        Eraser,
        Funnel,
        ImageMinus,
        Package,
        RotateCcw,
        Settings,
        Trash,
        Type
    ]
);

/// The icons of the app. GPUI Kit only brings the ones of its own components, and
/// the source with all of its icons would make the program much larger.
pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match MoreIcons.load(path)? {
            Some(icon) => Ok(Some(icon)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut icons = MoreIcons.list(path)?;
        icons.extend(Assets.list(path)?);
        Ok(icons)
    }
}

/// The app suggests the first mode that fits a folder, so the one that fits
/// every folder goes last.
pub fn modes() -> Vec<Arc<dyn ModeView>> {
    vec![Arc::new(AttrMode), Arc::new(CharMode), Arc::new(BoxMode)]
}

/// `app_data` is the value of the environment variable `APPDATA`, and `program` the path
/// of the program that runs. The installer puts the licenses next to it.
pub fn files(app_data: impl Into<PathBuf>, program: &Path) -> Files {
    let app_data = app_data.into();
    Files {
        state: state_file(&app_data),
        settings: settings_file(&app_data),
        licenses: program.with_file_name("THIRD-PARTY-LICENSES.txt"),
    }
}

pub fn state_file(app_data: impl Into<PathBuf>) -> PathBuf {
    app_data.into().join("Alweice-ML").join("state.json")
}

pub fn settings_file(app_data: impl Into<PathBuf>) -> PathBuf {
    app_data.into().join("Alweice-ML").join("settings.json")
}

/// `local_app_data` is the value of the environment variable `LOCALAPPDATA`. The
/// uninstaller removes this folder.
pub fn update_folder(local_app_data: impl Into<PathBuf>) -> PathBuf {
    local_app_data.into().join("Alweice-ML").join("update")
}

pub fn main_view(
    files: Files,
    updates: Arc<dyn Updates>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<MainView> {
    cx.new(|cx| MainView::new(modes(), files, updates, window, cx))
}
