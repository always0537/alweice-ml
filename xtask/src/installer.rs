//! Turns a built program into an installer.

mod inno_setup;
mod program;
#[cfg(test)]
mod tests;

use std::path::{self, Path};

use crate::workspace_root;

pub fn run(exe: &str, version: &str) -> Result<(), String> {
    build(&workspace_root()?.join("target"), Path::new(exe), version)
}

fn build(target: &Path, exe: &Path, version: &str) -> Result<(), String> {
    let exe = path::absolute(exe)
        .map_err(|error| format!("cannot find the folder of {}: {error}", exe.display()))?;
    program::check(&exe, version)?;
    let compiler = inno_setup::compiler(&target.join("inno-setup"))?;
    println!("{}", compiler.display());
    Ok(())
}
