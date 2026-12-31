#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::env;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::metadata::{array, metadata, text};
use crate::workspace_root;

const ALWAYS: [&str; 2] = ["ml-app", "xtask"];

const BASE_VARIABLE: &str = "ML_TEST_BASE";

#[derive(Debug, PartialEq)]
pub enum Selection {
    Everything { reason: String },
    Crates { names: Vec<String>, summary: String },
}

impl Selection {
    pub fn cargo_args(&self) -> Vec<&str> {
        match self {
            Self::Everything { .. } => vec!["--workspace"],
            Self::Crates { names, .. } => names
                .iter()
                .flat_map(|name| ["--package", name.as_str()])
                .collect(),
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Self::Everything { reason } => format!("testing everything: {reason}"),
            Self::Crates { summary, .. } => format!("testing {summary}"),
        }
    }

    fn everything(reason: impl Into<String>) -> Self {
        Self::Everything {
            reason: reason.into(),
        }
    }
}

#[derive(Debug)]
struct Crate {
    name: String,
    folder: String,
    uses: Vec<String>,
}

#[derive(Debug, PartialEq)]
enum Start {
    Everything(String),
    Since(String),
    SinceMain,
}

pub fn everything() -> Selection {
    Selection::everything("--all")
}

pub fn from_changes() -> Selection {
    let on_github = env::var_os("GITHUB_ACTIONS").is_some();
    match start(env::var(BASE_VARIABLE).ok(), on_github) {
        Start::Everything(reason) => Selection::everything(reason),
        start => or_everything(compare(&start)),
    }
}

fn or_everything(selection: Result<Selection, String>) -> Selection {
    selection
        .unwrap_or_else(|error| Selection::everything(format!("cannot tell what changed: {error}")))
}

fn start(base: Option<String>, on_github: bool) -> Start {
    match base.filter(|base| !base.is_empty()) {
        Some(base) => Start::Since(base),
        None if on_github => Start::Everything(format!("{BASE_VARIABLE} is not set")),
        None => Start::SinceMain,
    }
}

fn compare(start: &Start) -> Result<Selection, String> {
    let root = workspace_root()?;
    let base = match start {
        Start::Since(base) => base.clone(),
        _ => merge_base(&root)?,
    };
    let changed = changed_files(&root, &base)?;
    Ok(select(&changed, &crates(&metadata(&["--no-deps"])?)?))
}

fn merge_base(repo: &Path) -> Result<String, String> {
    Ok(git(repo, &["merge-base", "origin/main", "HEAD"])?
        .trim_end()
        .to_string())
}

fn changed_files(repo: &Path, base: &str) -> Result<Vec<String>, String> {
    let tracked = git(
        repo,
        &[
            "diff",
            "--name-only",
            "--no-renames",
            "-z",
            "--end-of-options",
            base,
            "--",
        ],
    )?;
    let untracked = git(repo, &["ls-files", "--others", "--exclude-standard", "-z"])?;
    Ok(tracked
        .split('\0')
        .chain(untracked.split('\0'))
        .filter(|path| !path.is_empty())
        .map(String::from)
        .collect())
}

fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .current_dir(repo)
        .args(args)
        .output()
        .map_err(|error| format!("cannot start git: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let message = String::from_utf8_lossy(&output.stderr);
        Err(format!(
            "git {} ended with {}: {}",
            args[0],
            output.status,
            message.lines().next().unwrap_or_default()
        ))
    }
}

fn crates(metadata: &Value) -> Result<Vec<Crate>, String> {
    let root = with_slashes(text(metadata, "workspace_root")?);
    let mut crates = Vec::new();
    for package in array(metadata, "packages")? {
        let name = text(package, "name")?;
        let manifest = with_slashes(text(package, "manifest_path")?);
        let folder = manifest
            .strip_prefix(&root)
            .and_then(|path| path.strip_prefix('/'))
            .and_then(|path| path.strip_suffix("Cargo.toml"))
            .ok_or_else(|| format!("{name} is not in {root}: {manifest}"))?;
        let mut uses = Vec::new();
        for dependency in array(package, "dependencies")? {
            if dependency.get("path").is_some_and(Value::is_string) {
                uses.push(text(dependency, "name")?.to_string());
            }
        }
        crates.push(Crate {
            name: name.to_string(),
            folder: folder.to_string(),
            uses,
        });
    }
    Ok(crates)
}

fn with_slashes(path: &str) -> String {
    path.replace('\\', "/")
}

fn select(changed_files: &[String], crates: &[Crate]) -> Selection {
    let mut changed = BTreeSet::new();
    for path in changed_files {
        if affects_everything(path) {
            return Selection::everything(format!("{path} changed"));
        }
        match crates.iter().find(|found| path.starts_with(&found.folder)) {
            Some(found) => {
                changed.insert(found.name.as_str());
            }
            None if affects_no_crate(path) => {}
            None => {
                return Selection::everything(format!("{path} changed, which belongs to no crate"));
            }
        }
    }

    let affected = with_users(&changed, crates);
    let using: Vec<&str> = affected
        .difference(&changed)
        .copied()
        .filter(|name| !ALWAYS.contains(name))
        .collect();
    let always: Vec<&str> = ALWAYS
        .into_iter()
        .filter(|name| !changed.contains(name))
        .collect();
    let mut groups = Vec::new();
    for (names, why) in [
        (changed.iter().copied().collect(), "changed"),
        (using, "use it"),
        (always, "always"),
    ] {
        if !names.is_empty() {
            groups.push(format!("{} ({why})", names.join(", ")));
        }
    }
    let mut summary = groups.join(", ");
    if changed.is_empty() {
        summary.push_str(": no crate changed");
    }
    Selection::Crates {
        names: affected
            .into_iter()
            .chain(ALWAYS)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(String::from)
            .collect(),
        summary,
    }
}

fn affects_everything(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    ["Cargo.toml", "Cargo.lock"].contains(&name)
        || [
            "rust-toolchain.toml",
            ".github/workflows/ci.yml",
            "xtask/src/main.rs",
            "xtask/src/metadata.rs",
            "xtask/src/ci.rs",
            "xtask/src/select.rs",
        ]
        .contains(&path)
        || [".cargo/", ".config/", "xtask/src/ci/", "xtask/src/select/"]
            .iter()
            .any(|folder| path.starts_with(folder))
}

fn affects_no_crate(path: &str) -> bool {
    let in_root = !path.contains('/');
    ["docs/", "installer/", ".github/"]
        .iter()
        .any(|folder| path.starts_with(folder))
        || in_root && (path.ends_with(".md") || ["LICENSE", ".gitignore"].contains(&path))
}

fn with_users<'a>(changed: &BTreeSet<&'a str>, crates: &'a [Crate]) -> BTreeSet<&'a str> {
    let mut found = changed.clone();
    loop {
        let before = found.len();
        for user in crates {
            if user.uses.iter().any(|name| found.contains(name.as_str())) {
                found.insert(&user.name);
            }
        }
        if found.len() == before {
            return found;
        }
    }
}
