//! Drives the canvas in a window that is never shown. Each test writes its own
//! images into a temporary folder.

use std::cell::{Cell, RefCell};
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::Root;
use gpui_kit::prelude::*;
use gpui_kit::test::{TestEventExt, TestWindowExt};
use gpui_kit::{
    AnyWindowHandle, App, Bounds, Context, CursorStyle, Entity, InputEvent, Modifiers, MouseButton,
    MouseDownEvent, Pixels, Point, ScrollDelta, ScrollEvent, TestAppContext, Window, div, point,
    px, size,
};
use image::codecs::jpeg::JpegEncoder;
use image::{ImageEncoder, Rgb, RgbImage};
use ml_files::ImageFile;
use ml_ui::view::{self, View};
use ml_ui::{Canvas, Place, Tool};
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
        self.show_only(images, (0..images.len()).collect(), opened, index);
    }

    fn show_only(
        &mut self,
        images: &Arc<[ImageFile]>,
        shown: Arc<[usize]>,
        opened: u64,
        index: Option<usize>,
    ) {
        self.canvas(|canvas, cx| canvas.show(images.clone(), shown, opened, index, cx));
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

    fn info(&mut self) -> Option<String> {
        self.label("canvas-info")
    }

    /// The last line of the info.
    #[track_caller]
    fn assert_brightness(&mut self, percent: u16) {
        let info = self.info().unwrap();
        assert_eq!(info.lines().last(), Some(&*format!("亮度 {percent}%")));
    }

    /// The name of the picture on the screen.
    fn picture(&mut self) -> Option<String> {
        self.label("canvas-picture")
    }

    fn picture_bounds(&mut self) -> Bounds<Pixels> {
        self.frame(|window, _| window.find("canvas-picture").bounds())
    }

    /// One event of a mouse wheel; up is positive.
    fn scroll(&mut self, at: Point<Pixels>, lines: f32) {
        self.scroll_by(at, ScrollDelta::Lines(point(0.0, lines)));
    }

    fn scroll_by(&mut self, at: Point<Pixels>, delta: ScrollDelta) {
        self.frame(|window, cx| {
            let event = ScrollEvent {
                position: at,
                delta,
                modifiers: window.modifiers(),
                ..Default::default()
            };
            window.dispatch_event(event.to_platform_input(), cx);
        });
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

/// A position inside the canvas, in window coordinates.
fn at(x: f32, y: f32) -> Point<Pixels> {
    point(px(LEFT + x), px(TOP + y))
}

/// Zooming around (216, 208), which is 200 and 100 away from the corner of a
/// fitted picture.
fn check_wheel(screen: &mut Screen) {
    let mouse = at(216.0, 208.0);
    screen.assert_picture_at(FITTED);
    // How far it scrolls does not matter.
    screen.scroll(mouse, 3.0);
    screen.assert_picture_at([-8.0, 96.0, 860.16, 430.08]);
    screen.scroll(mouse, -1.0);
    screen.assert_picture_at(FITTED);
    screen.scroll(mouse, -1.0);
    screen.assert_picture_at([37.43, 118.71, 685.71, 342.86]);
}

#[gpui_kit::test]
fn the_wheel_zooms_around_the_mouse(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));

    check_wheel(&mut screen);

    screen.canvas(|canvas, cx| canvas.fit(cx));
    let mouse = at(216.0, 208.0);
    screen.scroll_by(mouse, ScrollDelta::Lines(point(1.0, 0.0)));
    screen.assert_picture_at(FITTED);
    screen.scroll_by(mouse, ScrollDelta::Pixels(point(px(0.0), px(20.0))));
    screen.assert_picture_at([-8.0, 96.0, 860.16, 430.08]);
}

#[gpui_kit::test]
fn the_wheel_works_the_same_at_150_percent(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);
    screen
        .cx
        .simulate_window_scale_factor_change(screen.window, 1.5);
    screen.show_and_wait(&images, 1, Some(0));

    assert_eq!(screen.frame(|window, _| window.scale_factor()), 1.5);
    check_wheel(&mut screen);
}

