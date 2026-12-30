//! Publishes an installer on this computer only, for the test of a whole update:
//! `update-server <version> <installer> <file for the address>`. It signs with a test key
//! that everybody knows and no released app accepts. The test ends this process.

use std::env;
use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::thread;

#[path = "../../../../crates/ml-update/tests/common/mod.rs"]
mod common;

use common::{Reply, Server, release_files};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [version, installer, address_file] = args.as_slice() else {
        return Err("usage: update-server <version> <installer> <file for the address>".into());
    };
    let mut replies = release_files(version, &fs::read(installer)?);
    replies.push((
        "/releases/latest/download/latest.json".to_string(),
        Reply::file(format!(r#"{{"version": "{version}"}}"#)),
    ));
    let server = Server::start(replies);

    // The test reads the file as soon as it is there, so it has to be complete then.
    let unfinished = PathBuf::from(format!("{address_file}.part"));
    fs::write(&unfinished, &server.url)?;
    fs::rename(unfinished, address_file)?;
    loop {
        thread::park();
    }
}
