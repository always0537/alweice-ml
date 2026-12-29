//! Files on disk: the images in a folder, text files, and what the app
//! remembers between runs. Failures go back to the caller; nothing is logged.

mod json;
mod position;
mod scan;
mod state;
mod text;

pub use position::{read_last_index, write_last_index};
pub use scan::{ImageFile, ScanEnd, scan};
pub use state::{AppState, folder_key, load_state, save_state};
pub use text::{label_path, read_text, write_atomic};
