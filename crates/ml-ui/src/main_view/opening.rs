//! The way from choosing a folder to showing its images.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui_kit::component::ActiveTheme;
use gpui_kit::component::button::Button;
use gpui_kit::component::notification::NotificationType;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, AsyncWindowContext, Context, PathPromptOptions, SharedString, Task, TestSupportExt,
    WeakEntity, Window, div,
};
use ml_files::ScanEnd;
use ml_session::{ModeId, Next, Prepared};

use super::MainView;
use super::mode_picker::Question;
use super::notice::{self, FolderNotice};
use crate::texts;

/// The scan screen is there from the start of the scan until everything about
/// the folder is known. Also for the deleted images of the open folder.
pub struct Scanning {
    cancel: Arc<AtomicBool>,
    found: usize,
    /// Dropping it is what discards the result.
    _opening: Task<()>,
}

enum Outcome {
    Ready(Prepared),
    Cancelled,
    NotFound,
    Unreadable,
}

impl MainView {
    pub(super) fn choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let choice = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        self.system_dialog_open = true;
        cx.spawn_in(window, async move |this, cx| {
            // A dialog that cannot be shown counts as cancelled.
            let chosen = match choice.await {
                Ok(Ok(Some(folders))) => folders.into_iter().next(),
                _ => None,
            };
            this.update_in(cx, |this, window, cx| {
                this.system_dialog_open = false;
                if let Some(folder) = chosen {
                    this.open_folder(folder, window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn open_folder(
        &mut self,
        root: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folder = root.clone();
        self.scan(
            async move |cancel, this, cx| look_into(&folder, cancel, this, cx).await,
            move |this, outcome, window, cx| this.end_opening(&root, outcome, window, cx),
            window,
            cx,
        );
    }

    /// Shows the scan screen while `look` runs. `end` is not called when the user
    /// cancels.
    pub(super) fn scan<T: 'static>(
        &mut self,
        look: impl AsyncFnOnce(&Arc<AtomicBool>, &WeakEntity<Self>, &mut AsyncWindowContext) -> T
        + 'static,
        end: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let opening = cx.spawn_in(window, async move |this, cx| {
            let result = look(&stop, &this, cx).await;
            this.update_in(cx, |this, window, cx| {
                this.scanning = None;
                cx.notify();
                end(this, result, window, cx);
            })
            .ok();
        });
        self.scanning = Some(Scanning {
            cancel,
            found: 0,
            _opening: opening,
        });
        cx.notify();
    }

    /// Does not wait for the scan to stop: a folder on a network that is down
    /// can take long to answer.
    pub(super) fn cancel_scan(&mut self, cx: &mut Context<Self>) {
        if let Some(scanning) = self.scanning.take() {
            scanning.cancel.store(true, Ordering::Relaxed);
            cx.notify();
        }
    }

    fn set_found(&mut self, found: usize, cx: &mut Context<Self>) {
        if let Some(scanning) = &mut self.scanning {
            scanning.found = found;
            cx.notify();
        }
    }

    fn end_opening(
        &mut self,
        root: &Path,
        outcome: Outcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let problem = match outcome {
            Outcome::Cancelled => return,
            Outcome::NotFound => texts::folder_not_found,
            Outcome::Unreadable => texts::folder_unreadable,
            Outcome::Ready(prepared) => {
                match &prepared.next {
                    Next::Empty => self.open(prepared, None, window, cx),
                    &Next::Ready(mode) => self.open(prepared, Some(mode), window, cx),
                    Next::Ask {
                        choices,
                        suggested,
                        lost,
                    } => {
                        let question = Question {
                            choices: choices.clone(),
                            selected: suggested,
                            is_suggestion: true,
                            lost: lost.clone(),
                        };
                        self.ask_for_mode(question, window, cx, move |this, mode, window, cx| {
                            this.open(prepared, Some(mode), window, cx);
                        });
                    }
                }
                return;
            }
        };
        show_problem(problem, root.to_path_buf(), window, cx);
    }

    fn open(
        &mut self,
        prepared: Prepared,
        mode: Option<ModeId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.save_all_time(cx);
        self.session.open(prepared, mode);
        self.start_time(cx);
        self.deleted.clear();
        notice::clear(window, cx);
        self.update_save_notice(window, cx);
        self.start_work(window, cx);
        self.show_current(cx);
        self.check_labels(window, cx);
    }

    pub(super) fn scan_screen(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let scanning = self.scanning.as_ref()?;
        let found: SharedString = texts::images_found(scanning.found).into();
        let screen = div()
            .id("scan")
            .aria_label(texts::scanning())
            .occlude()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .bg(cx.theme().background.opacity(0.9))
            .child(texts::scanning())
            .child(
                div()
                    .id("scan-found")
                    .aria_label(found.clone())
                    .child(found)
                    .test_support(),
            )
            .child(
                Button::new("scan-cancel")
                    .label(texts::cancel())
                    .on_click(cx.listener(|this, _, _, cx| this.cancel_scan(cx))),
            )
            .test_support();
        Some(screen)
    }
}

/// Everything slow about opening a folder. Changes nothing but the count on the
/// scan screen.
async fn look_into(
    root: &Path,
    cancel: &Arc<AtomicBool>,
    view: &WeakEntity<MainView>,
    cx: &mut AsyncWindowContext,
) -> Outcome {
    let images = match find_images(root, cancel, view, cx).await {
        ScanEnd::Done(images) => images,
        ScanEnd::Cancelled => return Outcome::Cancelled,
        ScanEnd::NotFound => return Outcome::NotFound,
        // The reason is in the language of the system.
        ScanEnd::Failed(_) => return Outcome::Unreadable,
    };
    let prepare = view.update_in(cx, |this, window, cx| {
        // Saves the position with the restored images. It is read now when this is
        // the same folder.
        this.leave_trash(window, cx);
        this.session.prepare(root.to_path_buf(), images)
    });
    match prepare {
        Ok(prepare) => Outcome::Ready(cx.background_spawn(async move { prepare() }).await),
        Err(_) => Outcome::Cancelled,
    }
}

/// Keeps the count on the scan screen up to date.
pub async fn find_images(
    root: &Path,
    cancel: &Arc<AtomicBool>,
    view: &WeakEntity<MainView>,
    cx: &mut AsyncWindowContext,
) -> ScanEnd {
    let (sender, counts) = async_channel::unbounded();
    let scan = cx.background_spawn({
        let (root, cancel) = (root.to_path_buf(), cancel.clone());
        async move {
            ml_files::scan(&root, &cancel, &|count| {
                // Fails only when the window is gone.
                let _ = sender.try_send(count);
            })
        }
    });
    // Ends when the scan drops the sender.
    while let Ok(count) = counts.recv().await {
        view.update(cx, |this, cx| this.set_found(count, cx)).ok();
    }
    let end = scan.await;
    if let ScanEnd::Done(images) = &end {
        view.update(cx, |this, cx| this.set_found(images.len(), cx))
            .ok();
    }
    end
}

/// `problem` is one of the texts about a folder.
pub fn show_problem(
    problem: fn(&Path) -> String,
    folder: PathBuf,
    window: &mut Window,
    cx: &mut App,
) {
    notice::show::<FolderNotice>(
        "notice-folder",
        NotificationType::Error,
        move || problem(&folder),
        window,
        cx,
    );
}
