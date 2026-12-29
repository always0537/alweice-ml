//! The steps of a release that need more than a line in the workflow.

#[cfg(test)]
mod tests;
#[cfg(test)]
mod workflow_tests;

use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::process::Command;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::pkcs8::spki::der::pem::LineEnding;
use ed25519_dalek::pkcs8::{DecodePrivateKey, EncodePrivateKey};
use ed25519_dalek::{Signer, SigningKey};
use ml_update::{Source, Version};
use serde_json::json;

use crate::installer::program::check_version_format;
use crate::{hex_sha256, workspace_root};

pub fn check(tag: &str) -> Result<(), String> {
    check_tag(tag, env!("CARGO_PKG_VERSION"))?;
    require_public_key(Source::current().public_key)?;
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

fn require_public_key(public_key: Option<[u8; 32]>) -> Result<[u8; 32], String> {
    public_key.ok_or_else(|| {
        "the app has no public key to check updates with; whoever installs \
         this version could never update it automatically"
            .to_string()
    })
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

pub fn sums(folder: &str, version: &str, tested_hash: &str) -> Result<(), String> {
    write_sums(Path::new(folder), version, tested_hash)
}

fn write_sums(folder: &Path, version: &str, tested_hash: &str) -> Result<(), String> {
    let name = ml_update::installer_name(&parse_version(version)?);
    let hash = hex_sha256(&read(&folder.join(&name))?);
    if !hash.eq_ignore_ascii_case(tested_hash) {
        return Err(format!(
            "{name} has the SHA-256 {hash}, but the tested installer has `{tested_hash}`"
        ));
    }
    write(
        &folder.join("latest.json"),
        &format!("{}\n", json!({ "version": version })),
    )?;
    write(&folder.join("SHA256SUMS"), &format!("{hash}  {name}\n"))
}

/// The workflow starts the program without cargo, so nothing here may need
/// `workspace_root`.
pub fn sign(folder: &str, version: &str) -> Result<(), String> {
    // The error of `var` is dropped because it can contain the value.
    let private_key = env::var("UPDATE_SIGNING_KEY").ok();
    write_signature(
        Path::new(folder),
        version,
        private_key.as_deref(),
        Source::current().public_key,
    )
}

fn write_signature(
    folder: &Path,
    version: &str,
    private_key: Option<&str>,
    public_key: Option<[u8; 32]>,
) -> Result<(), String> {
    let version = parse_version(version)?;
    let public_key = require_public_key(public_key)?;
    let key = parse_private_key(private_key)?;
    if key.verifying_key().to_bytes() != public_key {
        return Err("UPDATE_SIGNING_KEY does not belong to the public key in the app".to_string());
    }
    let sums = read(&folder.join("SHA256SUMS"))?;
    let signature = key.sign(&ml_update::signed_message(&version, &sums));
    let signature = format!("{}\n", STANDARD.encode(signature.to_bytes()));
    ml_update::installer_hash(&public_key, &version, &sums, signature.as_bytes())
        .map_err(|_| format!("the app would not accept SHA256SUMS for version {version}"))?;
    write(&folder.join("SHA256SUMS.sig"), &signature)
}

/// No message may contain any part of the text.
fn parse_private_key(text: Option<&str>) -> Result<SigningKey, String> {
    let text = text
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .ok_or("UPDATE_SIGNING_KEY is not set")?;
    SigningKey::from_pkcs8_pem(text).map_err(|_| {
        "UPDATE_SIGNING_KEY is not an Ed25519 private key in the PKCS#8 PEM format".to_string()
    })
}

fn parse_version(text: &str) -> Result<Version, String> {
    check_version_format(text)?;
    Version::parse(text).map_err(|error| format!("cannot read the version `{text}`: {error}"))
}

fn read(file: &Path) -> Result<Vec<u8>, String> {
    fs::read(file).map_err(|error| format!("cannot read {}: {error}", file.display()))
}

fn write(file: &Path, content: &str) -> Result<(), String> {
    fs::write(file, content).map_err(|error| format!("cannot write {}: {error}", file.display()))
}
