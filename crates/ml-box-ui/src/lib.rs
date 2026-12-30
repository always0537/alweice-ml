mod board;
mod classes;
mod colors;
mod edit;
mod filter;
mod filter_menu;
mod gesture;
mod keys;
mod marks;
mod options;
mod overview;
mod paint;
mod panel;
mod picker;
mod scene;
mod settings;
mod settings_dialog;
mod shape;
mod statistics;
mod tag;
mod texts;
mod tool;
mod toolbar;
mod work;

use ml_ui::keys::Command;

pub use work::{BoxWork, Characters};

pub const COMMANDS: &[Command] = &Command::ALL;

pub const FIXED_KEYS: &[&str] = &["g", "h"];
