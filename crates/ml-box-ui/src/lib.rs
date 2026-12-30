//! Draws boxes on the picture and lets the user change them. Every mode whose
//! labels are boxes uses it, so it does not know which mode it works for.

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

pub use work::{BoxWork, Characters};
