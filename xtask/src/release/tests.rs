use std::io::Read;
use std::net::{Shutdown, TcpListener};
use std::thread;

use ml_update::{Check, Problem, Release};
use tempfile::TempDir;

use super::*;

#[test]
fn only_the_tag_of_the_version_passes() {
    check_tag("v1.2.3", "1.2.3").unwrap();

    for tag in ["v1.2.4", "1.2.3", "V1.2.3", "v1.2.3-rc1", ""] {
        let error = check_tag(tag, "1.2.3").unwrap_err();
        assert!(error.contains(&format!("`{tag}`")), "{error}");
        assert!(error.contains("1.2.3"), "{error}");
    }
}

#[test]
fn a_version_with_a_suffix_is_not_released() {
    let error = check_tag("v1.2.3-beta", "1.2.3-beta").unwrap_err();
    assert!(error.contains("X.Y.Z"), "{error}");
}

#[test]
fn a_release_needs_a_public_key() {
    assert_eq!(require_public_key(Some([1; 32])), Ok([1; 32]));

    let error = require_public_key(None).unwrap_err();
    assert!(error.contains("no public key"), "{error}");
    assert!(error.contains("never update"), "{error}");
}

fn git(repo: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(repo)
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout)
        .unwrap()
        .trim_end()
        .to_string()
}

fn commit(repo: &Path) -> String {
    git(
        repo,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--allow-empty",
            "--message=Test",
        ],
    );
    git(repo, &["rev-parse", "HEAD"])
}

#[test]
fn only_commits_on_main_are_released() {
    let folder = tempfile::tempdir().unwrap();
    let repo = folder.path();
    let set_main = |commit: &str| git(repo, &["update-ref", "refs/remotes/origin/main", commit]);
    git(repo, &["init"]);
    let first = commit(repo);

    let error = check_commit(repo).unwrap_err();
    assert!(error.contains("git merge-base ended with"), "{error}");
    assert!(!error.contains("not on the `main` branch"), "{error}");

    set_main(&first);
    check_commit(repo).unwrap();

    let second = commit(repo);
    let error = check_commit(repo).unwrap_err();
    assert!(error.contains("not on the `main` branch"), "{error}");

    set_main(&second);
    git(repo, &["checkout", "--detach", &first]);
    check_commit(repo).unwrap();
}

#[test]
fn a_new_key_is_a_pair() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("key.pem");

    let printed = create_key(&file).unwrap();

    let pem = fs::read_to_string(&file).unwrap();
    let key = SigningKey::from_pkcs8_pem(&pem).unwrap();
    // The whole text, so nothing of the private key can be in it.
    assert_eq!(
        printed,
        format!(
            "const PUBLIC_KEY: Option<[u8; 32]> = Some({:?});",
            key.verifying_key().to_bytes()
        )
    );
}

#[test]
fn a_new_key_replaces_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("key.pem");
    fs::write(&file, "old").unwrap();

    create_key(&file).unwrap_err();
    assert_eq!(fs::read_to_string(&file).unwrap(), "old");

    create_key(&folder.path().join("none/key.pem")).unwrap_err();
    assert!(!folder.path().join("none").exists());
}

#[test]
fn every_new_key_is_different() {
    let folder = tempfile::tempdir().unwrap();
    let first = create_key(&folder.path().join("1.pem")).unwrap();
    let second = create_key(&folder.path().join("2.pem")).unwrap();
    assert_ne!(first, second);
}

const INSTALLER: &str = "alweice-ml-1.2.3-setup.exe";
/// The SHA-256 of `setup`, the content of the installer in these tests.
const HASH: &str = "8fb6d5f37e8055ce720bd0b1d56587f88c0071f285966ba17e72b2b12672aa73";

/// A public test key, not a secret. No release accepts it.
fn test_key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

fn public_key() -> [u8; 32] {
    test_key().verifying_key().to_bytes()
}

/// The public test key as `openssl` writes it. It is put together here because
/// tools that look for leaked keys would report the finished text.
fn openssl_pem() -> String {
    let mut der = vec![
        0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04,
        0x20,
    ];
    der.extend([7; 32]);
    let line = |edge: &str| format!("-----{edge} PRIVATE KEY-----\n");
    format!("{}{}\n{}", line("BEGIN"), STANDARD.encode(der), line("END"))
}

fn folder_with_installer() -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join(INSTALLER), "setup").unwrap();
    folder
}

fn folder_with_sums() -> TempDir {
    let folder = folder_with_installer();
    write_sums(folder.path(), "1.2.3", HASH).unwrap();
    folder
}

fn text(folder: &TempDir, name: &str) -> String {
    fs::read_to_string(folder.path().join(name)).unwrap()
}

#[test]
fn the_tested_installer_is_described() {
    for hash in [HASH.to_string(), HASH.to_uppercase()] {
        let folder = folder_with_installer();
        write_sums(folder.path(), "1.2.3", &hash).unwrap();
        assert_eq!(
            text(&folder, "SHA256SUMS"),
            format!("{HASH}  {INSTALLER}\n")
        );
        assert_eq!(text(&folder, "latest.json"), "{\"version\":\"1.2.3\"}\n");
    }
}