#[gpui_kit::test]
fn the_right_and_middle_buttons_drag_the_picture(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));
    let [left, top, width, height] = FITTED;

    for button in [MouseButton::Right, MouseButton::Middle] {
        screen.canvas(|canvas, cx| canvas.fit(cx));
        screen.frame(|window, cx| {
            window.pointer_down(at(300.0, 300.0), button, cx);
            window.pointer_move(at(340.0, 280.0), Some(button), cx);
        });
        screen.assert_picture_at([left + 40.0, top - 20.0, width, height]);
        // Outside the canvas, but inside the window.
        screen.frame(|window, cx| window.pointer_move(at(-50.0, -30.0), Some(button), cx));
        screen.assert_picture_at([left - 350.0, top - 330.0, width, height]);
        screen.frame(|window, cx| {
            window.pointer_up(at(-50.0, -30.0), button, cx);
            window.pointer_move(at(300.0, 300.0), None, cx);
        });
        screen.assert_picture_at([left - 350.0, top - 330.0, width, height]);
    }
}

#[gpui_kit::test]
fn a_drag_ends_when_its_button_is_no_longer_held(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));

    screen.frame(|window, cx| {
        window.pointer_down(at(300.0, 300.0), MouseButton::Right, cx);
        window.pointer_move(at(400.0, 300.0), None, cx);
        window.pointer_move(at(500.0, 300.0), Some(MouseButton::Right), cx);
    });
    screen.assert_picture_at(FITTED);
}

#[gpui_kit::test]
fn the_left_button_does_not_drag(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));

    screen.frame(|window, cx| window.drag(at(300.0, 300.0), at(400.0, 350.0), cx));
    screen.assert_picture_at(FITTED);
}

#[gpui_kit::test]
fn a_double_click_and_fit_undo_the_zoom(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));

    let zoomed_and_moved = [32.0, 86.0, 860.16, 430.08];
    let zoom_and_move = |screen: &mut Screen| {
        screen.scroll(at(216.0, 208.0), 1.0);
        screen.frame(|window, cx| {
            window.pointer_down(at(300.0, 300.0), MouseButton::Right, cx);
            window.pointer_move(at(340.0, 290.0), Some(MouseButton::Right), cx);
            window.pointer_up(at(340.0, 290.0), MouseButton::Right, cx);
        });
        screen.assert_picture_at(zoomed_and_moved);
    };

    zoom_and_move(&mut screen);
    screen.frame(|window, cx| window.click("canvas", cx));
    screen.assert_picture_at(zoomed_and_moved);
    screen.frame(|window, cx| window.double_click("canvas", cx));
    screen.assert_picture_at(FITTED);

    zoom_and_move(&mut screen);
    screen.canvas(|canvas, cx| canvas.fit(cx));
    screen.assert_picture_at(FITTED);
}

#[gpui_kit::test]
fn a_new_canvas_size_fits_the_picture_again(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));
    screen.canvas(|canvas, cx| {
        canvas.toggle_info(cx);
        canvas.change_brightness(3, cx);
    });
    screen.scroll(at(216.0, 208.0), 1.0);

    let half = size(px(LEFT + 400.0), px(TOP + 300.0));
    screen.cx.simulate_window_resize(screen.window, half);
    screen.assert_picture_at([8.0, 54.0, 384.0, 192.0]);
    screen.assert_brightness(130);
}

#[gpui_kit::test]
fn brightness_changes_in_steps_and_stops_at_the_limits(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));
    screen.canvas(|canvas, cx| canvas.toggle_info(cx));
    screen.assert_brightness(100);

    for (steps, expected) in [(1, 110), (-1, 100)] {
        screen.canvas(|canvas, cx| canvas.change_brightness(steps, cx));
        screen.assert_brightness(expected);
    }
    for (step, expected) in [(1, 300), (-1, 10)] {
        for _ in 0..40 {
            screen.canvas(|canvas, cx| canvas.change_brightness(step, cx));
        }
        screen.assert_brightness(expected);
    }
}

