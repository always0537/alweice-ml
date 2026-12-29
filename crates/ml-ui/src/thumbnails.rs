mod queue;

use std::ops::Range;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Icon};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, AnyView, App, Bounds, Context, Entity, EventEmitter, ObjectFit, Pixels, Point,
    RenderImage, Role, ScrollStrategy, SharedString, TestSupportExt, UniformListDecoration,
    UniformListScrollHandle, Window, div, img, px, uniform_list,
};
use ml_files::ImageFile;

use crate::canvas::render_image;
use crate::texts;

use queue::Queue;

const ITEM_HEIGHT: Pixels = px(96.0);
const PICTURE_HEIGHT: Pixels = px(56.0);

/// Twice the largest size on the screen, for displays with a high resolution.
const MAX_SIZE: (u32, u32) = (1200, 112);

/// The list of images in the open folder.
pub struct Thumbnails {
    /// `None` until a folder is opened.
    images: Option<Arc<[ImageFile]>>,
    opened: u64,
    current: Option<usize>,
    queue: Queue<Loaded>,
    scroll: UniformListScrollHandle,
}

/// The user clicked the image with this index.
pub struct Picked(pub usize);

impl EventEmitter<Picked> for Thumbnails {}

struct Loaded {
    image: Arc<RenderImage>,
    /// The size in the file.
    original: (u32, u32),
}

impl Thumbnails {
    pub fn new() -> Self {
        Self {
            images: None,
            opened: 0,
            current: None,
            queue: Queue::new(),
            scroll: UniformListScrollHandle::new(),
        }
    }

    /// `opened` counts how many times a folder was opened.
    pub fn show(
        &mut self,
        images: Arc<[ImageFile]>,
        opened: u64,
        current: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        if (opened, current) == (self.opened, self.current) {
            return;
        }
        if opened != self.opened {
            let dropped = self.queue.reset(opened);
            drop_pictures(dropped, cx);
        }
        self.images = Some(images);
        self.opened = opened;
        self.current = current;
        // Only here, so that the user can scroll away from the current image.
        if let Some(current) = current {
            self.scroll.scroll_to_item(current, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    fn read_visible(&mut self, visible: Range<usize>, cx: &mut Context<Self>) {
        self.queue.show(visible);
        self.read_next(cx);
    }

    fn read_next(&mut self, cx: &mut Context<Self>) {
        let Some(images) = self.images.clone() else {
            return;
        };
        for key in self.queue.start() {
            let path = images[key.1].path.clone();
            let reading = cx.background_spawn(async move {
                let picture = ml_image::thumbnail(&path, MAX_SIZE).ok()?;
                Some(Loaded {
                    image: render_image(picture.width, picture.height, picture.bgra)?,
                    original: picture.original,
                })
            });
            cx.spawn(async move |this, cx| {
                let loaded = reading.await;
                this.update(cx, |this, cx| {
                    let dropped = this.queue.finish(key, loaded);
                    drop_pictures(dropped, cx);
                    this.read_next(cx);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
    }

    fn file(&self, index: usize) -> Option<&ImageFile> {
        self.images.as_ref()?.get(index)
    }

    fn details(&self, index: usize) -> Option<SharedString> {
        let loaded = self.queue.get(index).flatten();
        let size = loaded.map(|loaded| loaded.original);
        Some(texts::image_details(self.file(index)?, size).into())
    }

    fn message(&self) -> Option<&'static str> {
        match &self.images {
            None => Some(texts::NO_FOLDER_IN_LIST),
            Some(images) if images.is_empty() => Some(texts::NO_IMAGES),
            Some(_) => None,
        }
    }

    fn list(&self, count: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let items = cx.processor(|this, range: Range<usize>, _, cx| {
            range.filter_map(|index| this.item(index, cx)).collect()
        });
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                uniform_list("thumbnails-list", count, items)
                    .size_full()
                    .track_scroll(&self.scroll)
                    .with_decoration(VisibleRange(cx.entity())),
            )
            .vertical_scrollbar(&self.scroll)
    }

    fn item(&self, index: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let name: SharedString = self.file(index)?.name.clone().into();
        let is_current = self.current == Some(index);
        let theme = cx.theme();
        let list = cx.entity();
        let item = div()
            .id(("thumbnail", index))
            .role(Role::ListBoxOption)
            .aria_label(name.clone())
            .aria_description(self.details(index)?)
            .aria_selected(is_current)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_1()
            .w_full()
            .h(ITEM_HEIGHT)
            .px_2()
            .border_2()
            .border_color(theme.transparent)
            .hover(|style| style.bg(theme.list_hover))
            .when(is_current, |this| {
                this.bg(theme.list_active).border_color(theme.primary)
            })
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Picked(index))))
            .tooltip(move |window, cx| details_tooltip(list.clone(), index, window, cx))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .w_full()
                    .h(PICTURE_HEIGHT)
                    .children(self.picture(index)),
            )
            .child(
                div()
                    .w_full()
                    .text_xs()
                    .text_center()
                    .truncate()
                    .child(name),
            )
            .test_support();
        Some(item.into_any_element())
    }

    /// `None` while it is not read yet.
    fn picture(&self, index: usize) -> Option<AnyElement> {
        let Some(loaded) = self.queue.get(index)? else {
            return Some(Icon::new(IconName::TriangleAlert).into_any_element());
        };
        let picture = div()
            .id(("thumbnail-picture", index))
            .size_full()
            .child(
                img(loaded.image.clone())
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            )
            .test_support();
        Some(picture.into_any_element())
    }
}

fn details_tooltip(
    list: Entity<Thumbnails>,
    index: usize,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    // Built again when the list changes, so the size appears once it is known.
    Tooltip::element(move |_, cx| {
        let details = list.read(cx).details(index).unwrap_or_default();
        div()
            .id("thumbnail-tooltip")
            .aria_label(details.clone())
            .child(details)
            .test_support()
    })
    .build(window, cx)
}

fn drop_pictures(pictures: Vec<Loaded>, cx: &mut App) {
    for picture in pictures {
        cx.drop_image(picture.image, None);
    }
}

/// Reads the pictures of the items on the screen. The function that builds the
/// items cannot do that: the list also calls it for the first item at every
/// layout, to measure it.
struct VisibleRange(Entity<Thumbnails>);

impl UniformListDecoration for VisibleRange {
    fn compute(
        &self,
        visible_range: Range<usize>,
        _: Bounds<Pixels>,
        _: Point<Pixels>,
        _: Pixels,
        _: usize,
        _: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        self.0
            .update(cx, |list, cx| list.read_visible(visible_range, cx));
        div().into_any_element()
    }
}

impl Render for Thumbnails {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.images.as_ref().map_or(0, |images| images.len());
        let count_text: SharedString = texts::image_count(count).into();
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
                            .aria_label(count_text.clone())
                            .flex_none()
                            .child(count_text)
                            .test_support(),
                    ),
            )
            .when(count > 0, |this| this.child(self.list(count, cx)))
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