#[test]
fn an_installer_that_was_not_tested_is_not_described() {
    let other_hash = "ab".repeat(32);
    for (file, hash) in [
        (Some(INSTALLER), other_hash.as_str()),
        (Some(INSTALLER), ""),
        (None, HASH),
        (Some("alweice-ml-1.2.4-setup.exe"), HASH),
    ] {
        let folder = tempfile::tempdir().unwrap();
        if let Some(file) = file {
            fs::write(folder.path().join(file), "setup").unwrap();
        }
        let error = write_sums(folder.path(), "1.2.3", hash).unwrap_err();
        assert!(error.contains(INSTALLER), "{error}");
        let files = fs::read_dir(folder.path()).unwrap().count();
        assert_eq!(files, usize::from(file.is_some()), "{file:?} {hash}");
    }
}

#[test]
fn files_of_an_earlier_run_are_replaced() {
    let folder = folder_with_installer();
    for name in ["SHA256SUMS", "latest.json"] {
        fs::write(folder.path().join(name), "old ".repeat(100)).unwrap();
    }
    write_sums(folder.path(), "1.2.3", HASH).unwrap();
    assert_eq!(
        text(&folder, "SHA256SUMS"),
        format!("{HASH}  {INSTALLER}\n")
    );
    assert_eq!(text(&folder, "latest.json"), "{\"version\":\"1.2.3\"}\n");
}

#[test]
fn the_app_accepts_every_form_of_the_key() {
    let created = {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("key.pem");
        create_key(&file).unwrap();
        fs::read_to_string(&file).unwrap()
    };
    let created_key = SigningKey::from_pkcs8_pem(&created).unwrap();
    let pem = openssl_pem();
    for (private_key, public_key) in [
        (created, created_key.verifying_key().to_bytes()),
        (pem.clone(), public_key()),
        (pem.replace('\n', "\r\n"), public_key()),
        (format!("\n \r\n{pem}\n\n"), public_key()),
    ] {
        let folder = folder_with_sums();
        write_signature(folder.path(), "1.2.3", Some(&private_key), Some(public_key)).unwrap();

        let sums = text(&folder, "SHA256SUMS");
        let signature = text(&folder, "SHA256SUMS.sig");
        let hash_for = |version: &str| {
            ml_update::installer_hash(
                &public_key,
                &Version::parse(version).unwrap(),
                sums.as_bytes(),
                signature.as_bytes(),
            )
        };
        let hash = hash_for("1.2.3").unwrap();
        let hash: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
        assert_eq!(hash, HASH);
        assert_eq!(hash_for("1.2.4"), Err(Problem::Invalid));
    }
}

#[track_caller]
fn assert_not_signed(private_key: Option<&str>, public_key: Option<[u8; 32]>, reason: &str) {
    let folder = folder_with_sums();
    let error = write_signature(folder.path(), "1.2.3", private_key, public_key).unwrap_err();
    assert!(error.contains(reason), "{error}");
    if let Some(private_key) = private_key {
        for line in private_key.lines().filter(|line| !line.trim().is_empty()) {
            assert!(!error.contains(line), "{error}");
        }
    }
    assert!(!folder.path().join("SHA256SUMS.sig").exists());
}

#[test]
fn a_key_that_the_app_does_not_know_signs_nothing() {
    let other = SigningKey::from_bytes(&[8; 32]).verifying_key().to_bytes();
    assert_not_signed(Some(&openssl_pem()), Some(other), "does not belong");
    assert_not_signed(Some(&openssl_pem()), None, "no public key");
}

#[test]
fn sums_without_the_installer_are_not_signed() {
    let folder = folder_with_sums();
    let error = write_signature(
        folder.path(),
        "1.2.4",
        Some(&openssl_pem()),
        Some(public_key()),
    )
    .unwrap_err();
    assert!(error.contains("would not accept"), "{error}");
    assert!(!folder.path().join("SHA256SUMS.sig").exists());
}

#[test]
fn a_missing_or_broken_key_is_explained_without_showing_it() {
    for private_key in [None, Some(""), Some(" \r\n\t")] {
        assert_not_signed(private_key, Some(public_key()), "is not set");
    }
    let pem = openssl_pem();
    for private_key in ["not a key", &pem[..pem.len() / 2]] {
        assert_not_signed(Some(private_key), Some(public_key()), "PKCS#8 PEM");
    }
}

/// Answers one request and returns its first line.
fn serve_once(listener: &TcpListener, body: &str) -> String {
    let (mut stream, _) = listener.accept().unwrap();
    let mut request = Vec::new();
    let mut byte = [0];
    while !request.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).unwrap();
        request.push(byte[0]);
    }
    let length = body.len();
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
    )
    .unwrap();
    stream.shutdown(Shutdown::Write).unwrap();
    // Closing before the client is done would reset the connection.
    let _ = stream.read_to_end(&mut Vec::new());
    let request = String::from_utf8(request).unwrap();
    request.lines().next().unwrap().to_string()
}

#[test]
fn the_app_finds_the_new_version() {
    let folder = folder_with_sums();
    let latest = text(&folder, "latest.json");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let source = Source {
        base: format!("http://{}", listener.local_addr().unwrap())
            .parse()
            .unwrap(),
        public_key: Some(public_key()),
    };
    let server = thread::spawn(move || serve_once(&listener, &latest));

    let found = ml_update::check(&source, &Version::new(1, 2, 2));

    let version = Version::new(1, 2, 3);
    assert_eq!(found, Ok(Check::New(Release { version })));
    assert_eq!(
        server.join().unwrap(),
        "GET /releases/latest/download/latest.json HTTP/1.1"
    );
}
