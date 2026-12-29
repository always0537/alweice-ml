#[cfg(test)]
mod tests;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature, VerifyingKey};
use semver::Version;

use crate::Problem;

pub fn installer_name(version: &Version) -> String {
    format!("alweice-ml-{version}-setup.exe")
}

/// What the signature of `sums` is made for. The version is part of it, so the
/// files of an old release cannot pass for a new one.
pub fn signed_message(version: &Version, sums: &[u8]) -> Vec<u8> {
    let mut message = format!("alweice-ml release v{version}\n").into_bytes();
    message.extend_from_slice(sums);
    message
}

/// The SHA-256 that the installer of `version` must have. `sums` is not read
/// before its signature is found to be ours.
pub fn installer_hash(
    public_key: &[u8; 32],
    version: &Version,
    sums: &[u8],
    signature: &[u8],
) -> Result<[u8; 32], Problem> {
    verify(public_key, version, sums, signature).ok_or(Problem::Invalid)?;
    find_hash(sums, &installer_name(version)).ok_or(Problem::Invalid)
}

fn verify(public_key: &[u8; 32], version: &Version, sums: &[u8], signature: &[u8]) -> Option<()> {
    let key = VerifyingKey::from_bytes(public_key).ok()?;
    let signature = STANDARD.decode(signature.trim_ascii()).ok()?;
    let signature = Signature::from_slice(&signature).ok()?;
    // Not `verify`: with a weak key it accepts forged signatures.
    key.verify_strict(&signed_message(version, sums), &signature)
        .ok()
}

fn find_hash(sums: &[u8], file: &str) -> Option<[u8; 32]> {
    let mut hashes = std::str::from_utf8(sums)
        .ok()?
        .split('\n')
        .filter_map(|line| line.split_once("  "))
        .filter(|(_, name)| *name == file)
        .map(|(hash, _)| hash);
    let hash = hashes.next()?;
    if hashes.next().is_some() {
        return None;
    }
    parse_hash(hash)
}

fn parse_hash(text: &str) -> Option<[u8; 32]> {
    // `from_str_radix` would also take a sign.
    if text.len() != 64 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let mut hash = [0; 32];
    for (index, byte) in hash.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).ok()?;
    }
    Some(hash)
}
