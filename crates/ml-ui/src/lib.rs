//! What the app draws.

#[cfg(test)]
extern crate self as ml_ui;

mod canvas;
pub mod colors;
pub mod dialog;
mod filter;
pub mod keys;
mod labels;
mod language;
mod loaded;
mod locked_panel;
mod main_view;
mod mode_view;
mod preload;
mod settings;
pub mod statistics;
mod texts;
mod thumbnails;
mod tool;
mod totals;
mod updates;
pub mod view;

pub use canvas::Canvas;
pub use filter::{Filter, Matches};
pub use labels::Labels;
pub use language::{Language, language, plural, set_language, text, with_key};
pub use locked_panel::LockedPanel;
pub use main_view::{Files, MainView, show_notice};
/// Part of what a `Work` is told.
pub use ml_files::ImageFile;
/// Part of what an `Updates` tells.
pub use ml_update::{Check, Problem, Release, Version};
pub use mode_view::{Badge, Desk, Mark, MarkBox, ModeView, Work};
pub use tool::{Place, Tool};
pub use totals::{Count, Totals};
pub use updates::{Start, Updates};
