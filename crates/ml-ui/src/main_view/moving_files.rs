//! Moving the files of an image.
//!
//! While they are on their way, nothing may edit the image: its label would be
//! written to the old place again. `Work::removed` is what prevents that, so it comes
//! first. The screen over the window and the keys that are dropped only make it look
//! that way: Enter still presses a focused button, and a work can finish something in
//! the background.

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::WindowExt;
use gpui_kit::component::notification::NotificationType;
use gpui_kit::prelude::*;
use gpui_kit::{Context, KeyDownEvent, SharedString, TestSupportExt, Window, div};
use ml_files::{
    ImageFile, MoveProblem, Restored, delete_image, folder_key, label_path, restore_image,
};
use ml_session::{DELETED_FOLDER, Saver};

use super::MainView;
use super::notice;
use super::unsaved::shown_path;
use crate::dialog::{Act, Buttons};
use crate::mode_view::Work;
use crate::texts;

/// Which image is on its way. At the end only this counts, and not the current image.
pub struct Moving {
    opened: u64,
    index: usize,
    /// The last list that was asked for meanwhile, for each time a folder was opened.
    lists: HashMap<u64, Option<Vec<usize>>>,
    /// The user wants to close the window.
    closing: bool,
}

impl Moving {
    pub fn list_later(&mut self, opened: u64, matches: Option<Vec<usize>>) {
        self.lists.insert(opened, matches);
    }
}

/// An image that can be restored.
pub struct Deleted {
    index: usize,
    /// Where it is in `.deleted`.
    file: PathBuf,
}

/// Why the files are where they were.
enum Problem {
    /// The edits of this label cannot be saved.
    Unsaved(PathBuf),
    Move(MoveProblem),
}

impl Problem {
    /// Whether the label was moved away from this image and could not be moved back.
    fn is_label_lost(&self, image: &Path) -> bool {
        match self {
            Self::Move(MoveProblem::Failed(file)) => file.parent() != image.parent(),
            _ => false,
        }
    }

    fn not_deleted(&self, root: Option<&Path>) -> String {
        match self {
            Self::Unsaved(label) => texts::not_deleted_unsaved(shown_path(label, root)),
            Self::Move(MoveProblem::Exists(file) | MoveProblem::Failed(file)) => {
                texts::not_deleted(shown_path(file, root))
            }
        }
    }

    fn not_restored(&self, root: Option<&Path>) -> String {
        match self {
            Self::Unsaved(label) => texts::not_restored_unsaved(shown_path(label, root)),
            Self::Move(MoveProblem::Exists(file)) => {
                texts::not_restored_file_exists(shown_path(file, root))
            }
            Self::Move(MoveProblem::Failed(file)) => texts::not_restored(shown_path(file, root)),
        }
    }
}

