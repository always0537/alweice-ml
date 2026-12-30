#[cfg(test)]
mod tests;

use std::fs;
use std::path::{Path, PathBuf};

use crate::workspace_root;

const MODE_IDS: &[&str] = &["\"box\"", "\"char\"", "\"attr\""];

pub fn check() -> Result<(), String> {
    let root = workspace_root()?;
    let crates = root.join("crates");
    let mut files = Vec::new();
    if crates.is_dir() {
        collect_rust_files(&crates, &mut files)?;
    }
    files.sort();

    let mut problems = Vec::new();
    for file in files {
        let content = fs::read_to_string(&file)
            .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
        let path = file.strip_prefix(&root).unwrap_or(&file).to_string_lossy();
        problems.extend(mode_ids_in(&path, &content));
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "mode ids outside the modes, ml-app and tests:\n{}",
            problems.join("\n")
        ))
    }
}

pub fn collect_rust_files(folder: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let cannot_read = |error| format!("cannot read {}: {error}", folder.display());
    for entry in fs::read_dir(folder).map_err(cannot_read)? {
        let path = entry.map_err(cannot_read)?.path();
        if path.is_dir() {
            collect_rust_files(&path, files)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

fn mode_ids_in(path: &str, content: &str) -> Vec<String> {
    let path = path.replace('\\', "/");
    if may_name_modes(&path) {
        return Vec::new();
    }
    content
        .lines()
        .enumerate()
        .filter(|(_, line)| MODE_IDS.iter().any(|id| line.contains(id)))
        .map(|(index, _)| format!("{path}:{}", index + 1))
        .collect()
}

fn may_name_modes(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    match parts.as_slice() {
        ["crates", name, ..] if name.starts_with("ml-mode-") || *name == "ml-app" => true,
        ["crates", _, "tests", _, ..] => true,
        [.., file] => *file == "tests.rs",
        [] => false,
    }
}
