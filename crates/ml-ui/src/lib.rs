//! What the app draws.

mod canvas;
mod loaded;
mod main_view;
mod mode_view;
mod preload;
mod texts;
mod thumbnails;
mod tool;
pub mod view;

pub use canvas::Canvas;
pub use main_view::MainView;
pub use mode_view::{Badge, Desk, Mark, MarkBox, ModeView, Work};
pub use tool::{Place, Tool};
