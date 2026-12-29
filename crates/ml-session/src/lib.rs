//! The folder that is open: its images, the mode it is labeled in and the
//! current image, and what is saved in it. Knows nothing about the screen.

mod mode;
mod saver;
mod session;
mod writer;

pub use mode::{Fit, Mode, ModeId};
pub use saver::Saver;
pub use session::{Choice, Folder, Job, Next, Prepared, Session};
