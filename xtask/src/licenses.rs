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
use crate::{cargo, workspace_root};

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

/// The only system that the app is made for.
const TARGET: &str = "x86_64-pc-windows-msvc";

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
    let metadata = metadata(&["--filter-platform", TARGET])?;
    describe(&packages(&metadata, &tree()?)?)
}

/// What the app is built from, one package per line. The metadata cannot tell: it also
/// has what only tests and features that are off need. Procedural macros count too,
/// though little of them is left in the app.
fn tree() -> Result<String, String> {
    let output = cargo()?
        .args(["tree", "--package", "ml-app", "--edges", "normal"])
        .args(["--target", TARGET, "--prefix", "none", "--format", "{p}"])
        .output()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(format!(
            "cargo tree failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        ))
    }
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

/// The published packages in `tree`, whose lines look like `name v1.2.3 (proc-macro)`.
fn packages(metadata: &Value, tree: &str) -> Result<Vec<Package>, String> {
    let in_tree: HashSet<_> = tree
        .lines()
        .filter_map(|line| {
            let mut words = line.split(' ');
            Some((words.next()?, words.next()?.strip_prefix('v')?))
        })
        .collect();
    let mut found = Vec::new();
    for package in array(metadata, "packages")? {
        // Our own crates have no source.
        let is_published = package.get("source").is_some_and(Value::is_string);
        let id = (text(package, "name")?, text(package, "version")?);
        if is_published && in_tree.contains(&id) {
            found.push(read_package(package)?);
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
        "Alweice-ML is built from the open-source packages in this list. The numbers after\n\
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

/// Empty when there is no license among the texts.
fn own_texts(package: &Package) -> Result<Vec<String>, String> {
    let mut texts = Vec::new();
    for file in license_files(&package.folder)? {
        let bytes =
            fs::read(&file).map_err(|error| format!("cannot read {}: {error}", file.display()))?;
        texts.push(clean(&String::from_utf8_lossy(&bytes)));
    }
    if let Some((_, text)) = MISSING.iter().find(|(name, _)| *name == package.name) {
        texts.push(clean(text));
    }
    // This license is the same for everyone, so any copy will do. A package can come
    // with the license of something in it, but without its own.
    let has_apache = texts.iter().any(|text| has_words(text, APACHE_WORDS));
    if words(&package.license).any(|word| word == "Apache-2.0") && !has_apache {
        texts.push(clean(APACHE));
    }
    if !texts.iter().any(|text| is_license(text)) {
        texts.clear();
    }
    Ok(texts)
}

/// Git can also give our own copies the line ends of Windows.
fn clean(text: &str) -> String {
    text.replace("\r\n", "\n").trim_end().to_string()
}

const APACHE_WORDS: &str = "terms and conditions for use, reproduction, and distribution";

/// Whether it is a license itself. Many files only name one or tell where it is. All the
/// licenses we allow have some of these words.
fn is_license(text: &str) -> bool {
    [
        "software is provided",
        "software are provided",
        "a work made available under cc0",
        APACHE_WORDS,
    ]
    .iter()
    .any(|words| has_words(text, words))
}

/// `words` are in lower case. Lines can break anywhere in the text.
fn has_words(text: &str, words: &str) -> bool {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    text.to_lowercase().contains(words)
}

fn lower_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}

/// Also those of code from elsewhere that is in the source folder, and everything in a
/// folder for licenses.
fn license_files(folder: &Path) -> Result<Vec<PathBuf>, String> {
    const STARTS: &[&str] = &["licen", "copying", "notice", "copyright", "unlicense"];
    let mut files = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(current) = folders.pop() {
        let is_top = current == folder;
        let is_for_licenses = !is_top && is_license_folder(&current);
        let entries = fs::read_dir(&current)
            .and_then(|entries| entries.collect::<Result<Vec<_>, _>>())
            .map_err(|error| format!("cannot read {}: {error}", current.display()))?;
        for entry in entries {
            let path = entry.path();
            let name = lower_name(&path);
            if path.is_dir() {
                if !is_top || name == "src" || is_license_folder(&path) {
                    folders.push(path);
                }
            } else if !name.ends_with(".rs")
                && (is_for_licenses || STARTS.iter().any(|start| name.starts_with(start)))
            {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

fn is_license_folder(folder: &Path) -> bool {
    let name = lower_name(folder);
    name.trim_start_matches('.').starts_with("licen")
}
