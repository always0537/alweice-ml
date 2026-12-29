#[cfg(test)]
mod tests;

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::AtomicBool;

use sha2::{Digest, Sha256};

use crate::http::{Http, Timeouts};
use crate::installer::create_held;
use crate::old_downloads::remove_old_downloads;
use crate::signature::{installer_hash, installer_name};
use crate::{Installer, Problem, Release, Source};

struct Limits {
    timeouts: Timeouts,
    installer_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            timeouts: Timeouts::default(),
            installer_bytes: 500 * 1024 * 1024,
        }
    }
}

/// Downloads the installer into a new folder inside `folder`, and removes
/// earlier downloads there. `progress` gets the bytes so far and the bytes in
/// total, which are 0 when the server does not say. After a failure nothing of
/// this download is left.
pub fn download(
    source: &Source,
    release: &Release,
    folder: &Path,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64, u64),
) -> Result<Installer, Problem> {
    download_within(Limits::default(), source, release, folder, cancel, progress)
}

fn download_within(
    limits: Limits,
    source: &Source,
    release: &Release,
    folder: &Path,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64, u64),
) -> Result<Installer, Problem> {
    let public_key = source.public_key.ok_or(Problem::NoKey)?;
    let http = Http::new(source, limits.timeouts)?;
    remove_old_downloads(folder);
    let own_folder = create_own_folder(folder).map_err(|error| Problem::file(&error))?;
    let result = fetch(
        &http,
        &public_key,
        release,
        &own_folder,
        limits.installer_bytes,
        cancel,
        progress,
    );
    if result.is_err() {
        // The first problem is the one that explains what went wrong.
        let _ = fs::remove_dir_all(&own_folder);
    }
    result
}

fn create_own_folder(folder: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let mut count = 1;
    loop {
        let path = folder.join(format!("download-{}-{count}", process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => count += 1,
            Err(error) => return Err(error),
        }
    }
}

fn fetch(
    http: &Http,
    public_key: &[u8; 32],
    release: &Release,
    own_folder: &Path,
    limit: u64,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64, u64),
) -> Result<Installer, Problem> {
    let name = installer_name(&release.version);
    let part = own_folder.join(format!("{name}.part"));
    // Before anything is downloaded: another window that removes old downloads
    // sees by this file that the folder is in use.
    let mut file = create_held(&part).map_err(|error| Problem::file(&error))?;

    let address = format!("releases/download/v{}", release.version);
    let sums = http.small_file(&format!("{address}/SHA256SUMS"), cancel)?;
    let signature = http.small_file(&format!("{address}/SHA256SUMS.sig"), cancel)?;
    let hash = installer_hash(public_key, &release.version, &sums, &signature)?;

    let mut body = http.open(&format!("{address}/{name}"), limit, cancel)?;
    let total = body.length().unwrap_or(0);
    let mut received = 0;
    let mut hasher = Sha256::new();
    while let Some(chunk) = body.next(cancel)? {
        file.write_all(chunk)
            .map_err(|error| Problem::file(&error))?;
        hasher.update(chunk);
        received += chunk.len() as u64;
        progress(received, total);
    }
    if hasher.finalize()[..] != hash {
        return Err(Problem::Invalid);
    }

    // An open file that others cannot rename cannot be renamed by us either.
    drop(file);
    let path = own_folder.join(name);
    fs::rename(&part, &path)
        .and_then(|()| Installer::hold(path, hash))
        .map_err(|error| Problem::file(&error))
}