#[gpui_kit::test]
fn alt_and_the_wheel_change_the_brightness(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));
    screen.canvas(|canvas, cx| canvas.toggle_info(cx));

    screen.frame(|window, cx| window.change_modifiers(Modifiers::alt(), cx));
    for (lines, expected) in [(3.0, 110), (1.0, 120), (-3.0, 110)] {
        screen.scroll(at(216.0, 208.0), lines);
        screen.assert_brightness(expected);
        screen.assert_picture_at(FITTED);
    }
}

#[gpui_kit::test]
fn another_image_resets_the_zoom_and_the_brightness(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 2);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));
    screen.canvas(|canvas, cx| {
        canvas.toggle_info(cx);
        canvas.change_brightness(1, cx);
    });
    screen.scroll(at(216.0, 208.0), 1.0);

    screen.show_and_wait(&images, 1, Some(0));
    screen.assert_picture_at([-8.0, 96.0, 860.16, 430.08]);
    screen.assert_brightness(110);

    screen.show_and_wait(&images, 1, Some(1));
    screen.assert_picture_at(FITTED);
    screen.assert_brightness(100);
}

#[gpui_kit::test]
fn another_image_ends_the_drag(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 2);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));

    screen.frame(|window, cx| window.pointer_down(at(300.0, 300.0), MouseButton::Right, cx));
    screen.show_and_wait(&images, 1, Some(1));
    screen.frame(|window, cx| {
        window.pointer_move(at(400.0, 300.0), Some(MouseButton::Right), cx);
    });
    screen.assert_picture_at(FITTED);
}

#[gpui_kit::test]
fn info_can_be_turned_on_and_off(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 2);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));
    assert_eq!(screen.info(), None);

    // 1000 × 500 pixels of 3 bytes and a header of 54 bytes.
    let info = |name: &str| Some(format!("{name}\n1000 × 500 px\n1.4 MB\n亮度 100%"));
    screen.canvas(|canvas, cx| canvas.toggle_info(cx));
    assert_eq!(screen.info(), info("0.bmp"));
    screen.show_and_wait(&images, 1, Some(1));
    assert_eq!(screen.info(), info("1.bmp"));

    screen.canvas(|canvas, cx| canvas.toggle_info(cx));
    assert_eq!(screen.info(), None);
    screen.show_and_wait(&images, 1, Some(0));
    assert_eq!(screen.info(), None);
}

#[gpui_kit::test]
fn nothing_but_the_info_changes_without_a_picture(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);

    screen.show(&images, 1, Some(0));
    screen.canvas(|canvas, cx| {
        canvas.change_brightness(1, cx);
        canvas.toggle_info(cx);
    });
    screen.scroll(at(216.0, 208.0), 1.0);
    assert_eq!(screen.info(), None);

    screen.cx.run_until_parked();
    screen.assert_picture_at(FITTED);
    screen.assert_brightness(100);
}

/// The smallest EXIF block that says "turn the picture 90° to the right".
const TURN_RIGHT: &[u8] = b"II\x2A\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";

#[gpui_kit::test]
fn sizes_are_the_upright_ones_from_the_file(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let turned = folder.path().join("turned.jpg");
    let mut bytes = Vec::new();
    let mut encoder = JpegEncoder::new(&mut bytes);
    encoder.set_exif_metadata(TURN_RIGHT.to_vec()).unwrap();
    encoder.encode_image(&RgbImage::new(40, 20)).unwrap();
    fs::write(&turned, bytes).unwrap();
    let images: Arc<[ImageFile]> = Arc::new([
        image_file(turned),
        // One more than the graphics card can hold.
        save(&folder, "wide.bmp", 16385, 200),
        save(&folder, "a.tiff", 1000, 500),
    ]);
    let mut screen = Screen::open(cx);
    screen.canvas(|canvas, cx| canvas.toggle_info(cx));

    for (index, expected_size, expected_place) in [
        (0, "20 × 40 px", [256.0, 12.0, 288.0, 576.0]),
        (1, "16385 × 200 px", [16.0, 295.31, 768.0, 9.37]),
        (2, "1000 × 500 px", FITTED),
    ] {
        screen.show_and_wait(&images, 1, Some(index));
        let info = screen.info().unwrap();
        assert_eq!(info.lines().nth(1), Some(expected_size));
        screen.assert_picture_at(expected_place);
    }
}

