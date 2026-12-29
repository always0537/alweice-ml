//! Gets the Inno Setup compiler without installing it.

#[cfg(test)]
mod tests;

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

/// The official files, packed into a zip by someone else. The hash makes sure
/// that nobody can change them later.
const URL: &str =
    "https://api.nuget.org/v3-flatcontainer/tools.innosetup/7.1.1/tools.innosetup.7.1.1.nupkg";
const SHA256: &str = "116cc1548c861f2f9bb9aef9b3017ed834e49804b6435853a8b6ba2e8f76ba67";

/// The path of `ISCC.exe`. `folder` keeps the download for the next time.
pub fn compiler(folder: &Path) -> Result<PathBuf, String> {
    prepare(folder, SHA256, download)
}

fn prepare(
    folder: &Path,
    sha256: &str,
    download: impl Fn(&Path) -> Result<(), String>,
) -> Result<PathBuf, String> {
    let archive = checked_archive(folder, sha256, download)?;
    // Unpacked every time, because an interrupted run can leave half of the
    // files behind.
    let unpacked = folder.join("unpacked");
    match fs::remove_dir_all(&unpacked) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(format!("cannot delete {}: {error}", unpacked.display()));
        }
        _ => {}
    }
    create_folder(&unpacked)?;
    run(windows_tool("tar.exe")?
        .arg("-xf")
        .arg(&archive)
        .arg("-C")
        .arg(&unpacked))?;
    Ok(unpacked.join("tools").join("ISCC.exe"))
}

/// A download gets its final name only after its hash was checked.
fn checked_archive(
    folder: &Path,
    sha256: &str,
    download: impl Fn(&Path) -> Result<(), String>,
) -> Result<PathBuf, String> {
    let archive = folder.join("inno-setup.zip");
    if archive.is_file() && check_hash(&archive, sha256).is_ok() {
        return Ok(archive);
    }
    create_folder(folder)?;
    let unchecked = folder.join("inno-setup.zip.part");
    download(&unchecked)?;
    check_hash(&unchecked, sha256)?;
    fs::rename(&unchecked, &archive)
        .map_err(|error| format!("cannot write {}: {error}", archive.display()))?;
    Ok(archive)
}

/// Deletes the file when its hash is wrong.
fn check_hash(file: &Path, sha256: &str) -> Result<(), String> {
    let data =
        fs::read(file).map_err(|error| format!("cannot read {}: {error}", file.display()))?;
    let found: String = Sha256::digest(&data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if found == sha256 {
        return Ok(());
    }
    fs::remove_file(file).map_err(|error| format!("cannot delete {}: {error}", file.display()))?;
    Err(format!(
        "the download of Inno Setup has the SHA-256 {found} instead of {sha256}"
    ))
}

fn download(file: &Path) -> Result<(), String> {
    println!("Downloading {URL}");
    run(windows_tool("curl.exe")?
        .args(["--fail", "--location", "--silent", "--show-error"])
        .arg("--output")
        .arg(file)
        .arg(URL))
}

/// The full path matters: the `tar` of Git comes first in some shells and
/// cannot read a zip.
fn windows_tool(name: &str) -> Result<Command, String> {
    let windows = env::var_os("SystemRoot").ok_or("SystemRoot is not set")?;
    Ok(Command::new(
        Path::new(&windows).join("System32").join(name),
    ))
}

fn run(command: &mut Command) -> Result<(), String> {
    let name = command.get_program().to_owned();
    let status = command
        .status()
        .map_err(|error| format!("cannot start {}: {error}", name.display()))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{} ended with {status}", name.display()))
    }
}

fn create_folder(folder: &Path) -> Result<(), String> {
    fs::create_dir_all(folder)
        .map_err(|error| format!("cannot create {}: {error}", folder.display()))
}
