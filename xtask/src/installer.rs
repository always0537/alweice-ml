//! Turns a built program into an installer.

mod inno_setup;
pub(crate) mod program;
#[cfg(test)]
mod tests;

use std::fs;
use std::path::{self, Path};
use std::process::Command;

use crate::{licenses, workspace_root};

/// `fail` makes an installer that fails on purpose, for the installer test.
pub fn run(exe: &str, version: &str, fail: Option<&str>) -> Result<(), String> {
    let root = workspace_root()?;
    build(&root, &root.join("target"), Path::new(exe), version, fail)
}

fn build(
    root: &Path,
    target: &Path,
    exe: &Path,
    version: &str,
    fail: Option<&str>,
) -> Result<(), String> {
    // The names differ so that nobody releases an installer that fails.
    let (kind, define) = match fail {
        None => ("setup", None),
        Some("hash") => ("fail-hash", Some("/DFailHash")),
        Some("late") => ("fail-late", Some("/DFailLate")),
        Some(other) => return Err(format!("`--fail {other}` is not `hash` or `late`")),
    };
    let exe = path::absolute(exe)
        .map_err(|error| format!("cannot find the folder of {}: {error}", exe.display()))?;
    program::check(&exe, version)?;
    let compiler = inno_setup::compiler(&target.join("inno-setup"))?;

    let folder = target.join("installer");
    let name = format!("alweice-ml-{version}-{kind}");
    let installer = folder.join(format!("{name}.exe"));
    let licenses = licenses::write(&target.join("licenses"))?;
    let icon = root.join("crates/ml-app/assets/icon.ico");
    let mut command = Command::new(compiler);
    command
        .arg(format!("/DExe={}", exe.display()))
        .arg(format!("/DVersion={version}"))
        .arg(format!("/DIcon={}", icon.display()))
        .arg(format!("/DLicense={}", root.join("LICENSE").display()))
        .arg(format!("/DPackageLicenses={}", licenses.packages.display()))
        .arg(format!("/DRustLicenses={}", licenses.rust.display()))
        .arg(format!("/DOutputDir={}", folder.display()))
        .arg(format!("/F{name}"))
        .args(define)
        .arg(root.join("installer/alweice-ml.iss"));
    if let Err(error) = compile(&mut command) {
        // With a warning, the compiler still writes the installer.
        let _ = fs::remove_file(&installer);
        return Err(error);
    }
    println!("{}", installer.display());
    Ok(())
}

fn compile(command: &mut Command) -> Result<(), String> {
    let output = command
        .output()
        .map_err(|error| format!("cannot start the Inno Setup compiler: {error}"))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if !output.status.success() {
        return Err(format!(
            "{text}\nthe Inno Setup compiler ended with {}",
            output.status
        ));
    }
    // A text that is missing in one language is only a warning.
    if text.contains("Warning:") {
        return Err(format!("{text}\nthe Inno Setup compiler gave a warning"));
    }
    Ok(())
}
