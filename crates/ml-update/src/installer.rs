use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// `FILE_SHARE_READ`: while the file is open, others can read it, but not
/// change, rename or delete it. The standard library allows all of these.
const ONLY_READ: u32 = 1;

/// A downloaded installer with the hash that we signed. Nobody can change or
/// delete the file as long as this exists.
#[derive(Debug)]
#[expect(dead_code, reason = "starting the installer comes next")]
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
}

pub fn create_held(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(ONLY_READ)
        .open(path)
}
