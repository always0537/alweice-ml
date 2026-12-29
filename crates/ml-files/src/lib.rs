//! Files on disk: the images in a folder, text files, and what the app
//! remembers between runs. Failures go back to the caller; nothing is logged.

mod text;

pub use text::{label_path, read_text, write_atomic};
