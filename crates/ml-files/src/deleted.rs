use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use crate::scan::has_image_extension;
use crate::text::label_path;

const DELETED_FOLDER: &str = ".deleted";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deleted {
    /// Where the image is now, inside `.deleted`.
    pub image: PathBuf,
}

/// Why nothing was moved, and which file is the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveProblem {
    /// This file is in the way.
    Exists(PathBuf),
    /// This file cannot be moved. When it is a label that is not next to its
    /// image, the label was moved, could not be moved back and is still there.
    Failed(PathBuf),
}

/// Moves an image and its label to the same subfolder of `<root>\.deleted`.
/// Moves both or neither. When the name is taken there, both get a new one:
/// `a.jpg` becomes `a.deleted-2.jpg`. The label is copied instead when another
/// image uses it too. Nothing may be writing the label meanwhile.
pub fn delete_image(root: &Path, image: &Path) -> Result<Deleted, MoveProblem> {
    let failed = || MoveProblem::Failed(image.to_path_buf());
    let source = Source::find(root, image)?;
    let folder = root.join(DELETED_FOLDER).join(source.subfolder);
    fs::create_dir_all(&folder).map_err(|_| failed())?;
    let stem = free_stem(&folder, source.stem).map_err(|_| failed())?;

    let to_image = folder.join(source.image_name(&stem));
    let label = source.label_move(&folder, &stem)?;
    move_together(image, &to_image, label.as_ref())?;
    Ok(Deleted { image: to_image })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restored {
    /// Where the image is now.
    pub image: PathBuf,
    /// The image uses a label that was already there. Its own label, if it has
    /// one, is still in `.deleted`.
    pub kept_label: bool,
}

/// Moves an image and its label from `.deleted` back to where they were, and
/// takes off the number that `delete_image` added. `deleted_root` is the
/// `.deleted` folder. Moves both or neither, and never replaces a file. Nothing
/// may be writing the label meanwhile.
pub fn restore_image(deleted_root: &Path, image: &Path) -> Result<Restored, MoveProblem> {
    let failed = || MoveProblem::Failed(image.to_path_buf());
    let source = Source::find(deleted_root, image)?;
    let root = deleted_root.parent().ok_or_else(failed)?;
    let folder = root.join(source.subfolder);
    fs::create_dir_all(&folder).map_err(|_| failed())?;

    let stem = without_number(source.stem).unwrap_or(source.stem);
    let to_image = folder.join(source.image_name(stem));
    check_free(image, &to_image)?;
    let other = other_image(&to_image, stem).map_err(|_| failed())?;
    let to_label = folder.join(label_name(stem));
    let kept_label = is_present(&to_label).map_err(|_| failed())?;
    let label = match other {
        Some(_) if kept_label => None,
        None if kept_label => return Err(MoveProblem::Exists(to_label)),
        // The label would become the label of that image too.
        Some(other) if source.label.is_some() => return Err(MoveProblem::Exists(other)),
        _ => source.label_move(&folder, stem)?,
    };
    move_together(image, &to_image, label.as_ref())?;
    Ok(Restored {
        image: to_image,
        kept_label,
    })
}

/// An image that is about to be moved.
struct Source<'a> {
    image: &'a Path,
    subfolder: &'a Path,
    stem: &'a OsStr,
    label: Option<PathBuf>,
}

impl<'a> Source<'a> {
    fn find(root: &Path, image: &'a Path) -> Result<Self, MoveProblem> {
        let failed = || MoveProblem::Failed(image.to_path_buf());
        let relative = image.strip_prefix(root).map_err(|_| failed())?;
        // `..` could lead out of the folder.
        if !relative
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
        {
            return Err(failed());
        }
        let (Some(subfolder), Some(stem)) = (relative.parent(), relative.file_stem()) else {
            return Err(failed());
        };
        if !is_present(image).map_err(|_| failed())? {
            return Err(failed());
        }
        let label = label_path(image);
        let has_label = is_present(&label).map_err(|_| MoveProblem::Failed(label.clone()))?;
        Ok(Self {
            image,
            subfolder,
            stem,
            label: has_label.then_some(label),
        })
    }

    /// The name of the image with another stem. `with_extension` would take the
    /// `.deleted-2` of a stem for an extension.
    fn image_name(&self, stem: &OsStr) -> OsString {
        let mut name = stem.to_os_string();
        if let Some(extension) = self.image.extension() {
            name.push(".");
            name.push(extension);
        }
        name
    }

