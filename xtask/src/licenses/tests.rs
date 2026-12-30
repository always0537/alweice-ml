use serde_json::json;
use tempfile::TempDir;

use super::*;

const MIT: &str = "MIT License\n\nCopyright (c) Someone\n\nTHE SOFTWARE IS\nPROVIDED \"AS IS\".\n";

/// A published package with these files.
fn package(name: &str, license: &str, files: &[(&str, &str)]) -> (TempDir, Package) {
    let folder = tempfile::tempdir().unwrap();
    for (file, text) in files {
        let path = folder.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let package = Package {
        name: name.to_string(),
        version: "1.0.0".to_string(),
        license: license.to_string(),
        folder: folder.path().to_path_buf(),
    };
    (folder, package)
}

fn texts(license: &str, files: &[(&str, &str)]) -> Vec<String> {
    let (_folder, package) = package("some", license, files);
    own_texts(&package).unwrap()
}

#[test]
fn only_what_the_app_is_built_from_is_listed() {
    let package = |name: &str, version: &str, source: Option<&str>| {
        json!({
            "name": name, "version": version, "license": "MIT", "source": source,
            "manifest_path": format!("C:/packages/{name}/Cargo.toml"),
        })
    };
    let registry = Some("registry");
    let metadata = json!({ "packages": [
        package("app", "0.1.0", None),
        package("b", "1.0.0", registry),
        package("b", "2.0.0", registry),
        package("a", "1.0.0", registry),
        package("only-for-tests", "1.0.0", registry),
    ] });
    let tree = "app v0.1.0 (C:\\repo\\app)\nb v2.0.0\na v1.0.0 (proc-macro)\nb v2.0.0 (*)\n";
    let found = packages(&metadata, tree).unwrap();
    let names: Vec<_> = found
        .iter()
        .map(|package| (&*package.name, &*package.version))
        .collect();
    assert_eq!(names, [("a", "1.0.0"), ("b", "2.0.0")]);
    assert_eq!(found[0].folder, Path::new("C:/packages/a"));
}

#[test]
fn a_text_is_only_there_once() {
    let (_a, a) = package("a", "MIT", &[("LICENSE", MIT)]);
    let wrapped = MIT
        .replace("License\n", "License\r\n")
        .replace("(c) ", "(c)\n");
    let (_b, b) = package("b", "MIT", &[("LICENSE.md", &wrapped)]);
    let (_c, c) = package(
        "c",
        "Zlib",
        &[("LICENSE", "This software is provided 'as-is'")],
    );
    let list = describe(&[a, b, c]).unwrap();
    assert_eq!(list.matches("Someone").count(), 1);
    let numbers: Vec<_> = list
        .lines()
        .filter_map(|line| line.strip_prefix("  Texts: "))
        .collect();
    assert_eq!(numbers, ["1", "1", "2"]);
    assert!(list.contains("https://crates.io/crates/c/1.0.0"));
}

#[test]
fn everything_to_look_at_is_told_at_once() {
    let (_a, a) = package("a", "MIT OR GPL-3.0", &[("LICENSE", MIT)]);
    let (_b, b) = package("b", "MIT", &[("README.md", "")]);
    let problems = describe(&[a, b]).unwrap_err();
    assert!(problems.contains("a 1.0.0: `GPL-3.0` is not allowed yet"));
    assert!(problems.contains("b 1.0.0: there is no text of `MIT`"));
    assert!(!problems.contains("`MIT` is not"));
}

#[test]
fn expressions_are_split_into_licenses() {
    let split = |license| words(license).collect::<Vec<_>>();
    assert_eq!(split("MIT/Apache-2.0"), ["MIT", "Apache-2.0"]);
    assert_eq!(
        split("(MIT OR Apache-2.0 WITH LLVM-exception) AND Unicode-3.0"),
        ["MIT", "Apache-2.0", "LLVM-exception", "Unicode-3.0"]
    );
}

#[test]
fn texts_come_from_the_package_and_its_source() {
    let files = [
        ("LICENSE-MIT", MIT),
        ("LICENSE.other", "other"),
        ("COPYING", "copying"),
        ("src/unicode/LICENSE-UNICODE", "unicode"),
        (".licenses/Someone", "in the folder for licenses"),
        ("src/license.rs", "code"),
        ("src/LicenseProtection/mod.rs", "code"),
        ("tests/LICENSE", "not in the app"),
    ];
    let mut found = texts("MIT", &files);
    found.sort();
    let expected = ["MIT", "copying", "in the folder", "other", "unicode"];
    assert_eq!(found.len(), expected.len(), "{found:?}");
    for (text, start) in found.iter().zip(expected) {
        assert!(text.starts_with(start), "{text}");
    }
}

#[test]
fn the_apache_license_is_added_when_it_is_missing() {
    let apache = APACHE.trim_end();
    assert_eq!(texts("Apache-2.0", &[]), [apache]);
    // Icons with their own license, in a package without its own.
    assert_eq!(
        texts("Apache-2.0", &[("LICENSE", MIT)]),
        [MIT.trim_end(), apache]
    );
    let named = "Licensed under the Apache License, Version 2.0";
    assert_eq!(
        texts("Apache-2.0", &[("COPYRIGHT", named)]),
        [named, apache]
    );
    assert_eq!(texts("Apache-2.0", &[("LICENSE", APACHE)]), [apache]);
}

#[test]
fn a_file_that_only_names_a_license_is_kept_but_is_not_enough() {
    for text in ["../LICENSE", "MIT", "Licensed under the MIT license"] {
        assert!(texts("MIT", &[("LICENSE", text)]).is_empty(), "{text}");
    }
    assert_eq!(
        texts("MIT", &[("NOTICE", "by Someone"), ("LICENSE", MIT)]),
        [MIT.trim_end(), "by Someone"]
    );
}
