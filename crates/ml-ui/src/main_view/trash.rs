//! Looking at the deleted images of the open folder.

use std::path::PathBuf;

use gpui_kit::{Context, Window};
use ml_files::{ImageFile, ScanEnd};
use ml_session::DELETED_FOLDER;

use super::MainView;
use super::opening::{find_images, show_problem};
use super::working::Working;
use crate::texts;

/// The folder whose deleted images are shown.
pub struct Outside {
    pub root: PathBuf,
    /// Goes on reading labels meanwhile, and keeps the steps to undo.
    working: Option<Working>,
}

impl MainView {
    pub(super) fn open_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(folder) = self.session.folder() else {
            return;
        };
        let trash = folder.root.join(DELETED_FOLDER);
        let root = trash.clone();
        self.scan(
            async move |cancel, this, cx| find_images(&root, cancel, this, cx).await,
            move |this, end, window, cx| match end {
                ScanEnd::Done(images) => this.enter_trash(images, window, cx),
                // Nothing was deleted yet.
                ScanEnd::NotFound => this.enter_trash(Vec::new(), window, cx),
                ScanEnd::Cancelled => {}
                ScanEnd::Failed(_) => {
                    show_problem(texts::folder_unreadable(&trash), window, cx);
                }
            },
            window,
            cx,
        );
    }

    fn enter_trash(&mut self, images: Vec<ImageFile>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.session.folder().map(|folder| folder.root.clone()) else {
            return;
        };
        self.session.enter_trash(images);
        // Before the new work starts, because that drops the one that is there.
        let working = self.working.take();
        self.outside = Some(Outside { root, working });
        self.start_work(window, cx);
        self.show_current(cx);
    }

    pub(super) fn leave_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(outside) = self.outside.take() else {
            return;
        };
        self.session.leave_trash(Vec::new());
        self.use_work(outside.working, cx);
        self.show_current(cx);
        self.show_in_work(window, cx);
    }
}