#[gpui_kit::test]
fn the_next_images_show_at_once(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 10);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));

    for index in 1..=4 {
        // No background work runs in this loop.
        screen.show(&images, 1, Some(index));
        assert_eq!(screen.message(), None);
        assert_eq!(screen.picture(), Some(format!("{index}.bmp")));
        screen.assert_picture_at(FITTED);
    }
}

#[gpui_kit::test]
fn a_late_image_of_the_previous_folder_is_dropped(cx: &mut TestAppContext) {
    let (old, new) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let old = save_many(&old, 5);
    let new: Arc<[ImageFile]> = Arc::new([save(&new, "new.bmp", 500, 500)]);
    let mut screen = Screen::open(cx);

    screen.show(&old, 1, Some(0));
    screen.show(&new, 2, Some(0));
    assert_eq!(screen.message().as_deref(), Some(LOADING));
    screen.cx.run_until_parked();
    assert_eq!(screen.picture().as_deref(), Some("new.bmp"));
    screen.assert_picture_at([112.0, 12.0, 576.0, 576.0]);
}

/// Writes down what it is asked to do. Each call also reads the canvas and asks
/// for a new frame, which panics when the canvas is being updated.
struct Recorder {
    canvas: Entity<Canvas>,
    calls: RefCell<Vec<String>>,
    /// Of each call that gets a place.
    views: RefCell<Vec<View>>,
    draws: Cell<usize>,
    keeps_right_button: Cell<bool>,
}

impl Recorder {
    fn record(&self, call: String, cx: &mut App) {
        // `cancel` comes when the canvas is already at the next picture.
        let size = self.canvas.read(cx).image_size();
        assert!(size == Some((1000, 500)) || call == "cancel");
        cx.notify(self.canvas.entity_id());
        self.calls.borrow_mut().push(call);
    }

    fn record_at(&self, name: &str, at: view::Point, place: &Place, cx: &mut App) {
        assert_eq!(place.image, (1000, 500));
        assert_eq!(place.area.origin, point(px(LEFT), px(TOP)));
        self.views.borrow_mut().push(place.view);
        self.record(format!("{name} {} {}", at.x, at.y), cx);
    }

    /// What was called since the last time.
    fn calls(&self) -> Vec<String> {
        self.calls.take()
    }
}

impl Tool for Recorder {
    fn draw(&self, place: &Place, _: &mut Window, cx: &mut App) {
        assert_eq!(self.canvas.read(cx).image_size(), Some(place.image));
        self.draws.update(|draws| draws + 1);
    }

    fn mouse_down(
        &self,
        at: view::Point,
        _: Modifiers,
        place: &Place,
        _: &mut Window,
        cx: &mut App,
    ) {
        self.record_at("mouse_down", at, place, cx);
    }

    fn mouse_move(
        &self,
        at: view::Point,
        _: Modifiers,
        place: &Place,
        _: &mut Window,
        cx: &mut App,
    ) {
        self.record_at("mouse_move", at, place, cx);
    }

    fn mouse_up(&self, at: view::Point, place: &Place, _: &mut Window, cx: &mut App) {
        self.record_at("mouse_up", at, place, cx);
    }

    fn right_down(&self, cx: &mut App) -> bool {
        self.record("right_down".to_string(), cx);
        self.keeps_right_button.get()
    }

