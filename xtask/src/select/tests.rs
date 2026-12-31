use std::fs;
use std::path::Component;

use super::*;
use crate::modes::collect_rust_files;
use crate::test_repo;

fn select_in_this_repo(changed: &[&str]) -> Selection {
    let changed: Vec<String> = changed.iter().copied().map(String::from).collect();
    select(
        &changed,
        &crates(&metadata(&["--no-deps"]).unwrap()).unwrap(),
    )
}

fn tested(changed: &[&str]) -> Vec<String> {
    match select_in_this_repo(changed) {
        Selection::Crates { names, .. } => names,
        Selection::Everything { reason } => panic!("{changed:?}: everything, because {reason}"),
    }
}

fn reason(changed: &[&str]) -> String {
    match select_in_this_repo(changed) {
        Selection::Everything { reason } => reason,
        Selection::Crates { names, .. } => panic!("{changed:?}: only {names:?}"),
    }
}

#[test]
fn a_mode_is_tested_without_the_others() {
    let changed = ["crates/ml-mode-attr/src/lib.rs"];

    assert_eq!(tested(&changed), ["ml-app", "ml-mode-attr", "xtask"]);
    assert_eq!(
        select_in_this_repo(&changed).describe(),
        "testing ml-mode-attr (changed), ml-app, xtask (always)"
    );
}

#[test]
fn everything_that_uses_a_crate_is_tested() {
    assert_eq!(
        tested(&["crates/ml-session/tests/session/main.rs"]),
        [
            "ml-app",
            "ml-box-ui",
            "ml-mode-attr",
            "ml-mode-box",
            "ml-mode-char",
            "ml-session",
            "ml-ui",
            "xtask"
        ]
    );
    assert_eq!(
        select_in_this_repo(&["crates/ml-box-ui/src/lib.rs"]).describe(),
        "testing ml-box-ui (changed), ml-mode-box, ml-mode-char (use it), ml-app, xtask (always)"
    );
}

#[test]
fn an_optional_dependency_counts_as_use() {
    let tested = tested(&["crates/ml-update/src/lib.rs"]);

    assert!(
        tested.contains(&"installer-test-app".to_string()),
        "{tested:?}"
    );
}

#[test]
fn some_files_belong_to_no_crate() {
    let changed = [
        "AGENTS.md",
        "LICENSE",
        ".gitignore",
        "docs/release.md",
        ".github/workflows/installer.yml",
        "installer/alweice-ml.iss",
    ];

    assert_eq!(tested(&changed), ALWAYS);
    assert_eq!(tested(&[]), ALWAYS);
    assert_eq!(
        select_in_this_repo(&changed).describe(),
        "testing ml-app, xtask (always): no crate changed"
    );
}

#[test]
fn the_test_app_of_the_installer_is_a_crate() {
    assert_eq!(
        tested(&["installer/test-app/src/main.rs"]),
        ["installer-test-app", "ml-app", "xtask"]
    );
}

#[test]
fn some_changes_test_everything() {
    for path in [
        "Cargo.toml",
        "Cargo.lock",
        "crates/ml-mode-attr/Cargo.toml",
        "rust-toolchain.toml",
        ".cargo/config.toml",
        ".config/nextest.toml",
        ".github/workflows/ci.yml",
        "xtask/src/main.rs",
        "xtask/src/metadata.rs",
        "xtask/src/ci.rs",
        "xtask/src/ci/tests.rs",
        "xtask/src/select.rs",
        "xtask/src/select/tests.rs",
    ] {
        let changed = ["crates/ml-mode-attr/src/lib.rs", path];
        assert_eq!(reason(&changed), format!("{path} changed"));
    }
    for path in [
        "crates/ml-deleted/src/lib.rs",
        "new-folder/file",
        "new-file",
    ] {
        assert_eq!(
            reason(&[path]),
            format!("{path} changed, which belongs to no crate")
        );
    }
}

#[test]
fn cargo_gets_the_selected_crates() {
    let attr = select_in_this_repo(&["crates/ml-mode-attr/src/lib.rs"]);
    assert_eq!(
        attr.cargo_args(),
        [
            "--package",
            "ml-app",
            "--package",
            "ml-mode-attr",
            "--package",
            "xtask"
        ]
    );
    assert_eq!(everything().cargo_args(), ["--workspace"]);
    assert_eq!(everything().describe(), "testing everything: --all");
}

#[test]
fn github_tests_everything_unless_it_gives_a_base() {
    let base = || Some("HEAD^1".to_string());
    for on_github in [true, false] {
        assert_eq!(start(base(), on_github), Start::Since("HEAD^1".to_string()));
    }
    for empty in [None, Some(String::new())] {
        assert_eq!(
            start(empty.clone(), true),
            Start::Everything("ML_TEST_BASE is not set".to_string())
        );
        assert_eq!(start(empty, false), Start::SinceMain);
    }
}

#[test]
fn every_kind_of_change_since_the_base_counts() {
    let folder = tempfile::tempdir().unwrap();
    let repo = folder.path();
    let write = |name: &str, content: &str| fs::write(repo.join(name), content).unwrap();
    test_repo::git(repo, &["init"]);
    write(".gitignore", "ignored\n");
    for name in ["same", "edited", "deleted", "old-name"] {
        write(name, name);
    }
    test_repo::git(repo, &["add", "."]);
    let base = test_repo::commit(repo);
    test_repo::git(repo, &["update-ref", "refs/remotes/origin/main", &base]);

    write("committed", "");
    test_repo::git(repo, &["mv", "old-name", "new-name"]);
    test_repo::git(repo, &["add", "."]);
    test_repo::commit(repo);
    write("edited", "again");
    fs::remove_file(repo.join("deleted")).unwrap();
    write("圖 1", "");
    write("ignored", "");

    let mut changed = changed_files(repo, &merge_base(repo).unwrap()).unwrap();
    changed.sort();
    assert_eq!(
        changed,
        [
            "committed",
            "deleted",
            "edited",
            "new-name",
            "old-name",
            "圖 1"
        ]
    );
}

#[test]
fn an_unknown_base_tests_everything() {
    let folder = tempfile::tempdir().unwrap();
    test_repo::git(folder.path(), &["init"]);
    test_repo::commit(folder.path());

    let errors = [
        merge_base(folder.path()).unwrap_err(),
        changed_files(folder.path(), "HEAD^1").unwrap_err(),
    ];
    for error in errors {
        let found = or_everything(Err(error)).describe();
        assert!(
            found.starts_with("testing everything: cannot tell what changed: git "),
            "{found}"
        );
    }
}

#[test]
fn only_the_app_reads_files_outside_its_crate() {
    let root = workspace_root().unwrap().join("crates");
    let mut files = Vec::new();
    collect_rust_files(&root, &mut files).unwrap();
    let mut read = 0;
    for file in files {
        let path = file.strip_prefix(&root).unwrap();
        if path.starts_with("ml-app") {
            continue;
        }
        let content = fs::read_to_string(&file).unwrap();
        for start in ["include_str!(\"", "include_bytes!(\"", "#[path = \""] {
            for rest in content.split(start).skip(1) {
                let target = rest.split('"').next().unwrap();
                let folder = path.parent().unwrap();
                let mut depth = folder.components().count();
                for part in Path::new(target).components() {
                    match part {
                        Component::ParentDir => depth -= 1,
                        Component::Normal(_) => depth += 1,
                        _ => {}
                    }
                    assert!(depth > 0, "{} reads {target}", path.display());
                }
                read += 1;
            }
        }
    }
    assert!(read > 0);
}
