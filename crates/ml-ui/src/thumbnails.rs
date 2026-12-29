use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{Context, SharedString, TestSupportExt, Window, div};
use ml_files::ImageFile;

use crate::texts;

/// The list of images in the open folder.
pub struct Thumbnails {
    /// `None` until a folder is opened.
    images: Option<Arc<[ImageFile]>>,
}

impl Thumbnails {
    pub fn new() -> Self {
        Self { images: None }
    }

    pub fn show(&mut self, images: Arc<[ImageFile]>, cx: &mut Context<Self>) {
        self.images = Some(images);
        cx.notify();
    }

    fn message(&self) -> Option<&'static str> {
        match &self.images {
            None => Some(texts::NO_FOLDER_IN_LIST),
            Some(images) if images.is_empty() => Some(texts::NO_IMAGES),
            Some(_) => None,
        }
    }
}

impl Render for Thumbnails {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let count = self.images.as_ref().map_or(0, |images| images.len());
        let count: SharedString = texts::image_count(count).into();
        div()
            .id("thumbnails")
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_between()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .text_sm()
                    .child(div().truncate().child(texts::IMAGE_LIST))
                    .child(
                        div()
                            .id("thumbnails-count")
                            .aria_label(count.clone())
                            .flex_none()
                            .child(count)
                            .test_support(),
                    ),
            )
            .when_some(self.message(), |this, message| {
                this.child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_2()
                        .text_sm()
                        .child(
                            div()
                                .id("thumbnails-message")
                                .aria_label(message)
                                .text_center()
                                .child(message)
                                .test_support(),
                        ),
                )
            })
            .test_support()
    }
}
