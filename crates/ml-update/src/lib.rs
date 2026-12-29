//! Finds a newer version of the app, downloads its installer and makes sure
//! that we published it. The functions wait for the network and the disk, so
//! call them in the background. The caller decides when to update.
//!
//! The tool that makes a release uses the functions for signatures too, so what
//! it signs is what the app accepts.

mod check;
#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod common;
mod download;
mod http;
mod installer;
mod old_downloads;
mod problem;
mod signature;
mod source;

pub use check::{Check, Release, check};
pub use download::download;
pub use installer::Installer;
pub use problem::Problem;
pub use semver::Version;
pub use signature::{installer_hash, installer_name, signed_message};
pub use source::Source;
pub use url::Url;
