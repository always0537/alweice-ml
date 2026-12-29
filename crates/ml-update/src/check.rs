use std::sync::atomic::AtomicBool;

use semver::Version;
use serde_json::Value;

use crate::http::{Http, Timeouts};
use crate::{Problem, Source};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    UpToDate,
    New(Release),
}

/// The answer is only a hint, because nothing signs it. What proves a release
/// is the signature that the download checks.
pub fn check(source: &Source, current: &Version) -> Result<Check, Problem> {
    if source.public_key.is_none() {
        return Err(Problem::NoKey);
    }
    let http = Http::new(source, Timeouts::default())?;
    let latest = http.small_file(
        "releases/latest/download/latest.json",
        &AtomicBool::new(false),
    )?;
    let version = published_version(&latest).ok_or(Problem::Invalid)?;
    if version > *current {
        Ok(Check::New(Release { version }))
    } else {
        Ok(Check::UpToDate)
    }
}

fn published_version(latest: &[u8]) -> Option<Version> {
    let latest: Value = serde_json::from_slice(latest).ok()?;
    let version = Version::parse(latest.get("version")?.as_str()?).ok()?;
    (version.pre.is_empty() && version.build.is_empty()).then_some(version)
}
