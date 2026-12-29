//! The folder that is open: its images, the mode it is labeled in and the
//! current image. Knows nothing about the screen.

mod mode;
mod session;
mod writer;

pub use mode::{Fit, Mode, ModeId};
pub use session::{Choice, Folder, Job, Next, Prepared, Session};
