mod common;

use std::net::TcpListener;

use common::{Reply, Server};
use ml_update::{Check, Problem, Release, Source, Url, Version, check};

const LATEST: &str = "/releases/latest/download/latest.json";

fn source(url: &str) -> Source {
    Source {
        base: Url::parse(url).unwrap(),
        // `check` only looks whether there is a key.
        public_key: Some([0; 32]),
    }
}

fn check_against(latest: Reply, current: &str) -> Result<Check, Problem> {
    let server = Server::start(vec![(LATEST.to_string(), latest)]);
    check(&source(&server.url), &Version::parse(current).unwrap())
}

fn latest(version: &str) -> Reply {
    Reply::file(format!(r#"{{"version": "{version}"}}"#))
}

fn new(version: &str) -> Check {
    Check::New(Release {
        version: Version::parse(version).unwrap(),
    })
}

#[test]
fn only_a_newer_version_is_an_update() {
    for (published, current, expected) in [
        ("1.2.4", "1.2.3", new("1.2.4")),
        ("1.2.3", "1.2.3", Check::UpToDate),
        ("1.2.2", "1.2.3", Check::UpToDate),
        ("1.10.0", "1.9.0", new("1.10.0")),
    ] {
        assert_eq!(
            check_against(latest(published), current),
            Ok(expected),
            "{published} after {current}"
        );
    }
}

#[test]
fn other_fields_do_not_matter() {
    let latest = Reply::file(r#"{"notes": [1], "version": "2.0.0"}"#);
    assert_eq!(check_against(latest, "1.0.0"), Ok(new("2.0.0")));
}

#[test]
fn nothing_is_asked_without_a_key() {
    let server = Server::start(vec![(LATEST.to_string(), latest("2.0.0"))]);
    let source = Source {
        public_key: None,
        ..source(&server.url)
    };

    assert_eq!(check(&source, &Version::new(1, 0, 0)), Err(Problem::NoKey));
    assert_eq!(server.requests(), Vec::<String>::new());
}

#[test]
fn a_failed_check_is_not_up_to_date() {
    assert_eq!(
        check_against(Reply::status(404), "1.0.0"),
        Err(Problem::NotFound)
    );
    assert_eq!(
        check_against(Reply::status(500), "1.0.0"),
        Err(Problem::Offline("HTTP 500".to_string()))
    );

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let result = check(&source(&url), &Version::new(1, 0, 0));
    assert!(
        matches!(&result, Err(Problem::Offline(reason)) if !reason.is_empty()),
        "{result:?}"
    );
}

#[test]
fn a_strange_answer_is_invalid() {
    let too_long = format!(r#"{{"version": "2.0.0"}}{}"#, " ".repeat(64 * 1024));
    for answer in [
        "",
        "2.0.0",
        r#""2.0.0""#,
        "{}",
        r#"{"version": 2}"#,
        r#"{"version": "1.2"}"#,
        r#"{"version": "1.2.3-beta"}"#,
        r#"{"version": "1.2.3+build"}"#,
        r#"{"version": "../../x"}"#,
        &too_long,
    ] {
        for length in [Some(answer.len() as u64), None] {
            assert_eq!(
                check_against(Reply::file(answer).with_length(length), "1.0.0"),
                Err(Problem::Invalid),
                "{} bytes, length {length:?}: {answer:.40}",
                answer.len()
            );
        }
    }
}

#[test]
fn redirects_are_followed() {
    let server = Server::start(vec![
        (LATEST.to_string(), Reply::redirect("/second")),
        ("/second".to_string(), Reply::redirect("/third")),
        ("/third".to_string(), latest("2.0.0")),
    ]);

    let result = check(&source(&server.url), &Version::new(1, 0, 0));

    assert_eq!(result, Ok(new("2.0.0")));
    assert_eq!(server.requests(), [LATEST, "/second", "/third"]);
}
