//! Telling the user about files that could not be saved.

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::WindowExt;
use gpui_kit::prelude::*;
use gpui_kit::{Context, SharedString, TestSupportExt, Window, div};
use ml_files::folder_key;

use super::{MainView, notice};
use crate::dialog::{Act, Buttons, closer};
use crate::texts;

const FILES_TO_LIST: usize = 5;

impl MainView {
    /// Keeps the notice up to date from now on.
    pub(super) fn watch_failed_saves(&self, window: &Window, cx: &mut Context<Self>) {
        // One signal is enough: whoever gets it looks at all failures.
        let (sender, changes) = async_channel::bounded(1);
        self.session.saver().on_change(move || {
            // Fails when a signal waits already or the window is gone.
            let _ = sender.try_send(());
        });
        cx.spawn_in(window, async move |this, cx| {
            while changes.recv().await.is_ok() {
                let updated =
                    this.update_in(cx, |this, window, cx| this.update_save_notice(window, cx));
                if updated.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// Also for another folder, because that changes how the files are written.
    pub(super) fn update_save_notice(&self, window: &mut Window, cx: &mut Context<Self>) {
        let files = self.session.saver().failures();
        if files.is_empty() {
            notice::clear_failed_saves(window, cx);
            return;
        }
        let root = self.session.folder().map(|folder| folder.root.clone());
        let text = move || not_saved(&files, root.as_deref());
        notice::show_failed_saves(text, window, cx);
    }

    /// Whether the window can close. It cannot while an update installs, which closes it
    /// itself. It cannot while files are being moved either; it closes after that. When a zip is being made or something is not saved, asks
    /// the user.
    pub(super) fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.updating.is_installing() {
            return false;
        }
        self.close_instead_of_update();
        // Without asking: it can be downloaded again.
        self.stop_update(window, cx);
        // Before everything else: what is known about the images is not right until
        // their files have arrived.
        if self.close_after_move() {
            return false;
        }
        if self.close_after_packing(window, cx) {
            return false;
        }
        if self.save_everything(window, cx).is_empty() {
            return true;
        }
        if self.asking_to_close {
            // Other files may have failed this time.
            window.refresh();
        } else {
            self.ask_to_close(window, cx);
        }
        false
    }

    /// For when the app may end. Waits until everything was tried once, and returns the
    /// files that could not be saved.
    pub(super) fn save_everything(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<PathBuf> {
        self.leave_trash(window, cx);
        self.save_all_time(cx);
        self.session.finish();
        self.session.saver().failures()
    }

    /// Like the user does it.
    pub(super) fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.may_close(window, cx) {
            window.remove_window();
        }
    }

    fn ask_to_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.asking_to_close = true;
        let this = cx.weak_entity();
        let retry: Act = Rc::new({
            let this = this.clone();
            move |window, cx| {
                this.update(cx, |this, cx| {
                    this.session.saver().retry();
                    this.close(window, cx);
                })
                .ok();
            }
        });
        let go_back: Act = Rc::new({
            let this = this.clone();
            // The user can close the window at any time, also while typing.
            let close = closer(window, cx);
            move |window, cx| {
                this.update(cx, |this, _| this.asking_to_close = false).ok();
                close(window, cx);
            }
        });
        let buttons = Buttons {
            cancel_id: "unsaved-discard",
            cancel_label: texts::discard_and_close(),
            // Does not ask again.
            cancel: Rc::new(|window, _| window.remove_window()),
            escape: go_back,
            confirm_id: "unsaved-retry",
            confirm_label: texts::retry(),
            confirm: retry,
        };
        let focus = cx.focus_handle();
        let body_focus = focus.clone();
        window.open_dialog(cx, move |dialog, _, cx| {
            let files = this.read_with(cx, |this, _| this.failed_saves());
            let files = SharedString::from(files.ok().flatten().unwrap_or_default());
            let body = div()
                .id("unsaved")
                .track_focus(&body_focus)
                .aria_label(files.clone())
                .flex()
                .flex_col()
                .gap_3()
                .child(texts::close_unsaved_warning())
                .child(files)
                .test_support();
            buttons.add_to(dialog.title(texts::close_unsaved()).child(body), true)
        });
        // Otherwise the dialog focuses the button that discards, and Enter would
        // press it.
        focus.focus(window, cx);
    }

    /// The files that could not be saved, as they are shown. `None` when there
    /// are none.
    fn failed_saves(&self) -> Option<String> {
        let files = self.session.saver().failures();
        let root = self.session.folder().map(|folder| folder.root.as_path());
        (!files.is_empty()).then(|| list(&files, root))
    }
}

pub(super) fn not_saved(files: &[PathBuf], root: Option<&Path>) -> String {
    format!("{}\n{}", texts::not_saved(), list(files, root))
}

/// One file per line, and how many more there are.
pub(super) fn list(files: &[PathBuf], root: Option<&Path>) -> String {
    let mut lines: Vec<_> = files
        .iter()
        .take(FILES_TO_LIST)
        .map(|file| shown_path(file, root).display().to_string())
        .collect();
    if files.len() > FILES_TO_LIST {
        lines.push(texts::more_files(files.len() - FILES_TO_LIST));
    }
    lines.join("\n")
}

/// Relative for a file in the open folder, but not for the folder itself.
pub(super) fn shown_path<'a>(file: &'a Path, root: Option<&Path>) -> &'a Path {
    // `strip_prefix` alone takes another spelling of the folder for another one.
    root.map(folder_key)
        .and_then(|root| file.ancestors().find(|folder| folder_key(folder) == root))
        .and_then(|folder| file.strip_prefix(folder).ok())
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(file)
}
