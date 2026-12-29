use serde_json::{Value, json};

use super::{ALLOWED, problems};

fn workspace_dependency(name: &str, kind: Option<&str>) -> Value {
    json!({ "name": name, "kind": kind, "path": format!("C:\\repo\\crates\\{name}") })
}

fn registry_dependency(name: &str, kind: Option<&str>) -> Value {
    json!({ "name": name, "kind": kind })
}

fn check(packages: &[(&str, Vec<Value>)]) -> Vec<String> {
    let packages: Vec<Value> = packages
        .iter()
        .map(|(name, dependencies)| json!({ "name": name, "dependencies": dependencies }))
        .collect();
    problems(&json!({ "packages": packages }).to_string()).unwrap()
}

#[test]
fn allowed_edges_pass() {
    let found = check(&[
        ("ml-label", vec![registry_dependency("serde_json", None)]),
        ("ml-files", vec![]),
        ("ml-session", vec![workspace_dependency("ml-files", None)]),
        (
            "ml-ui",
            vec![
                workspace_dependency("ml-session", None),
                workspace_dependency("ml-files", Some("dev")),
                workspace_dependency("ml-image", None),
                workspace_dependency("ml-update", None),
                registry_dependency("gpui-kit", None),
            ],
        ),
        (
            "ml-mode-box",
            vec![
                workspace_dependency("ml-ui", None),
                workspace_dependency("ml-session", None),
                workspace_dependency("ml-label", None),
            ],
        ),
        (
            "ml-app",
            vec![
                workspace_dependency("ml-mode-box", None),
                workspace_dependency("ml-ui", None),
                workspace_dependency("ml-update", None),
            ],
        ),
        ("xtask", vec![workspace_dependency("ml-label", None)]),
    ]);

    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn unlisted_edges_fail() {
    for kind in [None, Some("dev"), Some("build")] {
        let found = check(&[("ml-files", vec![workspace_dependency("ml-session", kind)])]);
        assert_eq!(found, ["ml-files -> ml-session"], "kind {kind:?}");
    }
}

#[test]
fn the_updater_depends_on_no_other_crate() {
    for (target, _) in ALLOWED.iter().filter(|(name, _)| *name != "ml-update") {
        let found = check(&[("ml-update", vec![workspace_dependency(target, None)])]);
        assert_eq!(found, [format!("ml-update -> {target}")]);
    }
}

#[test]
fn crates_missing_from_the_table_fail_in_both_directions() {
    let found = check(&[
        ("ml-extra", vec![workspace_dependency("ml-files", None)]),
        ("ml-app", vec![workspace_dependency("ml-extra", None)]),
    ]);

    assert_eq!(found, ["ml-extra -> ml-files", "ml-app -> ml-extra"]);
}

#[test]
fn gpui_kit_below_the_ui_fails() {
    for name in [
        "ml-label",
        "ml-files",
        "ml-image",
        "ml-session",
        "ml-update",
    ] {
        for kind in [None, Some("dev"), Some("build")] {
            let found = check(&[(name, vec![registry_dependency("gpui-kit", kind)])]);
            assert_eq!(found, [format!("{name} -> gpui-kit")], "kind {kind:?}");
        }
    }
}
