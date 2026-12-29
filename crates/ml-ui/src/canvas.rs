use std::path::Path;
use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, Context, Corners, Pixels, RenderImage, SharedString,
    Task, TestSupportExt, Window, canvas, div, point, px, size,
};
use image::{Frame, RgbaImage};
use ml_files::ImageFile;

use crate::texts;
use crate::view::{Point, View};

/// Shows one image of a folder. It handles the mouse itself; whoever owns it
/// handles the keys and decides which image to show.
pub struct Canvas {
    images: Arc<[ImageFile]>,
    opened: u64,
    index: Option<usize>,
    content: Content,
}

enum Content {
    Empty,
    /// Dropping the task cancels it, so an old result never arrives.
    Reading {
        _task: Task<()>,
    },
    Ready(Loaded),
    Unreadable,
}

struct Loaded {
    image: Arc<RenderImage>,
    /// The size in the file. The image itself may have been scaled down.
    original: (u32, u32),
}

impl Canvas {
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self {
            images: Arc::new([]),
            opened: 0,
            index: None,
            content: Content::Empty,
        }
    }

    /// `opened` counts how many times a folder was opened: the same index in
    /// another folder is another image.
    pub fn show(
        &mut self,
        images: Arc<[ImageFile]>,
        opened: u64,
        index: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        if (opened, index) == (self.opened, self.index) {
            return;
        }
        self.images = images;
        self.opened = opened;
        self.index = index;
        let previous = match self.file().map(|file| file.path.clone()) {
            Some(path) => {
                let reading = cx.background_spawn(async move { read(&path) });
                let task = cx.spawn(async move |this, cx| {
                    let loaded = reading.await;
                    this.update(cx, |this, cx| {
                        this.content = loaded.map_or(Content::Unreadable, Content::Ready);
                        cx.notify();
                    })
                    .ok();
                });
                std::mem::replace(&mut self.content, Content::Reading { _task: task })
            }
            None => std::mem::replace(&mut self.content, Content::Empty),
        };
        if let Content::Ready(loaded) = previous {
            cx.drop_image(loaded.image, None);
        }
        cx.notify();
    }

    fn file(&self) -> Option<&ImageFile> {
        self.images.get(self.index?)
    }

    fn message(&self) -> Option<SharedString> {
        match &self.content {
            Content::Empty | Content::Ready(_) => None,
            Content::Reading { .. } => Some(texts::LOADING.into()),
            Content::Unreadable => Some(texts::unreadable(&self.file()?.name).into()),
        }
    }

    /// Where the whole picture goes, in window coordinates.
    fn place(&self, area: Bounds<Pixels>) -> Option<Placed> {
        let Content::Ready(loaded) = &self.content else {
            return None;
        };
        let image = Point {
            x: loaded.original.0.into(),
            y: loaded.original.1.into(),
        };
        let view = View::fit(
            Point {
                x: area.size.width.into(),
                y: area.size.height.into(),
            },
            image,
        );
        let offset = point(px(view.origin.x as f32), px(view.origin.y as f32));
        let bounds = Bounds::new(
            area.origin + offset,
            size(
                px((image.x * view.scale) as f32),
                px((image.y * view.scale) as f32),
            ),
        );
        Some(Placed {
            bounds,
            image: loaded.image.clone(),
            name: self.file()?.name.clone().into(),
        })
    }
}

fn read(path: &Path) -> Option<Loaded> {
    let picture = ml_image::load(path).ok()?;
    Some(Loaded {
        // `RenderImage` holds BGRA in a type named after RGBA.
        image: render_image(picture.width, picture.height, picture.bgra)?,
        original: picture.original,
    })
}

fn render_image(width: u32, height: u32, bgra: Vec<u8>) -> Option<Arc<RenderImage>> {
    let buffer = RgbaImage::from_raw(width, height, bgra)?;
    Some(Arc::new(RenderImage::new(vec![Frame::new(buffer)])))
}

struct Placed {
    bounds: Bounds<Pixels>,
    image: Arc<RenderImage>,
    name: SharedString,
}

impl Placed {
    /// Invisible. It tells screen readers and tests where the picture is.
    fn marker(&self, window: &mut Window, cx: &mut App) -> AnyElement {
        let mut marker = div()
            .id("canvas-picture")
            .aria_label(self.name.clone())
            .w(self.bounds.size.width)
            .h(self.bounds.size.height)
            .test_support()
            .into_any_element();
        marker.prepaint_as_root(
            self.bounds.origin,
            self.bounds.size.map(Into::into),
            window,
            cx,
        );
        marker
    }
}

impl Render for Canvas {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        // The place of the picture depends on the size of the canvas, which is
        // only known after layout.
        let picture = canvas(
            move |area, window, cx| {
                let placed = this.read(cx).place(area)?;
                let marker = placed.marker(window, cx);
                Some((placed, marker))
            },
            |area, picture, window, cx| {
                let Some((placed, mut marker)) = picture else {
                    return;
                };
                // Giving `paint_image` smaller bounds than the picture rounds to
                // whole image pixels, which shifts the picture at a high zoom.
                window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
                    // After a failure there is nothing to do but leave this frame
                    // without the picture.
                    let _ = window.paint_image(
                        placed.bounds,
                        placed.bounds,
                        Corners::default(),
                        placed.image,
                        0,
                        false,
                    );
                    marker.paint(window, cx);
                });
            },
        )
        .absolute()
        .size_full();

        div()
            .id("canvas")
            .relative()
            .size_full()
            .overflow_hidden()
            .child(picture)
            .when_some(self.message(), |this, message| {
                this.child(
                    div()
                        .absolute()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .id("canvas-message")
                                .aria_label(message.clone())
                                .text_center()
                                .child(message)
                                .test_support(),
                        ),
                )
            })
            .test_support()
    }
}
