//! Lists the packages inside the app with the texts of their licenses. The installer
//! brings the list, because most licenses ask for that.

#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::metadata::{array, metadata, text};
use crate::workspace_root;

/// The app shows this file. It has the same name in the folder of the installed app.
const PACKAGES_FILE: &str = "THIRD-PARTY-LICENSES.txt";
/// The standard library of Rust comes with its own list.
const RUST_FILE: &str = "RUST-LICENSES.html";

/// Licenses that allow the app as it is, once their texts are next to it. Read a new one
/// before you add it.
const ALLOWED: &[&str] = &[
    "0BSD",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "BSL-1.0",
    "CC0-1.0",
    "ISC",
    "LLVM-exception",
    "MIT",
    "MIT-0",
    // Also asks where to get the source code: the list has the address of each package.
    "MPL-2.0",
    "Unicode-3.0",
    "Unlicense",
    "Zlib",
];

const APACHE: &str = include_str!("../licenses/Apache-2.0.txt");

/// Packages that were published without their license, with the text from their
/// repository.
const MISSING: &[(&str, &str)] = &[
    ("rust-i18n-macro", include_str!("../licenses/rust-i18n.txt")),
    (
        "rust-i18n-support",
        include_str!("../licenses/rust-i18n.txt"),
    ),
    ("seahash", include_str!("../licenses/seahash.txt")),
    ("taffy", include_str!("../licenses/taffy.txt")),
];

pub struct Files {
    pub packages: PathBuf,
    pub rust: PathBuf,
}

struct Package {
    name: String,
    version: String,
    license: String,
    folder: PathBuf,
}

pub fn check() -> Result<(), String> {
    list()?;
    rust_file().map(|_| ())
}

/// Writes the files for the installer into this folder.
pub fn write(folder: &Path) -> Result<Files, String> {
    let list = list()?;
    let rust = rust_file()?;
    let files = Files {
        packages: folder.join(PACKAGES_FILE),
        rust: folder.join(RUST_FILE),
    };
    fs::create_dir_all(folder)
        .and_then(|()| fs::write(&files.packages, list))
        .and_then(|()| fs::copy(rust, &files.rust))
        .map_err(|error| format!("cannot write the licenses: {error}"))?;
    Ok(files)
}

fn list() -> Result<String, String> {
    // Packages for other systems are not in the app.
    let metadata = metadata(&["--filter-platform", "x86_64-pc-windows-msvc"])?;
    describe(&packages(&metadata, "ml-app")?)
}

fn rust_file() -> Result<PathBuf, String> {
    let output = Command::new("rustc")
        .args(["--print", "sysroot"])
        .current_dir(workspace_root()?)
        .output()
        .map_err(|error| format!("cannot start rustc: {error}"))?;
    let sysroot = String::from_utf8_lossy(&output.stdout);
    let file = Path::new(sysroot.trim()).join("share/doc/rust/COPYRIGHT-library.html");
    if file.is_file() {
        Ok(file)
    } else {
        Err(format!(
            "the licenses of the standard library are not at {}",
            file.display()
        ))
    }
}

/// The published packages that `program` is made of. Procedural macros count too, though
/// little of them is left in the program; what only build scripts and tests use does not.
fn packages(metadata: &Value, program: &str) -> Result<Vec<Package>, String> {
    let resolve = metadata
        .get("resolve")
        .ok_or("cargo metadata has no `resolve`")?;
    let mut nodes = HashMap::new();
    for node in array(resolve, "nodes")? {
        nodes.insert(text(node, "id")?, node);
    }
    let mut by_id = HashMap::new();
    for package in array(metadata, "packages")? {
        by_id.insert(text(package, "id")?, package);
    }
    let start = by_id
        .iter()
        .find(|(_, package)| text(package, "name") == Ok(program))
        .map(|(id, _)| *id)
        .ok_or_else(|| format!("there is no package `{program}`"))?;

    let mut seen = HashSet::from([start]);
    let mut waiting = vec![start];
    let mut found = Vec::new();
    while let Some(id) = waiting.pop() {
        let package = by_id
            .get(id)
            .ok_or_else(|| format!("cargo metadata has no package {id}"))?;
        // Our own crates have no source.
        if package.get("source").is_some_and(Value::is_string) {
            found.push(read_package(package)?);
        }
        let node = nodes
            .get(id)
            .ok_or_else(|| format!("cargo metadata has no node {id}"))?;
        for dependency in array(node, "deps")? {
            let is_normal = array(dependency, "dep_kinds")?
                .iter()
                .any(|kind| kind.get("kind").is_some_and(Value::is_null));
            let target = text(dependency, "pkg")?;
            if is_normal && seen.insert(target) {
                waiting.push(target);
            }
        }
    }
    found.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    Ok(found)
}

