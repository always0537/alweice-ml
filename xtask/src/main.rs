mod ci;
mod icon;
mod installer;
mod layers;
mod licenses;
mod metadata;
mod modes;
mod release;
mod select;
#[cfg(test)]
mod test_repo;
mod texts;

use std::env;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use sha2::{Digest, Sha256};

const USAGE: &str = "\
Usage: cargo xtask <command>

Commands:
  ci [--all]    Run the checks, stopping at the first failure. Only tests the
                crates that the changes since `origin/main` can affect, or
                with --all every crate
  check-layers  Check which crates depend on which
  check-licenses
                Check that every package in the app has a license we allow, and
                its text
  check-modes   Check that shared code does not name a mode
  check-texts   Check that every text has a Chinese and an English version
  icon          Draw the icon of the program again
  installer <exe> <version> [--fail hash|late]
                Build the installer of a program. With --fail, build one
                that fails on purpose, for the installer test
  release check <tag>
                Check that the commit can be released as this version tag
  release key <file>
                Create a key to sign releases with. The private key goes into
                the file; the public key is printed
  release sums <folder> <version> <hash>
                Write the files that describe the installer in the folder, if
                it has the SHA-256 of the one that was tested
  release sign <folder> <version>
                Sign SHA256SUMS with the private key in UPDATE_SIGNING_KEY";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["ci"] => ci::check(&select::from_changes()),
        ["ci", "--all"] => ci::check(&select::everything()),
        ["check-layers"] => layers::check(),
        ["check-licenses"] => licenses::check(),
        ["check-modes"] => modes::check(),
        ["check-texts"] => texts::check(),
        ["icon"] => icon::write(),
        ["installer", exe, version] => installer::run(exe, version, None),
        ["installer", exe, version, "--fail", kind] => installer::run(exe, version, Some(kind)),
        ["release", "check", tag] => release::check(tag),
        ["release", "key", file] => release::key(file),
        ["release", "sums", folder, version, hash] => release::sums(folder, version, hash),
        ["release", "sign", folder, version] => release::sign(folder, version),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn cargo() -> Result<Command, String> {
    // Cargo sets CARGO to the binary that started xtask. A bare `cargo` could
    // resolve to another toolchain.
    let program = env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
    let mut command = Command::new(program);
    command.current_dir(workspace_root()?);
    Ok(command)
}

fn workspace_root() -> Result<PathBuf, String> {
    let manifest_dir = env::var_os("CARGO_MANIFEST_DIR")
        .ok_or("CARGO_MANIFEST_DIR is not set; run this as `cargo xtask`")?;
    let mut root = PathBuf::from(manifest_dir);
    root.pop();
    Ok(root)
}

fn hex_sha256(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
