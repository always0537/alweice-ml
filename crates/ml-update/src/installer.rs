#[cfg(test)]
mod tests;

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

use crate::Problem;

/// `FILE_SHARE_READ`: while the file is open, others can read it, but not
/// change, rename or delete it. The standard library allows all of these.
const ONLY_READ: u32 = 1;

/// A downloaded installer with the hash that we signed. Nobody can change or
/// delete the file as long as this exists.
#[derive(Debug)]
pub struct Installer {
    path: PathBuf,
    file: File,
    hash: [u8; 32],
}

impl Installer {
    pub(crate) fn hold(path: PathBuf, hash: [u8; 32]) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .share_mode(ONLY_READ)
            .open(&path)?;
        Ok(Self { path, file, hash })
    }

    /// Checks the file once more and starts it, without waiting for it to end.
    /// The file stays, because the installer is still using it; the next
    /// download removes it.
    pub fn start(mut self) -> Result<(), Problem> {
        let hash = hash_of(&mut self.file).map_err(|error| Problem::file(&error))?;
        if hash != self.hash {
            return Err(Problem::Invalid);
        }
        // `self.file` is still open here, so what runs is what was checked.
        command(&self.path)
            .spawn()
            .map_err(|error| Problem::file(&error))?;
        Ok(())
    }
}

pub fn create_held(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(ONLY_READ)
        .open(path)
}

fn hash_of(file: &mut File) -> io::Result<[u8; 32]> {
    file.rewind()?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(hasher.finalize().into()),
            count => hasher.update(&buffer[..count]),
        }
    }
}

fn command(installer: &Path) -> Command {
    let mut command = Command::new(installer);
    command.args(["/SILENT", "/SP-", "/NORESTART", "/NOCANCEL", "/RELAUNCH=1"]);
    command
}
