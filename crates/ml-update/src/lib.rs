//! Finds a newer version of the app, downloads its installer and makes sure
//! that we published it. The functions wait for the network and the disk, so
//! call them in the background. The caller decides when to update.

mod check;
mod http;
mod problem;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the download that uses this comes next")
)]
mod signature;
mod source;

pub use check::{Check, Release, check};
pub use problem::Problem;
pub use semver::Version;
pub use source::Source;
pub use url::Url;
