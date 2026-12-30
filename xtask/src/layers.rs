#[cfg(test)]
mod tests;

use std::collections::HashSet;

use serde_json::Value;

use crate::cargo;

/// Each crate with the workspace crates it may depend on. An entry may name a
/// crate that does not exist yet.
const ALLOWED: &[(&str, &[&str])] = &[
    ("ml-label", &[]),
    ("ml-files", &[]),
    ("ml-image", &[]),
    ("ml-update", &[]),
    ("ml-session", &["ml-files"]),
    (
        "ml-ui",
        &["ml-session", "ml-files", "ml-image", "ml-update"],
    ),
    (
        "ml-box-ui",
        &["ml-ui", "ml-session", "ml-files", "ml-label"],
    ),
    (
        "ml-mode-box",
        &["ml-box-ui", "ml-ui", "ml-session", "ml-label"],
    ),
    (
        "ml-mode-char",
        &["ml-box-ui", "ml-ui", "ml-session", "ml-label"],
    ),
    ("ml-mode-attr", &["ml-ui", "ml-session", "ml-label"]),
    (
        "ml-app",
        &[
            "ml-mode-box",
            "ml-mode-char",
            "ml-mode-attr",
            "ml-ui",
            "ml-update",
        ],
    ),
    ("installer-test-app", &["ml-update"]),
];

const WITHOUT_UI: &[&str] = &[
    "ml-label",
    "ml-files",
    "ml-image",
    "ml-session",
    "ml-update",
];

pub fn check() -> Result<(), String> {
    let output = cargo()?
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .output()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo metadata failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let problems = problems(&String::from_utf8_lossy(&output.stdout))?;
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "dependencies that are not allowed:\n{}",
            problems.join("\n")
        ))
    }
}

fn problems(metadata: &str) -> Result<Vec<String>, String> {
    let metadata: Value = serde_json::from_str(metadata)
        .map_err(|error| format!("cannot read cargo metadata: {error}"))?;
    let mut problems = Vec::new();
    for package in array(&metadata, "packages")? {
        let name = text(package, "name")?;
        if name == "xtask" {
            continue;
        }
        let allowed = ALLOWED
            .iter()
            .find(|(crate_name, _)| *crate_name == name)
            .map_or(&[][..], |(_, allowed)| allowed);
        // The same crate can be listed once per dependency kind.
        let mut seen = HashSet::new();
        for dependency in array(package, "dependencies")? {
            let target = text(dependency, "name")?;
            let in_workspace = dependency.get("path").is_some_and(Value::is_string);
            let wrong_layer = in_workspace && !allowed.contains(&target);
            let wrong_ui = target == "gpui-kit" && WITHOUT_UI.contains(&name);
            if (wrong_layer || wrong_ui) && seen.insert(target) {
                problems.push(format!("{name} -> {target}"));
            }
        }
    }
    Ok(problems)
}

fn array<'a>(value: &'a Value, key: &str) -> Result<&'a Vec<Value>, String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("cargo metadata has no `{key}` list"))
}

fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("cargo metadata has no `{key}` text"))
}
