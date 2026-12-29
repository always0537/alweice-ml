use std::fs;

use ed25519_dalek::pkcs8::DecodePrivateKey;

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
    check_public_key(Some([1; 32])).unwrap();

    let error = check_public_key(None).unwrap_err();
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