    fn right_click(&self, at: view::Point, place: &Place, _: &mut Window, cx: &mut App) {
        self.record_at("right_click", at, place, cx);
    }

    fn cancel(&self, cx: &mut App) {
        self.record("cancel".to_string(), cx);
    }

    fn mouse_left(&self, cx: &mut App) {
        self.record("mouse_left".to_string(), cx);
    }

    fn cursor(&self, _: view::Point, _: Modifiers, place: &Place, cx: &App) -> CursorStyle {
        assert_eq!(self.canvas.read(cx).image_size(), Some(place.image));
        CursorStyle::Crosshair
    }
}

const LEFT_BUTTON: Option<MouseButton> = Some(MouseButton::Left);
const RIGHT_BUTTON: Option<MouseButton> = Some(MouseButton::Right);

impl Screen<'_> {
    fn use_recorder(&mut self) -> Rc<Recorder> {
        let recorder = Rc::new(Recorder {
            canvas: self.canvas.clone(),
            calls: RefCell::default(),
            views: RefCell::default(),
            draws: Cell::new(0),
            keeps_right_button: Cell::new(false),
        });
        let tool = recorder.clone();
        self.canvas(|canvas, cx| canvas.set_tool(Some(tool), cx));
        recorder
    }

    fn press(&mut self, at: Point<Pixels>, button: MouseButton) {
        self.frame(|window, cx| window.pointer_down(at, button, cx));
    }

    fn move_to(&mut self, at: Point<Pixels>, pressed: Option<MouseButton>) {
        self.frame(|window, cx| window.pointer_move(at, pressed, cx));
    }

    fn release(&mut self, at: Point<Pixels>, button: MouseButton) {
        self.frame(|window, cx| window.pointer_up(at, button, cx));
    }

    /// The press that makes a double click of the click before it.
    fn press_again(&mut self, at: Point<Pixels>) {
        self.frame(|window, cx| {
            let event = MouseDownEvent {
                button: MouseButton::Left,
                position: at,
                click_count: 2,
                ..Default::default()
            };
            window.dispatch_event(event.to_platform_input(), cx);
        });
    }
}

#[gpui_kit::test]
fn the_left_button_belongs_to_the_tool(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));
    let tool = screen.use_recorder();

    screen.press(at(300.0, 300.0), MouseButton::Left);
    screen.move_to(at(350.0, 300.0), LEFT_BUTTON);
    screen.move_to(at(-50.0, -30.0), LEFT_BUTTON);
    screen.release(at(-50.0, -30.0), MouseButton::Left);
    screen.move_to(at(-60.0, -30.0), None);
    screen.move_to(at(-70.0, -30.0), None);
    let expected = [
        "mouse_down 300 300",
        "mouse_move 350 300",
        "mouse_move -50 -30",
        "mouse_up -50 -30",
        "mouse_left",
    ];
    assert_eq!(tool.calls(), expected);
    assert!(tool.draws.get() > 0);
    screen.assert_picture_at(FITTED);
}

#[gpui_kit::test]
fn the_tool_knows_when_the_mouse_leaves(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 2);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));
    let tool = screen.use_recorder();

    screen.move_to(at(300.0, 300.0), None);
    assert_eq!(tool.calls(), ["mouse_move 300 300"]);
    screen.move_to(at(-50.0, 300.0), None);
    assert_eq!(tool.calls(), ["mouse_left"]);
    screen.move_to(at(-60.0, 300.0), None);
    assert!(tool.calls().is_empty());

    // It leaves while the next picture is not ready.
    screen.move_to(at(300.0, 300.0), None);
    let other = TempDir::new().unwrap();
    let other = save_many(&other, 1);
    screen.show(&other, 2, Some(0));
    assert_eq!(tool.calls(), ["mouse_move 300 300", "cancel"]);
    screen.move_to(at(-50.0, 300.0), None);
    assert!(tool.calls().is_empty());
    screen.cx.run_until_parked();
    screen.frame(|_, _| ());
    assert_eq!(tool.calls(), ["mouse_left"]);
}

