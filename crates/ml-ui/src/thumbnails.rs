mod marks;
mod queue;

use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Icon};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, AnyView, App, Bounds, Context, Entity, EventEmitter, ObjectFit, Pixels, Point,
    Role, ScrollStrategy, SharedString, TestSupportExt, UniformListDecoration,
    UniformListScrollHandle, Window, div, img, px, uniform_list,
};
use ml_files::ImageFile;

use crate::loaded::{Loaded, drop_pictures};
use crate::mode_view::Work;
use crate::texts;

use queue::Queue;

const ITEM_HEIGHT: Pixels = px(96.0);
const PICTURE_HEIGHT: Pixels = px(56.0);

/// Twice the largest size on the screen, for displays with a high resolution.
const MAX_SIZE: (u32, u32) = (1200, 112);

pub struct Thumbnails {
    /// `None` until a folder is opened.
    images: Option<Arc<[ImageFile]>>,
    /// The image of each row, as an index into `images`.
    shown: Arc<[usize]>,
    /// How many images are not deleted, listed or not.
    all: usize,
    /// Why there are no rows, when there are none.
    empty: Empty,
    opened: u64,
    current: Option<usize>,
    queue: Queue<Loaded>,
    work: Option<Rc<dyn Work>>,
    /// What the work was told last.
    seen: Option<Vec<usize>>,
    scroll: UniformListScrollHandle,
}

/// What to show.
pub struct List {
    pub images: Arc<[ImageFile]>,
    /// The listed images in their order.
    pub shown: Arc<[usize]>,
    /// How many images are not deleted, listed or not.
    pub all: usize,
    /// Counts how many times a folder was opened.
    pub opened: u64,
    pub current: Option<usize>,
    /// Why no image is listed, when none is.
    pub empty: Empty,
}

/// What has no images: the folder, its trash or the result of a filter.
#[derive(Debug, Clone, Copy)]
pub enum Empty {
    Folder,
    Trash,
    Filter,
}

impl Empty {
    pub fn text(self) -> &'static str {
        match self {
            Self::Folder => texts::no_images(),
            Self::Trash => texts::no_deleted_images(),
            Self::Filter => texts::no_matches(),
        }
    }
}

/// The user clicked the image with this index.
pub struct Picked(pub usize);

impl EventEmitter<Picked> for Thumbnails {}

impl Thumbnails {
    pub fn new() -> Self {
        Self {
            images: None,
            shown: Arc::new([]),
            all: 0,
            empty: Empty::Folder,
            opened: 0,
            current: None,
            queue: Queue::new(),
            work: None,
            seen: None,
            scroll: UniformListScrollHandle::new(),
        }
    }

    pub fn show(&mut self, list: List, cx: &mut Context<Self>) {
        let List {
            images,
            shown,
            all,
            opened,
            current,
            empty,
        } = list;
        let is_same = (opened, current, all) == (self.opened, self.current, self.all);
        if is_same && shown == self.shown {
            return;
        }
        let before = (self.opened, self.current, self.current_row());
        if opened != self.opened {
            let dropped = self.queue.reset(opened);
            drop_pictures(dropped, cx);
        }
        self.images = Some(images);
        self.shown = shown;
        self.all = all;
        self.empty = empty;
        self.opened = opened;
        self.current = current;
        // Only when it is somewhere else, so that the user can scroll away from
        // the current image.
        let row = self.current_row();
        if let Some(row) = row.filter(|_| (opened, current, row) != before) {
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    fn current_row(&self) -> Option<usize> {
        let current = self.current?;
        self.shown.iter().position(|index| *index == current)
    }

    /// The images of these rows. The list can still ask for rows that are gone.
    fn images_of(&self, rows: Range<usize>) -> Vec<usize> {
        self.shown
            .iter()
            .skip(rows.start)
            .take(rows.len())
            .copied()
            .collect()
    }

    /// Reads the picture of this image again.
    pub fn forget(&mut self, opened: u64, index: usize, cx: &mut Context<Self>) {
        let dropped = self.queue.forget(opened, index);
        drop_pictures(dropped, cx);
        self.read_next(cx);
        cx.notify();
    }

    /// The one that knows the marks.
    pub fn set_work(&mut self, work: Option<Rc<dyn Work>>, cx: &mut Context<Self>) {
        self.work = work;
        self.seen = None;
        cx.notify();
    }

    /// The work, when it does not know yet that these are visible.
    fn work_to_tell(&mut self, visible: &[usize]) -> Option<Rc<dyn Work>> {
        if self.seen.as_deref() == Some(visible) {
            return None;
        }
        let work = self.work.clone()?;
        self.seen = Some(visible.to_vec());
        Some(work)
    }

    fn read_visible(&mut self, visible: Vec<usize>, cx: &mut Context<Self>) {
        self.queue.show(visible);
        self.read_next(cx);
    }

    fn read_next(&mut self, cx: &mut Context<Self>) {
        let Some(images) = self.images.clone() else {
            return;
        };
        for key in self.queue.start() {
            let path = images[key.index].path.clone();
            let reading = cx.background_spawn(async move {
                Loaded::new(ml_image::thumbnail(&path, MAX_SIZE).ok()?)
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
            None => Some(texts::no_folder_in_list()),
            Some(_) if self.shown.is_empty() => Some(self.empty.text()),
            Some(_) => None,
        }
    }

    fn list(&self, count: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let items = cx.processor(|this, rows: Range<usize>, _, cx| {
            let images = this.images_of(rows).into_iter();
            images.filter_map(|index| this.item(index, cx)).collect()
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
        let mark = self
            .work
            .as_ref()
            .map(|work| work.mark(index, cx))
            .unwrap_or_default();
        let boxes = self
            .queue
            .get(index)
            .flatten()
            .filter(|_| !mark.boxes.is_empty())
            .map(|loaded| marks::boxes(index, mark.boxes, loaded.original));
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
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .w_full()
                    .h(PICTURE_HEIGHT)
                    .children(self.picture(index))
                    .children(boxes)
                    .children(marks::badge(index, mark.badge, cx)),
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
        let picture = img(loaded.image.clone())
            .id(("thumbnail-picture", index))
            .size_full()
            .object_fit(ObjectFit::Contain)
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

/// Reads the pictures of the items on the screen and tells the work which ones
/// those are. The function that builds the items cannot do that: the list also calls
/// it for the first item at every layout, to measure it.
struct VisibleRange(Entity<Thumbnails>);

impl UniformListDecoration for VisibleRange {
    fn compute(
        &self,
        rows: Range<usize>,
        _: Bounds<Pixels>,
        _: Point<Pixels>,
        _: Pixels,
        _: usize,
        _: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let (work, visible) = self.0.update(cx, |list, cx| {
            let visible = list.images_of(rows);
            list.read_visible(visible.clone(), cx);
            (list.work_to_tell(&visible), visible)
        });
        if let Some(work) = work {
            work.see(&visible, cx);
        }
        div().into_any_element()
    }
}

impl Render for Thumbnails {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.shown.len();
        let title = texts::list_title(count, self.all);
        let count_text: SharedString = texts::image_count(count, self.all).into();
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
                    .child(
                        div()
                            .id("thumbnails-title")
                            .aria_label(title)
                            .truncate()
                            .child(title)
                            .test_support(),
                    )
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
