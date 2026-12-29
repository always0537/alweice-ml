//! The steps of a release that need more than a line in the workflow.

#[cfg(test)]
mod tests;

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::process::Command;

use ed25519_dalek::SigningKey;
use ed25519_dalek::pkcs8::EncodePrivateKey;
use ed25519_dalek::pkcs8::spki::der::pem::LineEnding;
use ml_update::Source;

use crate::installer::program::check_version_format;
use crate::workspace_root;

pub fn check(tag: &str) -> Result<(), String> {
    check_tag(tag, env!("CARGO_PKG_VERSION"))?;
    check_public_key(Source::current().public_key)?;
    check_commit(&workspace_root()?)
}

fn check_tag(tag: &str, version: &str) -> Result<(), String> {
    check_version_format(version)?;
    if tag == format!("v{version}") {
        Ok(())
    } else {
        Err(format!(
            "the tag `{tag}` is not `v{version}`, but the version in Cargo.toml is {version}"
        ))
    }
}

fn check_public_key(public_key: Option<[u8; 32]>) -> Result<(), String> {
    match public_key {
        Some(_) => Ok(()),
        None => Err(
            "the app has no public key to check updates with; whoever installs \
             this version could never update it automatically"
                .to_string(),
        ),
    }
}

/// Looks at `HEAD` and not at the tag, so that it also works before the tag
/// exists. The workflow checks out the commit of the tag.
fn check_commit(repo: &Path) -> Result<(), String> {
    let output = Command::new("git")
        .current_dir(repo)
        .args(["merge-base", "--is-ancestor", "HEAD", "origin/main"])
        .output()
        .map_err(|error| format!("cannot start git: {error}"))?;
    match output.status.code() {
        Some(0) => Ok(()),
        Some(1) => Err("this commit is not on the `main` branch of origin".to_string()),
        _ => Err(format!(
            "git merge-base ended with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim_end()
        )),
    }
}

pub fn key(file: &str) -> Result<(), String> {
    println!("{}", create_key(Path::new(file))?);
    Ok(())
}

/// Returns the line of code with the public key.
fn create_key(file: &Path) -> Result<String, String> {
    let mut secret = [0; 32];
    getrandom::fill(&mut secret).map_err(|error| format!("cannot get random bytes: {error}"))?;
    let key = SigningKey::from_bytes(&secret);
    let pem = key
        .to_pkcs8_pem(LineEnding::LF)
        .map_err(|_| "cannot encode the private key")?;
    // Replacing a key that is in use would end the updates of every installed app.
    File::create_new(file)
        .and_then(|mut created| created.write_all(pem.as_bytes()))
        .map_err(|error| format!("cannot create {}: {error}", file.display()))?;
    Ok(format!(
        "const PUBLIC_KEY: Option<[u8; 32]> = Some({:?});",
        key.verifying_key().to_bytes()
    ))
}
