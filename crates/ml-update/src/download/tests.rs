use std::fs;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use tempfile::tempdir;

use super::{Limits, download_within};
use crate::common::{Reply, Server, installer_path, public_key, release_files};
use crate::http::Timeouts;
use crate::{Problem, Release, Source, Url, Version};

/// The problem of a download whose installer is answered with `reply`.
fn problem_with(limits: Limits, installer: &[u8], reply: Reply) -> Problem {
    let mut files = release_files("1.2.3", installer);
    files.retain(|(path, _)| *path != installer_path("1.2.3"));
    files.push((installer_path("1.2.3"), reply));
    let server = Server::start(files);
    let source = Source {
        base: Url::parse(&server.url).unwrap(),
        public_key: Some(public_key()),
    };
    let release = Release {
        version: Version::new(1, 2, 3),
    };
    let folder = tempdir().unwrap();

    let problem = download_within(
        limits,
        &source,
        &release,
        folder.path(),
        &AtomicBool::new(false),
        &|_, _| {},
    )
    .unwrap_err();

    assert!(server.requests().contains(&installer_path("1.2.3")));
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
    problem
}

#[test]
fn an_endless_installer_is_invalid() {
    let limits = Limits {
        installer_bytes: 100_000,
        ..Limits::default()
    };
    let installer = vec![1; 100_001];
    // Only the limit can end this: the server never says that it is done.
    let reply = Reply::file(installer.clone())
        .with_length(None)
        .then_silent();

    assert_eq!(problem_with(limits, &installer, reply), Problem::Invalid);
}

#[test]
fn a_silent_server_is_offline() {
    let limits = Limits {
        timeouts: Timeouts {
            silence: Duration::from_secs(1),
            ..Timeouts::default()
        },
        ..Limits::default()
    };
    let reply = Reply::file("only the start")
        .with_length(Some(1000))
        .then_silent();

    let problem = problem_with(limits, &[1; 1000], reply);

    assert!(
        matches!(&problem, Problem::Offline(reason) if !reason.is_empty()),
        "{problem:?}"
    );
}
