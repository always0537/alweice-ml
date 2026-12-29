//! What the picture looks like. The tests in `tests/` cannot see pixels.

use std::path::PathBuf;

use gpui_kit::{TestAppContext, WindowHandle};
use image::{Rgb, RgbImage};
use tempfile::TempDir;

use super::*;

fn save(folder: &TempDir, name: &str, color: [u8; 3]) -> ImageFile {
    let path: PathBuf = folder.path().join(name);
    RgbImage::from_pixel(2, 1, Rgb(color)).save(&path).unwrap();
    ImageFile {
        path,
        name: name.into(),
        bytes: 0,
    }
}

fn open(cx: &mut TestAppContext) -> WindowHandle<Canvas> {
    cx.update(gpui_kit::init);
    cx.open_window(size(px(200.0), px(100.0)), Canvas::new)
}

fn act(
    window: WindowHandle<Canvas>,
    cx: &mut TestAppContext,
    act: impl FnOnce(&mut Canvas, &mut Context<Canvas>),
) {
    window.update(cx, |canvas, _, cx| act(canvas, cx)).unwrap();
}

/// The first pixel on the screen, as BGRA.
fn pixel(window: WindowHandle<Canvas>, cx: &mut TestAppContext) -> [u8; 4] {
    window
        .update(cx, |canvas, _, _| {
            let image = canvas.placed().unwrap().image;
            *image.as_bytes(0).unwrap().first_chunk().unwrap()
        })
        .unwrap()
}

#[gpui_kit::test]
fn brightness_always_starts_from_the_file(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images: Arc<[ImageFile]> = Arc::new([save(&folder, "a.png", [200, 100, 50])]);
    let window = open(cx);
    act(window, cx, |canvas, cx| {
        canvas.show(images, [0].into(), 1, Some(0), cx)
    });
    cx.run_until_parked();
    assert_eq!(pixel(window, cx), [50, 100, 200, 255]);

    for (steps, expected) in [
        (10, [100, 200, 255, 255]),
        (-15, [25, 50, 100, 255]),
        (5, [50, 100, 200, 255]),
    ] {
        act(window, cx, |canvas, cx| canvas.change_brightness(steps, cx));
        cx.run_until_parked();
        assert_eq!(pixel(window, cx), expected);
    }
}

#[gpui_kit::test]
fn quick_steps_end_at_the_last_brightness(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images: Arc<[ImageFile]> = Arc::new([save(&folder, "a.png", [100, 100, 100])]);
    let window = open(cx);
    act(window, cx, |canvas, cx| {
        canvas.show(images, [0].into(), 1, Some(0), cx)
    });
    cx.run_until_parked();

    act(window, cx, |canvas, cx| {
        for _ in 0..5 {
            canvas.change_brightness(1, cx);
        }
    });
    cx.run_until_parked();
    assert_eq!(pixel(window, cx), [150, 150, 150, 255]);
}

#[gpui_kit::test]
fn a_late_brightness_does_not_reach_the_next_image(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images: Arc<[ImageFile]> = Arc::new([
        save(&folder, "a.png", [10, 10, 10]),
        save(&folder, "b.png", [20, 20, 20]),
    ]);
    let window = open(cx);
    let first = images.clone();
    act(window, cx, |canvas, cx| {
        canvas.show(first, [0, 1].into(), 1, Some(0), cx)
    });
    cx.run_until_parked();

    act(window, cx, |canvas, cx| {
        canvas.change_brightness(5, cx);
        canvas.show(images, [0, 1].into(), 1, Some(1), cx);
    });
    cx.run_until_parked();
    assert_eq!(pixel(window, cx), [20, 20, 20, 255]);
}

#[test]
fn only_going_out_counts_as_leaving_the_window() {
    for (was, is, left) in [
        (false, false, false),
        (false, true, false),
        (true, true, false),
        (true, false, true),
    ] {
        assert_eq!(mouse::has_left(was, is), left, "{was} {is}");
    }
}