#[gpui_kit::test]
fn a_lost_release_cancels(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));
    let tool = screen.use_recorder();

    screen.press(at(300.0, 300.0), MouseButton::Left);
    screen.move_to(at(310.0, 300.0), None);
    screen.move_to(at(320.0, 300.0), None);
    screen.release(at(320.0, 300.0), MouseButton::Left);
    let expected = [
        "mouse_down 300 300",
        "cancel",
        "mouse_move 310 300",
        "mouse_move 320 300",
    ];
    assert_eq!(tool.calls(), expected);
}

#[gpui_kit::test]
fn a_right_click_is_not_a_pan(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));
    let tool = screen.use_recorder();
    let [left, top, width, height] = FITTED;

    screen.press(at(300.0, 300.0), MouseButton::Right);
    screen.move_to(at(302.0, 300.0), RIGHT_BUTTON);
    screen.release(at(302.0, 300.0), MouseButton::Right);
    screen.assert_picture_at(FITTED);
    let calls = tool.calls();
    assert_eq!(calls.first().unwrap(), "right_down");
    assert_eq!(calls.last().unwrap(), "right_click 302 300");

    screen.press(at(300.0, 300.0), MouseButton::Right);
    screen.move_to(at(310.0, 300.0), RIGHT_BUTTON);
    screen.assert_picture_at([left + 10.0, top, width, height]);
    screen.move_to(at(300.0, 300.0), RIGHT_BUTTON);
    screen.assert_picture_at(FITTED);
    screen.release(at(300.0, 300.0), MouseButton::Right);
    assert_eq!(tool.calls(), ["right_down"]);
}

#[gpui_kit::test]
fn the_tool_can_take_the_right_button(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));
    let tool = screen.use_recorder();
    tool.keeps_right_button.set(true);

    screen.press(at(300.0, 300.0), MouseButton::Right);
    screen.move_to(at(340.0, 300.0), RIGHT_BUTTON);
    screen.release(at(300.0, 300.0), MouseButton::Right);
    assert_eq!(tool.calls(), ["right_down", "mouse_move 340 300"]);
    screen.assert_picture_at(FITTED);
}

#[gpui_kit::test]
fn the_right_button_pans_during_a_left_drag(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));
    let tool = screen.use_recorder();
    let [left, top, width, height] = FITTED;

    screen.press(at(300.0, 300.0), MouseButton::Left);
    screen.press(at(300.0, 300.0), MouseButton::Right);
    screen.move_to(at(340.0, 300.0), LEFT_BUTTON);
    screen.release(at(340.0, 300.0), MouseButton::Right);
    screen.move_to(at(350.0, 300.0), LEFT_BUTTON);
    screen.release(at(350.0, 300.0), MouseButton::Left);
    let expected = [
        "mouse_down 300 300",
        "right_down",
        "mouse_move 350 300",
        "mouse_up 350 300",
    ];
    assert_eq!(tool.calls(), expected);
    screen.assert_picture_at([left + 40.0, top, width, height]);
}

#[gpui_kit::test]
fn the_middle_button_only_pans(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));
    let tool = screen.use_recorder();

    screen.press(at(300.0, 300.0), MouseButton::Middle);
    screen.release(at(300.0, 300.0), MouseButton::Middle);
    assert!(tool.calls().is_empty());
}

/// Zooms in and clicks twice. The second release is at `end`.
fn click_twice(screen: &mut Screen, end: Point<Pixels>) {
    screen.scroll(at(216.0, 208.0), 1.0);
    let start = at(300.0, 300.0);
    screen.press(start, MouseButton::Left);
    screen.release(start, MouseButton::Left);
    screen.press_again(start);
    if end != start {
        screen.move_to(end, LEFT_BUTTON);
    }
    screen.release(end, MouseButton::Left);
}