impl MainView {
    /// Does not ask: the image can be restored.
    pub(super) fn delete_by_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = &event.keystroke;
        let is_delete =
            matches!(key.key.as_str(), "delete" | "backspace") && !key.modifiers.modified();
        if is_delete && self.is_key_for_image(event, window, cx) {
            self.delete_current(window, cx);
        }
    }

    pub(super) fn ask_to_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asked = self.current();
        let Some(name) = self.current_file().map(|file| file.name.clone()) else {
            return;
        };
        let this = cx.weak_entity();
        let confirm: Act = Rc::new(move |window, cx| {
            this.update(cx, |this, cx| {
                this.close_dialog(window, cx);
                // A filter can change the current image at any time.
                if this.current() == asked && !this.is_busy() {
                    this.delete_current(window, cx);
                }
            })
            .ok();
        });
        let buttons = Buttons {
            cancel_id: "delete-image-cancel",
            cancel_label: texts::cancel(),
            cancel: self.dialog_closer(cx),
            escape: self.dialog_closer(cx),
            confirm_id: "delete-image-confirm",
            confirm_label: texts::delete(),
            confirm,
        };
        let text = SharedString::from(texts::delete_image(&name));
        let focus = cx.focus_handle();
        let body_focus = focus.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            let body = div()
                .id("delete-image")
                .track_focus(&body_focus)
                .aria_label(text.clone())
                .child(text.clone())
                .test_support();
            buttons.add_to(dialog.title(texts::delete_image_title()).child(body), true)
        });
        // Otherwise the dialog focuses the button that cancels, and Enter would press
        // it.
        focus.focus(window, cx);
    }

    fn delete_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_packing() || self.session.is_trash() {
            return;
        }
        let (Some((opened, index)), Some(folder), Some(file)) =
            (self.current(), self.session.folder(), self.current_file())
        else {
            return;
        };
        let (root, image) = (folder.root.clone(), file.path.clone());
        let saver = self.session.saver();
        let delete = {
            let image = image.clone();
            move || {
                settle(&saver, &image)?;
                delete_image(&root, &image).map_err(Problem::Move)
            }
        };
        let end = move |this: &mut Self,
                        result: Result<ml_files::Deleted, Problem>,
                        window: &mut Window,
                        cx: &mut Context<Self>| {
            match result {
                Ok(deleted) => {
                    this.deleted.push(Deleted {
                        index,
                        file: deleted.image,
                    });
                    this.change_session(|session| session.remove(index), window, cx);
                    false
                }
                Err(problem) => {
                    if problem.is_label_lost(&image) {
                        this.lost_labels.push((opened, index));
                    }
                    this.reread(opened, index, window, cx);
                    let root = this.root().map(Path::to_path_buf);
                    let text = move || problem.not_deleted(root.as_deref());
                    notice::show_move(NotificationType::Error, text, window, cx);
                    true
                }
            }
        };
        let work = self.working.as_ref().map(|working| working.work.clone());
        self.move_files((opened, index), work, delete, end, window, cx);
    }

    pub(super) fn restore_last(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_packing() {
            return;
        }
        let Some(folder) = self.session.folder() else {
            return;
        };
        // Also when it fails: the images deleted before must not have to wait for
        // this one.
        let Some(Deleted { index, file }) = self.deleted.pop() else {
            return;
        };
        let opened = folder.opened;
        let trash = folder.root.join(DELETED_FOLDER);
        let image = folder.images[index].clone();
        let saver = self.session.saver();
        let restore = move || {
            settle(&saver, &image.path)?;
            let restored = restore_image(&trash, &file).map_err(Problem::Move)?;
            Ok((restored, image.name))
        };
        let end = move |this: &mut Self,
                        result: Result<(Restored, String), Problem>,
                        window: &mut Window,
                        cx: &mut Context<Self>| {
            match result {
                Ok((restored, name)) => {
                    this.reread(opened, index, window, cx);
                    this.change_session(|session| session.put_back(index), window, cx);
                    if restored.kept_label {
                        let text = move || texts::kept_label(&name);
                        notice::show_move(NotificationType::Info, text, window, cx);
                    }
                    true
                }
                Err(problem) => {
                    let root = this.root().map(Path::to_path_buf);
                    let text = move || {
                        let reason = problem.not_restored(root.as_deref());
                        format!("{reason}\n{}", texts::try_in_trash())
                    };
                    notice::show_move(NotificationType::Error, text, window, cx);
                    false
                }
            }
        };
        self.move_files((opened, index), None, restore, end, window, cx);
    }

    /// Restores a deleted image that is shown.
    pub(super) fn restore_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_packing() || !self.session.is_trash() {
            return;
        }
        let (Some((opened, index)), Some(folder), Some(image)) =
            (self.current(), self.session.folder(), self.current_file())
        else {
            return;
        };
        let (trash, image) = (folder.root.clone(), image.clone());
        let restore = {
            let file = image.path.clone();
            move || restore_image(&trash, &file).map_err(Problem::Move)
        };
        let end = move |this: &mut Self,
                        result: Result<Restored, Problem>,
                        window: &mut Window,
                        cx: &mut Context<Self>| {
            match result {
                Ok(restored) => {
                    let file = folder_key(&image.path);
                    this.deleted
                        .retain(|deleted| folder_key(&deleted.file) != file);
                    let image = moved_to(restored.image, image);
                    if restored.kept_label {
                        let name = image.name.clone();
                        let text = move || texts::kept_label(&name);
                        notice::show_move(NotificationType::Info, text, window, cx);
                    }
                    if let Some(outside) = &mut this.outside {
                        outside.restored.push(image);
                    }
                    this.change_session(|session| session.remove(index), window, cx);
                    false
                }
                Err(problem) => {
                    this.reread(opened, index, window, cx);
                    let root = this.root().map(Path::to_path_buf);
                    let text = move || problem.not_restored(root.as_deref());
                    notice::show_move(NotificationType::Error, text, window, cx);
                    true
                }
            }
        };
        let work = self.working.as_ref().map(|working| working.work.clone());
        self.move_files((opened, index), work, restore, end, window, cx);
    }

    /// Runs `job` in the background and then `end`, which returns whether the image
    /// is listed after that. `image` is which time the folder was opened and the index.
    /// `work` has to stop editing it first; `None` when it is deleted already.
    fn move_files<T: Send + 'static>(
        &mut self,
        (opened, index): (u64, usize),
        work: Option<Rc<dyn Work>>,
        job: impl FnOnce() -> T + Send + 'static,
        end: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) -> bool + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        notice::clear_move(window, cx);
        self.moving = Some(Moving {
            opened,
            index,
            lists: HashMap::new(),
            closing: false,
        });
        // The screen does not keep the release of the mouse from the canvas.
        self.canvas.update(cx, |canvas, cx| canvas.drop_buttons(cx));
        cx.notify();

        let this = cx.weak_entity();
        window.defer(cx, move |window, cx| {
            if let Some(work) = work {
                work.removed(index, cx);
            }
            let moved = cx.background_spawn(async move { job() });
            this.update(cx, |_, cx| {
                cx.spawn_in(window, async move |this, cx| {
                    let result = moved.await;
                    this.update_in(cx, |this, window, cx| {
                        let is_listed = end(this, result, window, cx);
                        this.end_move(is_listed, window, cx);
                    })
                    .ok();
                })
                .detach();
            })
            .ok();
        });
    }

    fn end_move(&mut self, is_listed: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(moving) = self.moving.take() else {
            return;
        };
        cx.notify();
        for (opened, mut matches) in moving.lists {
            // The filter took it for a deleted image.
            if let Some(matches) = &mut matches
                && is_listed
                && opened == moving.opened
            {
                matches.push(moving.index);
            }
            self.list_only(opened, matches, window, cx);
        }
        if moving.closing {
            self.close(window, cx);
        }
    }

    /// Whether files are being moved. The window closes at the end then.
    pub(super) fn close_after_move(&mut self) -> bool {
        if let Some(moving) = &mut self.moving {
            moving.closing = true;
        }
        self.moving.is_some()
    }

    /// The files of this image are back, or never left. While they were on their way,
    /// a read may have found no file or half of one.
    pub(super) fn reread(
        &mut self,
        opened: u64,
        index: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.canvas
            .update(cx, |canvas, cx| canvas.forget(opened, index, cx));
        self.thumbnails
            .update(cx, |thumbnails, cx| thumbnails.forget(opened, index, cx));
        if self.lost_labels.contains(&(opened, index)) {
            return;
        }
        if let Some(working) = &self.working {
            let work = working.work.clone();
            window.defer(cx, move |_, cx| work.returned(index, cx));
        }
    }

    /// Covers the whole window, so that nothing below hears of the mouse.
    pub(super) fn move_screen(&self) -> Option<impl IntoElement> {
        self.moving.as_ref().map(|_| {
            div()
                .id("moving")
                .occlude()
                .absolute()
                .inset_0()
                .test_support()
        })
    }

    /// The folder that the user opened.
    pub(super) fn root(&self) -> Option<&Path> {
        match &self.outside {
            Some(outside) => Some(&outside.root),
            None => self.session.folder().map(|folder| folder.root.as_path()),
        }
    }
}

/// The name can be another one now: deleting may have added a number to it.
fn moved_to(path: PathBuf, image: ImageFile) -> ImageFile {
    let name = path
        .file_name()
        .map_or(image.name, |name| name.to_string_lossy().into_owned());
    ImageFile {
        path,
        name,
        bytes: image.bytes,
    }
}

/// Waits until the label of this image is on the disk.
fn settle(saver: &Saver, image: &Path) -> Result<(), Problem> {
    let label = label_path(image);
    if saver.settle(&label) {
        Ok(())
    } else {
        Err(Problem::Unsaved(label))
    }
}
