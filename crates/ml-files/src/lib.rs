//! Files on disk: the images in a folder, text files, and what the app
//! remembers between runs. Failures go back to the caller; nothing is logged.

mod class_settings;
mod conf;
mod deleted;
mod elapsed;
mod json;
mod pack;
mod position;
mod scan;
mod settings;
mod state;
mod text;

pub use class_settings::{ClassSettings, read_class_settings, write_class_settings};
pub use deleted::{Deleted, MoveProblem, Restored, delete_image, restore_image};
pub use elapsed::{add_elapsed, read_elapsed};
pub use pack::{PackEnd, pack};
pub use position::{read_last_index, write_last_index};
pub use scan::{ImageFile, ScanEnd, scan};
pub use settings::{Settings, load_settings, save_language, save_shortcuts};
pub use state::{AppState, folder_key, load_state, save_state};
pub use text::{label_path, read_text, write_atomic};
