use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signer, SigningKey};
use semver::Version;

use super::{find_hash, installer_hash, verify};
use crate::Problem;

const SUMS: &[u8] = b"abc  x\n";
/// Made for `SUMS` and version 1.2.3 with the key of `test_key`.
const SIGNATURE: &str =
    "lh2Dz5oUzlZZlQ4vCGnzTjC3s3slcShLxkS7MVZL8dfYLfKYdm+Ws2WsQ/wN69dT5A0J28qjpiUK7lVMM9WZCg==";
const FILE: &str = "alweice-ml-1.2.3-setup.exe";

/// A public test key, not a secret. No release accepts it.
fn test_key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

fn version(text: &str) -> Version {
    Version::parse(text).unwrap()
}

fn sign(key: &SigningKey, version: &str, sums: &[u8]) -> Vec<u8> {
    let message = [format!("alweice-ml release v{version}\n").as_bytes(), sums].concat();
    STANDARD.encode(key.sign(&message).to_bytes()).into_bytes()
}

fn is_valid(version_text: &str, sums: &[u8], signature: &[u8]) -> bool {
    let key = test_key().verifying_key().to_bytes();
    verify(&key, &version(version_text), sums, signature).is_some()
}

#[test]
fn our_signature_is_valid() {
    assert!(is_valid("1.2.3", SUMS, SIGNATURE.as_bytes()));
    assert!(is_valid(
        "1.2.3",
        SUMS,
        format!("{SIGNATURE}\r\n").as_bytes()
    ));
}

#[test]
fn any_other_signature_is_invalid() {
    let mut changed = STANDARD.decode(SIGNATURE).unwrap();
    changed[10] ^= 1;
    let changed = STANDARD.encode(changed);
    let short = STANDARD.encode([1; 63]);
    let long = STANDARD.encode([1; 65]);
    let other_key = sign(&SigningKey::from_bytes(&[8; 32]), "1.2.3", SUMS);

    assert!(!is_valid("1.2.3", b"abd  x\n", SIGNATURE.as_bytes()));
    assert!(!is_valid("1.2.4", SUMS, SIGNATURE.as_bytes()));
    for signature in [
        changed.as_bytes(),
        &other_key,
        b"this is not base64!",
        b"",
        short.as_bytes(),
        long.as_bytes(),
    ] {
        assert!(!is_valid("1.2.3", SUMS, signature), "{signature:?}");
    }
}

#[test]
fn a_weak_key_accepts_nothing() {
    let signature = STANDARD.encode([0; 64]);
    for content in 0..64_u8 {
        let valid = verify(
            &[0; 32],
            &version("1.2.3"),
            &[content],
            signature.as_bytes(),
        );
        assert_eq!(valid, None, "content {content}");
    }
}

#[test]
fn the_hash_is_the_one_of_the_installer() {
    let lower = "ab".repeat(32);
    let other = "cd".repeat(32);
    for hash in [lower.clone(), lower.to_uppercase()] {
        let sums = format!("{other}  notes.txt\n{hash}  {FILE}\n");
        assert_eq!(find_hash(sums.as_bytes(), FILE), Some([0xab; 32]));
    }
}

#[test]
fn unclear_sums_have_no_hash() {
    let hash = "ab".repeat(32);
    for sums in [
        String::new(),
        format!("{hash}  notes.txt\n"),
        format!("{hash}  old-{FILE}\n"),
        format!("{hash}  {FILE}\n{hash}  {FILE}\n"),
        format!("{}  {FILE}\n", &hash[1..]),
        format!("{hash}a  {FILE}\n"),
        format!("{}  {FILE}\n", "zz".repeat(32)),
        format!("{}  {FILE}\n", "+a".repeat(32)),
    ] {
        assert_eq!(find_hash(sums.as_bytes(), FILE), None, "{sums}");
    }
    let not_utf8 = [format!("{hash}  {FILE}\n").as_bytes(), b"\xff"].concat();
    assert_eq!(find_hash(&not_utf8, FILE), None);
}

#[test]
fn the_hash_is_only_given_with_a_valid_signature() {
    let key = test_key();
    let public_key = key.verifying_key().to_bytes();
    let version = version("1.2.3");
    let good = format!("{}  {FILE}\n", "ab".repeat(32));
    let bad = "no installer here\n";
    let hash_of = |sums: &str, signature: &[u8]| {
        installer_hash(&public_key, &version, sums.as_bytes(), signature)
    };

    assert_eq!(
        hash_of(&good, &sign(&key, "1.2.3", good.as_bytes())),
        Ok([0xab; 32])
    );
    assert_eq!(hash_of(&good, SIGNATURE.as_bytes()), Err(Problem::Invalid));
    assert_eq!(
        hash_of(bad, &sign(&key, "1.2.3", bad.as_bytes())),
        Err(Problem::Invalid)
    );
}