fn read_package(package: &Value) -> Result<Package, String> {
    let name = text(package, "name")?;
    let folder = Path::new(text(package, "manifest_path")?)
        .parent()
        .ok_or_else(|| format!("{name} has no folder"))?;
    Ok(Package {
        name: name.to_string(),
        version: text(package, "version")?.to_string(),
        license: text(package, "license")
            .map_err(|_| format!("{name} does not name its license"))?
            .to_string(),
        folder: folder.to_path_buf(),
    })
}

/// Fails with everything that a person has to look at.
fn describe(packages: &[Package]) -> Result<String, String> {
    let mut problems = Vec::new();
    // Many packages have the same text, only wrapped in another way.
    let mut numbers = HashMap::new();
    let mut texts = Vec::new();
    let mut number_of = |text: String| {
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
        *numbers.entry(words).or_insert_with(|| {
            texts.push(text);
            texts.len()
        })
    };

    let mut list = String::new();
    for package in packages {
        let Package {
            name,
            version,
            license,
            ..
        } = package;
        for unknown in words(license).filter(|word| !ALLOWED.contains(word)) {
            problems.push(format!("{name} {version}: `{unknown}` is not allowed yet"));
        }
        let own = own_texts(package)?;
        if own.is_empty() {
            problems.push(format!("{name} {version}: there is no text of `{license}`"));
        }
        let own: Vec<_> = own
            .into_iter()
            .map(|text| number_of(text).to_string())
            .collect();
        writeln!(
            list,
            "{name} {version}\n  License: {license}\n  Source code: https://crates.io/crates/{name}/{version}\n  Texts: {}\n",
            own.join(", ")
        )
        .expect("a string takes everything");
    }
    if !problems.is_empty() {
        return Err(format!(
            "licenses to look at, see xtask/src/licenses.rs:\n{}",
            problems.join("\n")
        ));
    }

    let mut result = format!(
        "Alweice-ML contains the open-source packages in this list. The numbers after\n\
         \"Texts\" lead to the texts of their licenses below. The standard library of Rust\n\
         has its own list, {RUST_FILE}, in the same folder.\n\n\n{list}"
    );
    for (index, text) in texts.iter().enumerate() {
        let line = "=".repeat(80);
        write!(result, "\n{line}\nText {}\n{line}\n\n{text}\n", index + 1)
            .expect("a string takes everything");
    }
    Ok(result)
}

/// The licenses in an expression like `(MIT OR Apache-2.0) AND Unicode-3.0`. Older
/// packages write `/` for `OR`.
fn words(license: &str) -> impl Iterator<Item = &str> {
    license
        .split(|c: char| c.is_whitespace() || "()/".contains(c))
        .filter(|word| !["", "OR", "AND", "WITH"].contains(word))
}

/// Empty when a text is needed that nobody has.
fn own_texts(package: &Package) -> Result<Vec<String>, String> {
    let mut texts = Vec::new();
    let mut has_license = false;
    for file in license_files(&package.folder)? {
        let bytes =
            fs::read(&file).map_err(|error| format!("cannot read {}: {error}", file.display()))?;
        let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
        texts.push(text.trim_end().to_string());
        has_license |= !is_notice(&file);
    }
    if let Some((_, text)) = MISSING.iter().find(|(name, _)| *name == package.name) {
        texts.push(text.trim_end().to_string());
        has_license = true;
    }
    // This license is the same for everyone, so any copy will do. A package can come
    // with the license of something in it, but without its own.
    let has_apache = texts.iter().any(|text| text.contains("Apache License"));
    if words(&package.license).any(|word| word == "Apache-2.0") && !has_apache {
        texts.push(APACHE.trim_end().to_string());
        has_license = true;
    }
    if !has_license {
        texts.clear();
    }
    Ok(texts)
}

fn is_notice(file: &Path) -> bool {
    let name = lower_name(file);
    name.starts_with("notice") || name.starts_with("copyright")
}

fn lower_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}

/// Also those of code from elsewhere that is in the source folder.
fn license_files(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    let mut folders = vec![(folder.to_path_buf(), true)];
    while let Some((folder, is_top)) = folders.pop() {
        let entries = fs::read_dir(&folder)
            .and_then(|entries| entries.collect::<Result<Vec<_>, _>>())
            .map_err(|error| format!("cannot read {}: {error}", folder.display()))?;
        for entry in entries {
            let path = entry.path();
            let name = lower_name(&path);
            if path.is_dir() {
                if !is_top || name == "src" {
                    folders.push((path, false));
                }
                continue;
            }
            let is_text = [None, Some("txt"), Some("md")]
                .contains(&path.extension().and_then(|extension| extension.to_str()))
                // For example LICENSE-APACHE-2.0 and LICENSE.MIT.
                || name.starts_with("licen") && !name.ends_with(".rs");
            let is_license = ["licen", "copying", "notice", "copyright", "unlicense"]
                .iter()
                .any(|start| name.starts_with(start));
            if is_license && is_text {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}
