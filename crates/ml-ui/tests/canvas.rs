//! Drives the canvas in a window that is never shown. Each test writes its own
//! images into a temporary folder.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::base::Root;
use gpui_kit::prelude::*;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, App, Bounds, Context, Entity, Pixels, TestAppContext, Window, div, px, size,
};
use image::{Rgb, RgbImage};
use ml_files::ImageFile;
use ml_ui::Canvas;
use tempfile::TempDir;

const LOADING: &str = "正在載入圖片…";

/// Leaves room at the left and the top, so that window coordinates and canvas
/// coordinates differ.
struct Host(Entity<Canvas>);

const LEFT: f32 = 100.0;
const TOP: f32 = 50.0;

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .pl(px(LEFT))
            .pt(px(TOP))
            .child(self.0.clone())
    }
}

struct Screen<'a> {
    cx: &'a mut TestAppContext,
    window: AnyWindowHandle,
    canvas: Entity<Canvas>,
}

impl<'a> Screen<'a> {
    /// The canvas is 800 × 600.
    fn open(cx: &'a mut TestAppContext) -> Self {
        cx.update(gpui_kit::init);
        cx.update(|cx| cx.set_reduce_motion(true));
        let mut canvas = None;
        let window = cx.open_window(size(px(LEFT + 800.0), px(TOP + 600.0)), |window, cx| {
            let view = cx.new(|cx| Canvas::new(window, cx));
            canvas = Some(view.clone());
            let host = cx.new(|_| Host(view));
            Root::new(host, window, cx)
        });
        cx.run_until_parked();
        Self {
            cx,
            window: window.into(),
            canvas: canvas.unwrap(),
        }
    }

    fn canvas(&mut self, act: impl FnOnce(&mut Canvas, &mut Context<Canvas>)) {
        self.canvas.update(self.cx, act);
    }

    /// Does not wait for background work.
    fn show(&mut self, images: &Arc<[ImageFile]>, opened: u64, index: Option<usize>) {
        self.canvas(|canvas, cx| canvas.show(images.clone(), opened, index, cx));
    }

    fn show_and_wait(&mut self, images: &Arc<[ImageFile]>, opened: u64, index: Option<usize>) {
        self.show(images, opened, index);
        self.cx.run_until_parked();
    }

    fn frame<T>(&mut self, act: impl FnOnce(&mut Window, &mut App) -> T) -> T {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                act(window, cx)
            })
            .unwrap()
    }

    fn label(&mut self, id: &'static str) -> Option<String> {
        self.frame(|window, _| Some(window.try_find(id)?.label()?.to_string()))
    }

    fn message(&mut self) -> Option<String> {
        self.label("canvas-message")
    }

    /// The name of the picture on the screen.
    fn picture(&mut self) -> Option<String> {
        self.label("canvas-picture")
    }

    fn picture_bounds(&mut self) -> Bounds<Pixels> {
        self.frame(|window, _| window.find("canvas-picture").bounds())
    }

    /// Left, top, width and height, inside the canvas.
    #[track_caller]
    fn assert_picture_at(&mut self, expected: [f32; 4]) {
        let bounds = self.picture_bounds();
        let actual = [
            f32::from(bounds.origin.x) - LEFT,
            f32::from(bounds.origin.y) - TOP,
            f32::from(bounds.size.width),
            f32::from(bounds.size.height),
        ];
        // Layout rounds to whole pixels.
        let close = actual
            .iter()
            .zip(expected)
            .all(|(a, e)| (a - e).abs() <= 1.0);
        assert!(close, "the picture is at {actual:?}, not {expected:?}");
    }
}

/// Where a 1000 × 500 image goes when it is fitted.
const FITTED: [f32; 4] = [16.0, 108.0, 768.0, 384.0];

fn image_file(path: PathBuf) -> ImageFile {
    ImageFile {
        name: path.file_name().unwrap().to_string_lossy().into_owned(),
        bytes: fs::metadata(&path).map_or(0, |metadata| metadata.len()),
        path,
    }
}

fn save(folder: &TempDir, name: &str, width: u32, height: u32) -> ImageFile {
    let path = folder.path().join(name);
    RgbImage::from_pixel(width, height, Rgb([200, 100, 50]))
        .save(&path)
        .unwrap();
    image_file(path)
}

/// Images of 1000 × 500, named `0.bmp`, `1.bmp` and so on.
fn save_many(folder: &TempDir, count: usize) -> Arc<[ImageFile]> {
    (0..count)
        .map(|index| save(folder, &format!("{index}.bmp"), 1000, 500))
        .collect()
}

#[gpui_kit::test]
fn a_picture_that_is_not_ready_shows_a_message(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 10);
    let mut screen = Screen::open(cx);

    screen.show(&images, 1, Some(0));
    assert_eq!(screen.message().as_deref(), Some(LOADING));
    assert_eq!(screen.picture(), None);
    screen.cx.run_until_parked();
    assert_eq!(screen.picture().as_deref(), Some("0.bmp"));

    screen.show(&images, 1, Some(9));
    assert_eq!(screen.message().as_deref(), Some(LOADING));
    assert_eq!(screen.picture(), None);
    screen.cx.run_until_parked();
    assert_eq!(screen.picture().as_deref(), Some("9.bmp"));
}

#[gpui_kit::test]
fn a_ready_picture_fits_the_canvas(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);

    screen.show_and_wait(&images, 1, Some(0));
    assert_eq!(screen.picture().as_deref(), Some("0.bmp"));
    assert_eq!(screen.message(), None);
    screen.assert_picture_at(FITTED);
}

#[gpui_kit::test]
fn an_unreadable_picture_does_not_affect_the_next_one(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let broken = folder.path().join("broken.png");
    fs::write(&broken, b"not an image").unwrap();
    let images: Arc<[ImageFile]> = Arc::new([
        image_file(broken),
        image_file(folder.path().join("missing.png")),
        save(&folder, "good.png", 1000, 500),
    ]);
    let mut screen = Screen::open(cx);

    for (index, name) in [(0, "broken.png"), (1, "missing.png")] {
        screen.show_and_wait(&images, 1, Some(index));
        assert_eq!(screen.message(), Some(format!("{name}\n無法顯示這張圖片")));
        assert_eq!(screen.picture(), None);
    }
    screen.show_and_wait(&images, 1, Some(2));
    assert_eq!(screen.message(), None);
    screen.assert_picture_at(FITTED);
}

#[gpui_kit::test]
fn no_index_shows_nothing(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);

    for index in [None, Some(0), None] {
        screen.show_and_wait(&images, 1, index);
        assert_eq!(screen.picture().is_some(), index.is_some());
        assert_eq!(screen.message(), None);
    }
}