#[gpui_kit::test]
fn a_double_click_fits_after_the_release(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));
    let tool = screen.use_recorder();

    click_twice(&mut screen, at(300.0, 300.0));
    let click = ["mouse_down 300 300", "mouse_up 300 300"];
    assert_eq!(tool.calls(), [click, click].concat());
    let views = tool.views.take();
    assert_eq!(views.len(), 4);
    for view in views {
        assert!((view.scale - 0.768 * 1.12).abs() < 1e-9, "{view:?}");
    }
    screen.assert_picture_at(FITTED);
}

#[gpui_kit::test]
fn a_fast_drag_is_not_a_double_click(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 1);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));
    screen.use_recorder();

    click_twice(&mut screen, at(320.0, 300.0));
    screen.assert_picture_at([-8.0, 96.0, 860.16, 430.08]);
}

#[gpui_kit::test]
fn another_image_or_tool_cancels(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 2);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(0));
    let tool = screen.use_recorder();

    screen.press(at(300.0, 300.0), MouseButton::Left);
    screen.show_and_wait(&images, 1, Some(1));
    screen.release(at(300.0, 300.0), MouseButton::Left);
    assert_eq!(tool.calls(), ["mouse_down 300 300", "cancel"]);

    screen.press(at(300.0, 300.0), MouseButton::Left);
    let new_tool = screen.use_recorder();
    screen.release(at(300.0, 300.0), MouseButton::Left);
    assert_eq!(tool.calls(), ["mouse_down 300 300", "cancel"]);
    assert!(new_tool.calls().is_empty());
}

/// Another image can disappear from the list while the user works on this one.
#[gpui_kit::test]
fn another_list_changes_nothing_about_the_image(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let images = save_many(&folder, 3);
    let mut screen = Screen::open(cx);
    screen.show_and_wait(&images, 1, Some(1));
    screen.canvas(|canvas, cx| {
        canvas.toggle_info(cx);
        canvas.change_brightness(1, cx);
    });
    screen.scroll(at(216.0, 208.0), 1.0);
    let tool = screen.use_recorder();
    screen.press(at(300.0, 300.0), MouseButton::Left);

    screen.show_only(&images, [1, 2].into(), 1, Some(1));
    screen.cx.run_until_parked();
    screen.assert_picture_at([-8.0, 96.0, 860.16, 430.08]);
    screen.assert_brightness(110);
    screen.release(at(300.0, 300.0), MouseButton::Left);
    assert_eq!(tool.calls(), ["mouse_down 300 300", "mouse_up 300 300"]);
}

#[gpui_kit::test]
fn the_tool_waits_for_the_picture(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let broken = folder.path().join("broken.png");
    fs::write(&broken, b"not an image").unwrap();
    let images: Arc<[ImageFile]> =
        Arc::new([image_file(broken), save(&folder, "good.bmp", 1000, 500)]);
    let mut screen = Screen::open(cx);
    let tool = screen.use_recorder();
    let use_mouse = |screen: &mut Screen| {
        let size = screen
            .canvas
            .read_with(screen.cx, |canvas, _| canvas.image_size());
        assert_eq!(size, None);
        for button in [MouseButton::Left, MouseButton::Right] {
            screen.move_to(at(300.0, 300.0), None);
            screen.press(at(300.0, 300.0), button);
            screen.release(at(300.0, 300.0), button);
            screen.move_to(at(-50.0, 300.0), None);
        }
    };

    screen.show(&images, 1, Some(0));
    use_mouse(&mut screen);
    screen.cx.run_until_parked();
    use_mouse(&mut screen);
    assert!(tool.calls().is_empty());
    assert_eq!(tool.draws.get(), 0);

    screen.show_and_wait(&images, 1, Some(1));
    assert!(tool.calls().is_empty());
    let size = screen
        .canvas
        .read_with(screen.cx, |canvas, _| canvas.image_size());
    assert_eq!(size, Some((1000, 500)));
    screen.frame(|_, _| ());
    assert!(tool.draws.get() > 0);
}
