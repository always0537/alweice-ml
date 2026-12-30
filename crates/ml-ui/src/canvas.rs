mod mouse;
#[cfg(test)]
mod tests;

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, Context, Corners, HitboxBehavior, MouseButton, Pixels,
    RenderImage, ScrollDelta, ScrollEvent, SharedString, TestSupportExt, Window, canvas, div,
    point, px, rgba, size, white,
};
use ml_files::ImageFile;
use ml_image::Picture;

use crate::loaded::{Loaded, drop_pictures};
use crate::preload::{Item, Preload, wanted};
use crate::texts;
use crate::tool::{Place, Tool};
use crate::view::{Point, View};

use mouse::{Drag, Hover, Press};

/// Shows one image of a folder. It handles the mouse itself; whoever owns it
/// handles the keys and decides which image to show.
pub struct Canvas {
    images: Arc<[ImageFile]>,
    /// The listed images in their order, as indices into `images`.
    shown: Arc<[usize]>,
    opened: u64,
    index: Option<usize>,
    preload: Preload<Loaded>,
    /// Where the canvas was in the window at the last layout.
    area: Bounds<Pixels>,
    /// `None` while the picture is fitted.
    view: Option<View>,
    tool: Option<Rc<dyn Tool>>,
    press: Option<Press>,
    drag: Option<Drag>,
    hover: Hover,
    /// In percent.
    brightness: u16,
    /// Stays on the screen until the picture for a newer brightness is ready.
    /// `None` while the brightness is 100%.
    brightened: Option<Brightened>,
    brightening: bool,
    info: bool,
}

const NORMAL_BRIGHTNESS: u16 = 100;

struct Brightened {
    image: Arc<RenderImage>,
    percent: u16,
}

