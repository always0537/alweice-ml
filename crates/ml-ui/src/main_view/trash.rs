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
    /// The images that were restored, with the path they have now. The folder does not
    /// know of them yet.
    pub restored: Vec<ImageFile>,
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
        self.save_known_time();
        self.session.enter_trash(images);
        // Before the new work starts, because that drops the one that is there.
        let working = self.working.take();
        self.outside = Some(Outside {
            root,
            working,
            restored: Vec::new(),
        });
        self.start_work(window, cx);
        self.show_current(cx);
    }

    /// For the user, who stays in this folder.
    pub(super) fn close_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.outside.as_ref().map(|outside| outside.root.clone());
        let has_first_images = self.leave_trash(window, cx);
        if let Some(root) = root.filter(|_| has_first_images) {
            // The folder is on the screen again by now. The user can still cancel.
            self.open_folder(root, window, cx);
        }
    }

    /// Returns whether the folder had no images when it was opened and has some now,
    /// so that it has to be opened again. Does nothing outside of the trash.
    pub(super) fn leave_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(outside) = self.outside.take() else {
            return false;
        };
        let back = self.session.leave_trash(outside.restored);
        self.use_work(outside.working, cx);
        let Some(folder) = self.session.folder() else {
            return false;
        };
        let (opened, images) = (folder.opened, folder.images.clone());
        for index in back.returned {
            self.reread(opened, index, window, cx);
        }
        if let Some(working) = self.working.as_ref().filter(|_| !back.added.is_empty()) {
            let work = working.work.clone();
            window.defer(cx, move |_, cx| work.added(images, cx));
        }
        self.show_current(cx);
        self.show_in_work(window, cx);
        back.reopen
    }

    /// The part of `leave_trash` that counts when the app quits.
    pub(super) fn save_place_outside(&mut self) {
        if let Some(outside) = self.outside.take() {
            self.session.leave_trash(outside.restored);
        }
    }
}
