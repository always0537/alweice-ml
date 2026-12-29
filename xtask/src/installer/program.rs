//! Checks that a program is the right one to put into an installer.

#[cfg(test)]
mod tests;

use std::fs;
use std::path::Path;
use std::process::Command;

use object::LittleEndian;
use object::read::pe::PeFile64;

pub fn check(exe: &Path, version: &str) -> Result<(), String> {
    check_version_format(version)?;
    if !exe.is_file() {
        return Err(format!("there is no program at {}", exe.display()));
    }
    check_version_output(&version_output(exe)?, version)?;
    check_imports(&imports(exe)?)
}

pub(crate) fn check_version_format(version: &str) -> Result<(), String> {
    // The version information of a Windows file has 16 bits for each number.
    let numbers: Option<Vec<u16>> = version.split('.').map(|part| part.parse().ok()).collect();
    match numbers.as_deref() {
        // Writing it again finds what `parse` accepts but is not plain, like `+1` or `01`.
        Some([x, y, z]) if format!("{x}.{y}.{z}") == version => Ok(()),
        _ => Err(format!(
            "the version `{version}` does not have the form X.Y.Z"
        )),
    }
}

fn version_output(exe: &Path) -> Result<String, String> {
    let output = Command::new(exe)
        .arg("--version")
        .output()
        .map_err(|error| format!("cannot start {}: {error}", exe.display()))?;
    if !output.status.success() {
        return Err(format!(
            "{} --version ended with {}",
            exe.display(),
            output.status
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Exactly one line: a build that prints more is not meant for users.
fn check_version_output(output: &str, version: &str) -> Result<(), String> {
    let expected = format!("alweice-ml {version}");
    if output.lines().eq([expected.as_str()]) {
        Ok(())
    } else {
        Err(format!(
            "the installer is for `{expected}`, but the program says `{}`",
            output.trim_end()
        ))
    }
}

fn imports(exe: &Path) -> Result<Vec<String>, String> {
    let data = fs::read(exe).map_err(|error| format!("cannot read {}: {error}", exe.display()))?;
    dll_names(&data)
        .map_err(|error| format!("cannot read the imports of {}: {error}", exe.display()))
}

fn dll_names(data: &[u8]) -> object::Result<Vec<String>> {
    let mut names = Vec::new();
    if let Some(table) = PeFile64::parse(data)?.import_table()? {
        let mut descriptors = table.descriptors()?;
        while let Some(descriptor) = descriptors.next()? {
            let name = table.name(descriptor.name.get(LittleEndian))?;
            names.push(String::from_utf8_lossy(name).into_owned());
        }
    }
    Ok(names)
}

fn check_imports(names: &[String]) -> Result<(), String> {
    let runtime: Vec<&str> = names
        .iter()
        .map(String::as_str)
        .filter(|name| {
            let name = name.to_ascii_uppercase();
            name.starts_with("VCRUNTIME") || name.starts_with("MSVCP")
        })
        .collect();
    if runtime.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "the program needs {}, which a clean Windows does not have; \
             build it with the flags in .cargo/config.toml",
            runtime.join(", ")
        ))
    }
}
