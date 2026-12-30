#[cfg(test)]
mod tests;

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use gpui_kit::assets::IconName;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::notification::NotificationType;
use gpui_kit::component::{Disableable, WindowExt};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, SharedString, TestSupportExt, Window, div};
use ml_files::{PackEnd, folder_key, pack};

use super::MainView;
use super::notice;
use super::toolbar::tool;
use super::unsaved::{list, shown_path};
use crate::dialog::{self, Act, Buttons};
use crate::texts;

const SETTINGS_FILE: &str = ".labeler.conf";

pub struct Packing {
    root: PathBuf,
    to: PathBuf,
    cancel: Arc<AtomicBool>,
    step: Step,
    closing: Closing,
}

#[derive(Clone, Copy)]
enum Closing {
    No,
    Asking(After, DialogId),
    Decided(After),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum After {
    Close,
    Update,
}

enum Step {
    Saving,
    Packing(Option<(usize, usize)>),
}

impl Packing {
    fn new(root: PathBuf, to: PathBuf) -> Self {
        Self {
            root,
            to,
            cancel: Arc::default(),
            step: Step::Saving,
            closing: Closing::No,
        }
    }

    fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

impl MainView {
    pub(super) fn is_packing(&self) -> bool {
        self.packing.is_some()
    }

    fn choose_zip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(folder) = self.session.folder() else {
            return;
        };
        let root = folder.root.clone();
        let choice =
            cx.prompt_for_new_path(root.parent().unwrap_or(&root), Some(&suggested_name(&root)));
        self.system_dialog_open = true;
        cx.spawn_in(window, async move |this, cx| {
            let chosen = choice.await.ok().and_then(Result::ok).flatten();
            let zip = match chosen {
                Some(chosen) => {
                    let look = cx.background_spawn(async move {
                        let to = with_extension(&chosen);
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
            cancel_label: texts::cancel(),
            cancel: self.dialog_closer(cx),
            escape: self.dialog_closer(cx),
            confirm_id: "pack-replace-confirm",
            confirm_label: texts::replace(),
            confirm,
        };
        let title = texts::replace_file_title();
        dialog::ask("pack-replace", title, text, buttons, window, cx);
    }

    fn start_packing(
        &mut self,
        root: PathBuf,
        to: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_packing() {
            return;
        }
        notice::clear_pack(window, cx);
        self.packing = Some(Packing::new(root, to));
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
        let Some(packing) = &mut self.packing else {
            return;
        };
        if packing.is_cancelled() {
            self.end_packing(PackEnd::Cancelled, window, cx);
            return;
        }
        let unsaved = unsaved_in(self.session.saver().failures(), &packing.root);
        if !unsaved.is_empty() {
            let root = self.root().map(Path::to_path_buf);
            let text = move || {
                let files = list(&unsaved, root.as_deref());
                format!("{}\n{files}", texts::not_packed_unsaved())
            };
            self.finish_packing(NotificationType::Error, text, window, cx);
            return;
        }
        packing.step = Step::Packing(None);
        cx.notify();

        let (root, to) = (packing.root.clone(), packing.to.clone());
        let cancel = packing.cancel.clone();
        let counts = Arc::new((AtomicUsize::new(0), AtomicUsize::new(0)));
        let (sender, changes) = async_channel::bounded(1);
        let packed = cx.background_spawn({
            let counts = counts.clone();
            async move {
                pack(&root, &to, &cancel, &|done, total| {
                    counts.0.store(done, Ordering::Relaxed);
                    counts.1.store(total, Ordering::Relaxed);
                    let _ = sender.try_send(());
                })
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            while changes.recv().await.is_ok() {
                let (done, total) = &*counts;
                let progress = (done.load(Ordering::Relaxed), total.load(Ordering::Relaxed));
                this.update(cx, |this, cx| this.set_progress(progress, cx))
                    .ok();
            }
            let end = packed.await;
            this.update_in(cx, |this, window, cx| this.end_packing(end, window, cx))
                .ok();
        })
        .detach();
    }

    fn set_progress(&mut self, progress: (usize, usize), cx: &mut Context<Self>) {
        if let Some(packing) = &mut self.packing {
            packing.step = Step::Packing(Some(progress));
            cx.notify();
        }
    }

    pub(super) fn cancel_packing(&mut self, cx: &mut Context<Self>) {
        if let Some(packing) = &self.packing {
            packing.cancel.store(true, Ordering::Relaxed);
            cx.notify();
        }
    }

    fn end_packing(&mut self, end: PackEnd, window: &mut Window, cx: &mut Context<Self>) {
        let type_ = match &end {
            PackEnd::Done(_) => NotificationType::Success,
            PackEnd::Cancelled => NotificationType::Info,
            PackEnd::Failed { .. } => NotificationType::Error,
        };
        let root = self.root().map(Path::to_path_buf);
        let text = move || match &end {
            PackEnd::Done(count) => texts::packed(*count),
            PackEnd::Cancelled => texts::packing_cancelled().to_string(),
            PackEnd::Failed { file, reason } => {
                texts::not_packed(shown_path(file, root.as_deref()), reason)
            }
        };
        self.finish_packing(type_, text, window, cx);
    }

    fn finish_packing(
        &mut self,
        type_: NotificationType,
        text: impl Fn() -> String + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(packing) = self.packing.take() else {
            return;
        };
        cx.notify();
        notice::show_pack(type_, text, window, cx);
        match packing.closing {
            Closing::No => {}
            Closing::Asking(after, dialog) => {
                window.close_dialog_by_id(dialog, cx);
                if after == After::Update {
                    self.update_answered(window, cx);
                }
            }
            Closing::Decided(After::Close) => self.close(window, cx),
            Closing::Decided(After::Update) => self.update_answered(window, cx),
        }
    }

    pub(super) fn close_after_packing(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.stop_packing_for(After::Close, window, cx)
    }

    pub(super) fn update_after_packing(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.stop_packing_for(After::Update, window, cx)
    }

    fn stop_packing_for(
        &mut self,
        after: After,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(packing) = &mut self.packing else {
            return false;
        };
        if matches!(packing.closing, Closing::No) {
            packing.closing = Closing::Asking(after, ask_to_cancel(after, window, cx));
        }
        true
    }

    fn answer_closing(&mut self, cancels: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(packing) = &mut self.packing else {
            return;
        };
        let Closing::Asking(after, dialog) = packing.closing else {
            return;
        };
        window.close_dialog_by_id(dialog, cx);
        if cancels {
            packing.closing = Closing::Decided(after);
            self.cancel_packing(cx);
        } else {
            packing.closing = Closing::No;
            if after == After::Update {
                self.stop_update(window, cx);
            }
        }
    }

    pub(super) fn is_closing_after_packing(&self) -> bool {
        self.packing.as_ref().is_some_and(|packing| {
            matches!(
                packing.closing,
                Closing::Asking(After::Close, _) | Closing::Decided(After::Close)
            )
        })
    }

    pub(super) fn close_instead_of_update(&mut self) {
        if let Some(packing) = &mut self.packing
            && matches!(packing.closing, Closing::Decided(After::Update))
        {
            packing.closing = Closing::Decided(After::Close);
        }
    }

    pub(super) fn forget_update_after_packing(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(packing) = &mut self.packing else {
            return;
        };
        match packing.closing {
            Closing::Asking(After::Update, dialog) => {
                packing.closing = Closing::No;
                window.close_dialog_by_id(dialog, cx);
            }
            Closing::Decided(After::Update) => packing.closing = Closing::No,
            _ => {}
        }
    }

    pub(super) fn pack_tools(&self, cx: &Context<Self>) -> Option<AnyElement> {
        if let Some(packing) = &self.packing {
            return Some(Self::pack_progress(packing, cx).into_any_element());
        }
        if self.session.folder().is_none() || self.session.is_trash() {
            return None;
        }
        let button = tool("toolbar-pack", texts::pack())
            .icon(IconName::Package)
            .on_click(Self::on_free(cx, Self::choose_zip));
        Some(button.into_any_element())
    }

    fn pack_progress(packing: &Packing, cx: &Context<Self>) -> impl IntoElement {
        let text = SharedString::from(progress_text(&packing.step));
        let cancel = matches!(packing.step, Step::Packing(_)).then(|| {
            tool("pack-cancel", texts::cancel_packing())
                .icon(IconName::Close)
                .disabled(packing.is_cancelled())
                .on_click(cx.listener(|this, _, _, cx| this.cancel_packing(cx)))
        });
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                div()
                    .id("pack-progress")
                    .aria_label(text.clone())
                    .px_1()
                    .text_sm()
                    .child(text)
                    .test_support(),
            )
            .children(cancel)
    }
}

fn progress_text(step: &Step) -> String {
    match step {
        Step::Saving => texts::saving().to_string(),
        Step::Packing(None) => texts::packing().to_string(),
        &Step::Packing(Some((done, total))) => texts::packing_progress(done, total),
    }
}

fn ask_to_cancel(after: After, window: &mut Window, cx: &mut Context<MainView>) -> DialogId {
    let this = cx.weak_entity();
    let answer = |cancels| -> Act {
        let this = this.clone();
        Rc::new(move |window, cx| {
            this.update(cx, |this, cx| this.answer_closing(cancels, window, cx))
                .ok();
        })
    };
    let (id, text, cancel_id, confirm_id, confirm_label) = match after {
        After::Close => (
            "pack-close",
            texts::close_packing_warning(),
            "pack-close-continue",
            "pack-close-cancel",
            texts::cancel_packing_and_close(),
        ),
        After::Update => (
            "update-packing",
            texts::update_packing_warning(),
            "update-packing-continue",
            "update-packing-cancel",
            texts::cancel_packing_and_update(),
        ),
    };
    let buttons = Buttons {
        cancel_id,
        cancel_label: texts::go_on_packing(),
        cancel: answer(false),
        escape: answer(false),
        confirm_id,
        confirm_label,
        confirm: answer(true),
    };
    dialog::ask(id, texts::still_packing(), text, buttons, window, cx)
}

fn suggested_name(root: &Path) -> String {
    match root.file_name() {
        Some(name) => format!("{}.zip", name.to_string_lossy()),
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

fn may_exist(file: &Path) -> bool {
    !fs::symlink_metadata(file).is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
}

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
