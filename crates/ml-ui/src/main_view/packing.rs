//! Packing the open folder into a zip file.
//!
//! This belongs to the window and not to the folder: it goes on when another folder
//! opens.

#[cfg(test)]
mod tests;

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::AtomicBool;

use gpui_kit::assets::IconName;
use gpui_kit::component::Disableable;
use gpui_kit::component::button::Button;
use gpui_kit::component::notification::NotificationType;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Window};
use ml_files::{PackEnd, folder_key, pack};

use super::MainView;
use super::notice;
use super::toolbar::tool;
use super::unsaved::{list, shown_path};
use crate::dialog::{self, Act, Buttons};
use crate::texts;

const SETTINGS_FILE: &str = ".labeler.conf";

/// From the moment the last edits are being saved until the zip is there.
pub struct Packing {
    root: PathBuf,
    to: PathBuf,
}

impl MainView {
    fn choose_zip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(folder) = self.session.folder() else {
            return;
        };
        let root = folder.root.clone();
        let choice =
            cx.prompt_for_new_path(root.parent().unwrap_or(&root), Some(&suggested_name(&root)));
        self.system_dialog_open = true;
        cx.spawn_in(window, async move |this, cx| {
            // A dialog that cannot be shown counts as cancelled.
            let chosen = choice.await.ok().and_then(Result::ok).flatten();
            let zip = match chosen {
                Some(chosen) => {
                    let look = cx.background_spawn(async move {
                        let to = with_extension(&chosen);
                        // The system asked about the name that the user chose.
                        let must_ask = to != chosen && may_exist(&to);
                        (to, must_ask)
                    });
                    Some(look.await)
                }
                None => None,
            };
            this.update_in(cx, |this, window, cx| {
                this.system_dialog_open = false;
                match zip {
                    Some((to, true)) => this.ask_to_replace(root, to, window, cx),
                    Some((to, false)) => this.start_packing(root, to, window, cx),
                    None => {}
                }
            })
            .ok();
        })
        .detach();
    }

    fn ask_to_replace(
        &mut self,
        root: PathBuf,
        to: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = to.file_name().unwrap_or_default().to_string_lossy();
        let text = texts::replace_file(&name);
        let this = cx.weak_entity();
        let confirm: Act = Rc::new(move |window, cx| {
            this.update(cx, |this, cx| {
                this.close_dialog(window, cx);
                this.start_packing(root.clone(), to.clone(), window, cx);
            })
            .ok();
        });
        let buttons = Buttons {
            cancel_id: "pack-replace-cancel",
            cancel_label: texts::CANCEL,
            cancel: self.dialog_closer(cx),
            escape: self.dialog_closer(cx),
            confirm_id: "pack-replace-confirm",
            confirm_label: texts::REPLACE,
            confirm,
        };
        let title = texts::REPLACE_FILE;
        dialog::ask("pack-replace", title, text, buttons, window, cx);
    }

    /// Saves everything first, so that the last edits are in the zip.
    fn start_packing(
        &mut self,
        root: PathBuf,
        to: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.packing.is_some() {
            return;
        }
        notice::clear_pack(window, cx);
        self.packing = Some(Packing { root, to });
        cx.notify();
        let saver = self.session.saver();
        let settled = cx.background_spawn(async move { saver.settle_all() });
        cx.spawn_in(window, async move |this, cx| {
            settled.await;
            this.update_in(cx, |this, window, cx| this.pack_saved(window, cx))
                .ok();
        })
        .detach();
    }

    fn pack_saved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(packing) = &self.packing else {
            return;
        };
        let unsaved = unsaved_in(self.session.saver().failures(), &packing.root);
        if !unsaved.is_empty() {
            let files = list(&unsaved, self.root());
            let text = format!("{}\n{files}", texts::NOT_PACKED_UNSAVED);
            self.finish_packing(NotificationType::Error, text, window, cx);
            return;
        }
        let (root, to) = (packing.root.clone(), packing.to.clone());
        let packed = cx
            .background_spawn(async move { pack(&root, &to, &AtomicBool::new(false), &|_, _| {}) });
        cx.spawn_in(window, async move |this, cx| {
            let end = packed.await;
            this.update_in(cx, |this, window, cx| this.end_packing(end, window, cx))
                .ok();
        })
        .detach();
    }

    fn end_packing(&mut self, end: PackEnd, window: &mut Window, cx: &mut Context<Self>) {
        let (type_, text) = match end {
            PackEnd::Done(count) => (NotificationType::Success, texts::packed(count)),
            PackEnd::Cancelled => (NotificationType::Info, texts::PACKING_CANCELLED.to_string()),
            PackEnd::Failed { file, reason } => {
                let text = texts::not_packed(shown_path(&file, self.root()), &reason);
                (NotificationType::Error, text)
            }
        };
        self.finish_packing(type_, text, window, cx);
    }

    fn finish_packing(
        &mut self,
        type_: NotificationType,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.packing = None;
        cx.notify();
        notice::show_pack(type_, text, window, cx);
    }

    /// Only there while a folder is open that does not hold deleted images.
    pub(super) fn pack_button(&self, cx: &Context<Self>) -> Option<Button> {
        if self.session.folder().is_none() || self.session.is_trash() {
            return None;
        }
        let button = tool("toolbar-pack", texts::PACK)
            .icon(IconName::Package)
            .disabled(self.packing.is_some())
            .on_click(Self::on_free(cx, Self::choose_zip));
        Some(button)
    }
}

fn suggested_name(root: &Path) -> String {
    match root.file_name() {
        Some(name) => format!("{}.zip", name.to_string_lossy()),
        // A whole drive.
        None => "package.zip".to_string(),
    }
}

/// The system dialog leaves it to us to add the extension.
fn with_extension(file: &Path) -> PathBuf {
    let name = file.file_name().map(OsStr::to_ascii_lowercase);
    if name.is_some_and(|name| name.as_encoded_bytes().ends_with(b".zip")) {
        return file.to_path_buf();
    }
    // Not `Path::with_extension`, which makes `2026.zip` out of `2026.12`.
    let mut named = file.as_os_str().to_os_string();
    named.push(".zip");
    named.into()
}

/// Also when the system cannot tell: asking once too often loses nothing.
fn may_exist(file: &Path) -> bool {
    !fs::symlink_metadata(file).is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
}

/// The files that belong into a zip of `root`. Its own settings do not.
fn unsaved_in(files: Vec<PathBuf>, root: &Path) -> Vec<PathBuf> {
    let settings = folder_key(&root.join(SETTINGS_FILE));
    let root = folder_key(root);
    let is_inside = |file: &Path| {
        let mut folders = file.ancestors().skip(1);
        folders.any(|folder| folder_key(folder) == root)
    };
    files
        .into_iter()
        .filter(|file| is_inside(file) && folder_key(file) != settings)
        .collect()
}