    fn label_move(&self, folder: &Path, stem: &OsStr) -> Result<Option<LabelMove>, MoveProblem> {
        let Some(label) = &self.label else {
            return Ok(None);
        };
        let shared = other_image(self.image, self.stem)
            .map_err(|_| MoveProblem::Failed(self.image.to_path_buf()))?
            .is_some();
        Ok(Some(LabelMove {
            from: label.clone(),
            to: folder.join(label_name(stem)),
            copy: shared,
        }))
    }
}

struct LabelMove {
    from: PathBuf,
    to: PathBuf,
    /// Another image needs the label to stay.
    copy: bool,
}

impl LabelMove {
    fn run(&self) -> Result<(), MoveProblem> {
        let result = if self.copy {
            fs::copy(&self.from, &self.to).map(|_| ()).inspect_err(|_| {
                let _ = fs::remove_file(&self.to);
            })
        } else {
            fs::rename(&self.from, &self.to)
        };
        result.map_err(|_| MoveProblem::Failed(self.from.clone()))
    }

    fn undo(&self) -> Result<(), MoveProblem> {
        if self.copy {
            // The label itself never moved, so there is nothing to tell if the
            // copy stays.
            let _ = fs::remove_file(&self.to);
            return Ok(());
        }
        // A rename replaces a file that came back in the meantime.
        let free = is_present(&self.from).is_ok_and(|present| !present);
        if free && fs::rename(&self.to, &self.from).is_ok() {
            Ok(())
        } else {
            Err(MoveProblem::Failed(self.to.clone()))
        }
    }
}

/// The label goes first: if the image then stays, the label can go back.
fn move_together(
    image: &Path,
    to_image: &Path,
    label: Option<&LabelMove>,
) -> Result<(), MoveProblem> {
    // Neither a rename nor a copy stops at a file that is already there.
    check_free(image, to_image)?;
    if let Some(label) = label {
        check_free(&label.from, &label.to)?;
        label.run()?;
    }
    if fs::rename(image, to_image).is_err() {
        if let Some(label) = label {
            label.undo()?;
        }
        return Err(MoveProblem::Failed(image.to_path_buf()));
    }
    Ok(())
}

fn check_free(from: &Path, to: &Path) -> Result<(), MoveProblem> {
    match is_present(to) {
        Ok(false) => Ok(()),
        Ok(true) => Err(MoveProblem::Exists(to.to_path_buf())),
        Err(_) => Err(MoveProblem::Failed(from.to_path_buf())),
    }
}

/// Also true for a broken link, unlike `Path::exists`.
fn is_present(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// An image next to `image`, other than `image` itself, that has this stem and
/// so uses the same label. `image` does not have to exist.
fn other_image(image: &Path, stem: &OsStr) -> io::Result<Option<PathBuf>> {
    let own_name = image.file_name().map(lower_case);
    let stem = lower_case(stem);
    for entry in fs::read_dir(image.parent().unwrap_or(image))? {
        let entry = entry?;
        let path = entry.path();
        if has_image_extension(&path)
            && path.file_stem().map(lower_case).as_ref() == Some(&stem)
            && Some(lower_case(&entry.file_name())) != own_name
            && !entry.file_type()?.is_dir()
        {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

/// The stem for an image that is moved to `folder`, which no image or label
/// there has. A different extension counts too: an image must not end up next
/// to the label of another one.
fn free_stem(folder: &Path, stem: &OsStr) -> io::Result<OsString> {
    let mut taken = HashSet::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if has_image_extension(&path) || is_label(&path) {
            taken.extend(path.file_stem().map(lower_case));
        }
    }
    // Restoring takes one number off, so a stem that already looks numbered
    // needs another one to come back unchanged.
    if without_number(stem).is_none() && !taken.contains(&lower_case(stem)) {
        return Ok(stem.to_os_string());
    }
    let mut number = 2_u64;
    loop {
        let mut numbered = stem.to_os_string();
        numbered.push(format!(".deleted-{number}"));
        if !taken.contains(&lower_case(&numbered)) {
            return Ok(numbered);
        }
        number += 1;
    }
}

/// `a` for `a.deleted-2`.
fn without_number(stem: &OsStr) -> Option<&OsStr> {
    let stem = Path::new(stem);
    let number = stem.extension()?.to_str()?.strip_prefix("deleted-")?;
    let is_number = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
    if is_number { stem.file_stem() } else { None }
}

fn is_label(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("txt"))
}

fn label_name(stem: &OsStr) -> OsString {
    let mut name = stem.to_os_string();
    name.push(".txt");
    name
}

/// For comparing names, which Windows does without regard to case.
fn lower_case(name: &OsStr) -> String {
    name.to_string_lossy().to_lowercase()
}
