//! Telling the user about files that could not be saved.

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use gpui_kit::{Context, Window};
use ml_files::folder_key;

use super::{MainView, notice};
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
        } else {
            let text = format!("{}\n{}", texts::NOT_SAVED, self.list(&files));
            notice::show_failed_saves(text, window, cx);
        }
    }

    fn list(&self, files: &[PathBuf]) -> String {
        let root = self.session.folder().map(|folder| folder.root.as_path());
        list(files, root)
    }
}

/// One file per line, and how many more there are.
fn list(files: &[PathBuf], root: Option<&Path>) -> String {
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

/// Relative for a file in the open folder.
fn shown_path<'a>(file: &'a Path, root: Option<&Path>) -> &'a Path {
    // `strip_prefix` alone takes another spelling of the folder for another one.
    root.map(folder_key)
        .and_then(|root| file.ancestors().find(|folder| folder_key(folder) == root))
        .and_then(|folder| file.strip_prefix(folder).ok())
        .unwrap_or(file)
}