impl Canvas {
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self {
            images: Arc::new([]),
            shown: Arc::new([]),
            opened: 0,
            index: None,
            preload: Preload::new(),
            area: Bounds::default(),
            view: None,
            tool: None,
            press: None,
            drag: None,
            hover: Hover::default(),
            brightness: NORMAL_BRIGHTNESS,
            brightened: None,
            brightening: false,
            info: false,
        }
    }

    /// `opened` counts how many times a folder was opened: the same index in
    /// another folder is another image. `shown` are the listed images in their
    /// order.
    pub fn show(
        &mut self,
        images: Arc<[ImageFile]>,
        shown: Arc<[usize]>,
        opened: u64,
        index: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        let is_same_image = (opened, index) == (self.opened, self.index);
        if is_same_image && shown == self.shown {
            return;
        }
        if !is_same_image {
            self.drop_buttons(cx);
            self.view = None;
            self.brightness = NORMAL_BRIGHTNESS;
            self.drop_brightened(cx);
        }
        self.images = images;
        self.shown = shown;
        self.opened = opened;
        self.index = index;
        let wanted = wanted(&self.shown, index);
        let dropped = self.preload.want(opened, wanted);
        drop_pictures(dropped, cx);
        self.read_wanted(cx);
        cx.notify();
    }

    /// The tool before this one is cancelled.
    pub fn set_tool(&mut self, tool: Option<Rc<dyn Tool>>, cx: &mut Context<Self>) {
        self.drop_buttons(cx);
        self.forget_hover();
        self.tool = tool;
        cx.notify();
    }

    /// The size in the file. `None` until the picture is ready.
    pub fn image_size(&self) -> Option<(u32, u32)> {
        Some(self.ready()?.original)
    }

    fn read_wanted(&mut self, cx: &mut Context<Self>) {
        for key in self.preload.start() {
            let path = self.images[key.index].path.clone();
            let reading = cx.background_spawn(async move { read(&path) });
            cx.spawn(async move |this, cx| {
                let item = reading.await;
                this.update(cx, |this, cx| {
                    let dropped = this.preload.finish(key, item);
                    drop_pictures(dropped, cx);
                    this.read_wanted(cx);
                    if (this.opened, this.index) == (key.opened, Some(key.index)) {
                        // The user chose a brightness before it was forgotten.
                        this.brighten(cx);
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
    }

    /// Reads the picture of this image again.
    pub(crate) fn forget(&mut self, opened: u64, index: usize, cx: &mut Context<Self>) {
        let dropped = self.preload.forget(opened, index);
        drop_pictures(dropped, cx);
        if (self.opened, self.index) == (opened, Some(index)) {
            self.drop_brightened(cx);
        }
        self.read_wanted(cx);
        cx.notify();
    }

    pub fn fit(&mut self, cx: &mut Context<Self>) {
        self.view = None;
        cx.notify();
    }

    /// One step is 10%.
    pub fn change_brightness(&mut self, steps: i32, cx: &mut Context<Self>) {
        if self.ready().is_none() {
            return;
        }
        let percent = i32::from(self.brightness).saturating_add(steps.saturating_mul(10));
        self.brightness = percent.clamp(10, 300) as u16;
        if self.brightness == NORMAL_BRIGHTNESS {
            self.drop_brightened(cx);
        }
        self.brighten(cx);
        cx.notify();
    }

    pub fn toggle_info(&mut self, cx: &mut Context<Self>) {
        self.info = !self.info;
        cx.notify();
    }

    /// Works on one brightness at a time. The steps that come in meanwhile are
    /// skipped, except for the last one.
    fn brighten(&mut self, cx: &mut Context<Self>) {
        let shown = self
            .brightened
            .as_ref()
            .map_or(NORMAL_BRIGHTNESS, |brightened| brightened.percent);
        if self.brightening || shown == self.brightness {
            return;
        }
        let Some(loaded) = self.ready() else {
            return;
        };
        let (image, original) = (loaded.image.clone(), loaded.original);
        let source = image.clone();
        let percent = self.brightness;
        self.brightening = true;
        let brightening = cx.background_spawn(async move { brighten(&image, original, percent) });
        cx.spawn(async move |this, cx| {
            let image = brightening.await;
            this.update(cx, |this, cx| {
                this.brightening = false;
                let is_same_picture = this
                    .ready()
                    .is_some_and(|loaded| Arc::ptr_eq(&loaded.image, &source));
                if !is_same_picture || this.brightness != percent {
                    this.brighten(cx);
                } else if let Some(image) = image {
                    this.drop_brightened(cx);
                    this.brightened = Some(Brightened { image, percent });
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn drop_brightened(&mut self, cx: &mut Context<Self>) {
        if let Some(brightened) = self.brightened.take() {
            cx.drop_image(brightened.image, None);
        }
    }

    fn info(&self) -> Option<SharedString> {
        let loaded = self.ready().filter(|_| self.info)?;
        let info = texts::info(self.file()?, loaded.original, self.brightness);
        Some(info.into())
    }

    fn file(&self) -> Option<&ImageFile> {
        self.images.get(self.index?)
    }

    fn message(&self) -> Option<SharedString> {
        let file = self.file()?;
        match self.preload.get(self.index?) {
            None => Some(texts::loading().into()),
            Some(None) => Some(texts::unreadable(&file.name).into()),
            Some(Some(_)) => None,
        }
    }

    fn ready(&self) -> Option<&Loaded> {
        self.preload.get(self.index?)?
    }

    /// `None` when there is no picture to zoom or pan.
    fn current_view(&self) -> Option<View> {
        let loaded = self.ready()?;
        let canvas = Point {
            x: self.area.size.width.into(),
            y: self.area.size.height.into(),
        };
        Some(
            self.view
                .unwrap_or_else(|| View::fit(canvas, loaded.size())),
        )
    }

    fn place(&self) -> Option<Place> {
        Some(Place {
            view: self.current_view()?,
            image: self.image_size()?,
            area: self.area,
        })
    }

    /// Where the whole picture goes, in window coordinates.
    fn placed(&self) -> Option<Placed> {
        let loaded = self.ready()?;
        let view = self.current_view()?;
        let image = loaded.size();
        let offset = point(px(view.origin.x as f32), px(view.origin.y as f32));
        let bounds = Bounds::new(
            self.area.origin + offset,
            size(
                px((image.x * view.scale) as f32),
                px((image.y * view.scale) as f32),
            ),
        );
        Some(Placed {
            bounds,
            image: self
                .brightened
                .as_ref()
                .map_or(&loaded.image, |brightened| &brightened.image)
                .clone(),
            name: self.file()?.name.clone().into(),
        })
    }

    /// Mouse events come in window coordinates.
    fn in_canvas(&self, position: gpui_kit::Point<Pixels>) -> Point {
        let offset = position - self.area.origin;
        Point {
            x: offset.x.into(),
            y: offset.y.into(),
        }
    }

    fn scroll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let up = match event.delta {
            ScrollDelta::Lines(delta) => delta.y,
            ScrollDelta::Pixels(delta) => delta.y.into(),
        };
        if up == 0.0 {
            return;
        }
        if event.modifiers.alt {
            self.change_brightness(if up > 0.0 { 1 } else { -1 }, cx);
            return;
        }
        let Some(view) = self.current_view() else {
            return;
        };
        let at = self.in_canvas(event.position);
        self.view = Some(if up > 0.0 {
            view.zoom_in(at)
        } else {
            view.zoom_out(at)
        });
        cx.notify();
    }
}

impl Loaded {
    fn size(&self) -> Point {
        Point {
            x: self.original.0.into(),
            y: self.original.1.into(),
        }
    }
}

fn read(path: &Path) -> Option<Item<Loaded>> {
    let picture = ml_image::load(path).ok()?;
    let bytes = picture.bgra.len() as u64;
    let value = Loaded::new(picture)?;
    Some(Item { value, bytes })
}

/// `image` has to be the one from the file: brightening twice loses detail.
fn brighten(image: &RenderImage, original: (u32, u32), percent: u16) -> Option<Arc<RenderImage>> {
    let size = image.size(0);
    let picture = Picture {
        width: size.width.into(),
        height: size.height.into(),
        bgra: image.as_bytes(0)?.to_vec(),
        original,
    };
    let picture = ml_image::brighten(&picture, percent);
    Some(Loaded::new(picture)?.image)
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
        let listening = this.clone();
        // The place of the picture depends on the size of the canvas, which is
        // only known after layout.
        let picture = canvas(
            move |area, window, cx| {
                let hitbox = window.insert_hitbox(area, HitboxBehavior::Normal);
                let placed = this.update(cx, |this, _| {
                    if this.area.size != area.size {
                        this.view = None;
                    }
                    this.area = area;
                    this.placed()
                });
                let picture = placed.map(|placed| {
                    let marker = placed.marker(window, cx);
                    (placed, marker)
                });
                (hitbox, picture)
            },
            move |area, (hitbox, picture), window, cx| {
                mouse::listen(&listening, hitbox, window, cx);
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
                    if let Some((tool, place)) = listening.read(cx).tool() {
                        tool.draw(&place, window, cx);
                    }
                });
            },
        )
        .absolute()
        .size_full();

        let [left, right, middle] = [(); 3].map(|()| cx.entity());
        div()
            .id("canvas")
            .relative()
            .size_full()
            .overflow_hidden()
            .on_scroll(cx.listener(Self::scroll))
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                mouse::left_down(&left, event, window, cx);
            })
            .on_mouse_down(MouseButton::Right, move |event, _, cx| {
                mouse::right_down(&right, event, cx);
            })
            .on_mouse_down(MouseButton::Middle, move |event, _, cx| {
                mouse::middle_down(&middle, event, cx);
            })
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
            .when_some(self.info(), |this, info| {
                this.child(
                    div()
                        .id("canvas-info")
                        .aria_label(info.clone())
                        .absolute()
                        .left_2()
                        .bottom_2()
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .bg(rgba(0x000000b0))
                        .text_color(white())
                        .text_sm()
                        .child(info)
                        .test_support(),
                )
            })
            .test_support()
    }
}
