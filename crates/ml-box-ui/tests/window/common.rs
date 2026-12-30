use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gpui_kit::base::Root;
use gpui_kit::prelude::*;
use gpui_kit::test::{TestEventExt, TestWindowExt};
use gpui_kit::{
    AnyWindowHandle, App, Bounds, ElementId, InputEvent, KeyDownEvent, Keystroke, MouseButton,
    MouseDownEvent, Pixels, Point, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext,
    Window, point, px, size,
};
use image::{Rgb, RgbImage};
use ml_box_ui::{BoxWork, COMMANDS, Characters, FIXED_KEYS};
use ml_label::{BoxLabels, LabelBox};
use ml_session::{Fit, Mode, ModeId, Saver};
use ml_ui::keys::Command;
use ml_ui::view::{self, View};
use ml_ui::{
    Check, Desk, Files, Language, MainView, ModeView, Problem, Release, Start, Updates, Version,
    Work, set_language,
};
use tempfile::TempDir;

/// The size of the images, unless a test needs another one.
pub const IMAGE: (u32, u32) = (100, 80);

/// A temporary folder with room for a state file and folders of images.
pub struct Place {
    folder: TempDir,
}

impl Place {
    pub fn new() -> Self {
        Self {
            folder: TempDir::new().unwrap(),
        }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// Has to happen before the app starts.
    pub fn choose_keys(&self, shortcuts: &str) {
        let settings = format!(r#"{{"shortcuts": {shortcuts}}}"#);
        fs::write(self.path("settings.json"), settings).unwrap();
    }

    /// A folder with images of 100 × 80, named `0.bmp`, `1.bmp` and so on, and
    /// the given files.
    pub fn image_folder(&self, name: &str, count: usize, files: &[(&str, &str)]) -> PathBuf {
        self.folder_of(IMAGE, name, count, files)
    }

    pub fn folder_of(
        &self,
        (width, height): (u32, u32),
        name: &str,
        count: usize,
        files: &[(&str, &str)],
    ) -> PathBuf {
        let root = self.path(name);
        fs::create_dir(&root).unwrap();
        for index in 0..count {
            RgbImage::from_pixel(width, height, Rgb([200, 100, 50]))
                .save(root.join(format!("{index}.bmp")))
                .unwrap();
        }
        for (file, text) in files {
            fs::write(root.join(file), text).unwrap();
        }
        root
    }
}

pub fn modified(file: &Path) -> SystemTime {
    fs::metadata(file).unwrap().modified().unwrap()
}

/// The content and the time of the last change of each label file.
pub fn label_files(folder: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "txt"))
        .map(|path| {
            let modified = modified(&path);
            (path.clone(), (fs::read(path).unwrap(), modified))
        })
        .collect()
}

/// The text of a label file with boxes at these edges, in image pixels.
pub fn text(boxes: &[(u32, [f64; 4])]) -> String {
    let boxes = boxes
        .iter()
        .map(|(class, [left, top, right, bottom])| {
            LabelBox::from_pixels(*class, *left, *top, *right, *bottom, IMAGE).unwrap()
        })
        .collect();
    let labels = BoxLabels {
        boxes,
        kept: vec![],
    };
    labels.to_text().unwrap()
}

/// Nothing but the work of this crate.
struct TestMode {
    characters: Characters,
    saver: Arc<Mutex<Option<Saver>>>,
    lists: Arc<AtomicUsize>,
}

impl Mode for TestMode {
    fn id(&self) -> ModeId {
        "test"
    }

    fn name(&self) -> &str {
        "Test"
    }

    fn description(&self) -> &str {
        "a mode for tests"
    }

    fn fit(&self, _: &dyn Fn(&str) -> Option<String>) -> Fit {
        Fit::Fits("fits every folder".to_string())
    }

    fn label_fits(&self, _: &str) -> bool {
        true
    }
}

impl ModeView for TestMode {
    fn commands(&self) -> &'static [Command] {
        COMMANDS
    }

    fn fixed_keys(&self) -> &'static [&'static str] {
        FIXED_KEYS
    }

    fn start(&self, mut desk: Desk, window: &mut Window, cx: &mut App) -> Rc<dyn Work> {
        *self.saver.lock().unwrap() = Some(desk.saver.clone());
        let (lists, list_only) = (self.lists.clone(), desk.list_only);
        desk.list_only = Rc::new(move |matches, cx| {
            lists.fetch_add(1, Ordering::Relaxed);
            list_only(matches, cx);
        });
        BoxWork::start(desk, self.characters, window, cx)
    }
}

/// The app is the newest one until a test says otherwise. Nothing here reaches the
/// network or starts anything.
#[derive(Default)]
pub struct FakeUpdates {
    has_newer: AtomicBool,
}

impl FakeUpdates {
    pub fn publish(&self) {
        self.has_newer.store(true, Ordering::Relaxed);
    }
}

impl Updates for FakeUpdates {
    fn current(&self) -> &Version {
        const { &Version::new(1, 2, 3) }
    }

    fn check(&self) -> Result<Check, Problem> {
        Ok(if self.has_newer.load(Ordering::Relaxed) {
            let version = Version::new(1, 3, 0);
            Check::New(Release { version })
        } else {
            Check::UpToDate
        })
    }

    fn download(
        &self,
        _: &Release,
        _: &AtomicBool,
        _: &dyn Fn(u64, u64),
    ) -> Result<Start, Problem> {
        assert!(self.has_newer.load(Ordering::Relaxed), "nothing is newer");
        Ok(Box::new(|| Ok(())))
    }

    fn is_alone(&self) -> bool {
        true
    }
}

pub struct Screen<'a> {
    pub cx: &'a mut TestAppContext,
    window: AnyWindowHandle,
    folder: PathBuf,
    saver: Arc<Mutex<Option<Saver>>>,
    lists: Arc<AtomicUsize>,
    pub updates: Arc<FakeUpdates>,
    /// The size of the images.
    image: (u32, u32),
    /// Where the picture is on the canvas.
    view: View,
}

impl<'a> Screen<'a> {
    /// Opens the folder at its first image.
    pub fn open(place: &Place, folder: &Path, cx: &'a mut TestAppContext) -> Self {
        Self::open_with(IMAGE, (1200.0, 800.0), place, folder, cx)
    }

    /// In a mode where typing a character chooses its class.
    pub fn open_typing(place: &Place, folder: &Path, cx: &'a mut TestAppContext) -> Self {
        let characters = Characters::Shortcuts;
        Self::open_as(characters, IMAGE, (1200.0, 800.0), place, folder, cx)
    }

    pub fn open_with(
        image: (u32, u32),
        window: (f32, f32),
        place: &Place,
        folder: &Path,
        cx: &'a mut TestAppContext,
    ) -> Self {
        Self::open_as(Characters::None, image, window, place, folder, cx)
    }

    fn open_as(
        characters: Characters,
        image: (u32, u32),
        window: (f32, f32),
        place: &Place,
        folder: &Path,
        cx: &'a mut TestAppContext,
    ) -> Self {
        // The thread that saves is not one of the test.
        cx.executor().allow_parking();
        cx.update(gpui_kit::init);
        cx.update(|cx| cx.set_reduce_motion(true));
        let files = Files {
            state: place.path("state.json"),
            settings: place.path("settings.json"),
            licenses: place.path("licenses.txt"),
        };
        let saver = Arc::new(Mutex::new(None));
        let lists = Arc::new(AtomicUsize::new(0));
        let mode = Arc::new(TestMode {
            characters,
            saver: saver.clone(),
            lists: lists.clone(),
        });
        let updates = Arc::<FakeUpdates>::default();
        let window = cx.open_window(size(px(window.0), px(window.1)), |window, cx| {
            let view = cx.new(|cx| MainView::new(vec![mode], files, updates.clone(), window, cx));
            Root::new(view, window, cx)
        });
        cx.run_until_parked();
        let mut screen = Self {
            cx,
            window: window.into(),
            folder: folder.to_path_buf(),
            saver,
            lists,
            updates,
            image,
            view: View {
                scale: 1.0,
                origin: view::Point { x: 0.0, y: 0.0 },
            },
        };
        screen.open_folder(folder);
        screen.click("mode-confirm");
        screen.view = screen.fitted();
        screen
    }

    pub fn open_folder(&mut self, folder: &Path) {
        self.open_without_waiting(folder);
        self.cx.run_until_parked();
    }

    pub fn open_without_waiting(&mut self, folder: &Path) {
        self.click("toolbar-open");
        let folder = folder.to_path_buf();
        self.cx
            .simulate_path_prompt_response(|_| Some(vec![folder]));
    }

    pub fn frame<T>(&mut self, act: impl FnOnce(&mut Window, &mut App) -> T) -> T {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                act(window, cx)
            })
            .unwrap()
    }

    /// How the canvas shows a picture at first.
    fn fitted(&mut self) -> View {
        let canvas = self.frame(|window, _| window.find("canvas").bounds().size);
        let (width, height) = self.image;
        View::fit(
            view::Point {
                x: canvas.width.into(),
                y: canvas.height.into(),
            },
            view::Point {
                x: width.into(),
                y: height.into(),
            },
        )
    }

    /// The window position of a point of the image.
    pub fn at(&mut self, x: f64, y: f64) -> Point<Pixels> {
        let at = self.view.to_canvas(view::Point { x, y });
        let canvas = self.frame(|window, _| window.find("canvas").bounds().origin);
        canvas + point(px(at.x as f32), px(at.y as f32))
    }

    /// One step of the wheel over a point of the image.
    pub fn zoom_in(&mut self, x: f64, y: f64) {
        let position = self.at(x, y);
        self.frame(|window, cx| {
            let event = ScrollEvent {
                position,
                delta: ScrollDelta::Lines(point(0.0, 1.0)),
                ..Default::default()
            };
            window.dispatch_event(event.to_platform_input(), cx);
        });
        let at = self.view.to_canvas(view::Point { x, y });
        self.view = self.view.zoom_in(at);
    }

    pub fn move_to(&mut self, x: f64, y: f64) {
        let at = self.at(x, y);
        self.frame(|window, cx| window.pointer_move(at, None, cx));
    }

    pub fn down(&mut self, x: f64, y: f64) {
        self.move_to(x, y);
        let at = self.at(x, y);
        self.frame(|window, cx| window.pointer_down(at, MouseButton::Left, cx));
    }

    /// With the left button down.
    pub fn drag_to(&mut self, x: f64, y: f64) {
        let at = self.at(x, y);
        self.frame(|window, cx| window.pointer_move(at, Some(MouseButton::Left), cx));
    }

    pub fn up(&mut self, x: f64, y: f64) {
        let at = self.at(x, y);
        self.frame(|window, cx| window.pointer_up(at, MouseButton::Left, cx));
        self.cx.run_until_parked();
    }

    pub fn click_at(&mut self, x: f64, y: f64) {
        self.down(x, y);
        self.up(x, y);
    }

    pub fn right_click_at(&mut self, x: f64, y: f64) {
        self.move_to(x, y);
        let at = self.at(x, y);
        self.frame(|window, cx| {
            window.pointer_down(at, MouseButton::Right, cx);
            window.pointer_up(at, MouseButton::Right, cx);
        });
        self.cx.run_until_parked();
    }

    pub fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        self.down(from.0, from.1);
        self.drag_to((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        self.drag_to(to.0, to.1);
        self.up(to.0, to.1);
    }

    /// The mouse moves this many canvas pixels to the right before the release.
    pub fn shaky_click_at(&mut self, x: f64, y: f64, shake: f32) {
        self.shaky_press(x, y, shake, 1);
    }

    /// Only the second click is shaky.
    pub fn shaky_double_click_at(&mut self, x: f64, y: f64, shake: f32) {
        self.click_at(x, y);
        self.shaky_press(x, y, shake, 2);
    }

    fn shaky_press(&mut self, x: f64, y: f64, shake: f32, click_count: usize) {
        let at = self.at(x, y);
        let shaken = at + point(px(shake), px(0.0));
        self.frame(|window, cx| {
            window.pointer_move(at, None, cx);
            let event = MouseDownEvent {
                button: MouseButton::Left,
                position: at,
                click_count,
                ..Default::default()
            };
            window.dispatch_event(event.to_platform_input(), cx);
            window.pointer_move(shaken, Some(MouseButton::Left), cx);
            window.pointer_up(shaken, MouseButton::Left, cx);
        });
        self.cx.run_until_parked();
    }

    /// Whether the picture is shown as it was at first.
    pub fn is_fitted(&mut self) -> bool {
        let origin = self.fitted().origin;
        let actual = self.frame(|window, _| {
            let picture = window.find("canvas-picture").bounds().origin;
            picture - window.find("canvas").bounds().origin
        });
        // Layout rounds to whole pixels.
        (f64::from(actual.x) - origin.x).abs() <= 1.0
            && (f64::from(actual.y) - origin.y).abs() <= 1.0
    }

    pub fn press(&mut self, key: &str) {
        self.press_without_waiting(key);
        self.cx.run_until_parked();
    }

    pub fn press_without_waiting(&mut self, key: &str) {
        self.frame(|window, cx| window.press(key, cx));
    }

    /// Like a key that is held down: the system repeats it.
    pub fn repeat(&mut self, key: &'static str) {
        let event = KeyDownEvent {
            keystroke: Keystroke::parse(key).unwrap(),
            is_held: true,
            prefer_character_input: false,
        }
        .to_platform_input();
        self.frame(|window, cx| window.dispatch_event(event, cx));
        self.cx.run_until_parked();
    }

    pub fn hover(&mut self, id: impl Into<ElementId>) {
        self.frame(|window, cx| window.hover(id, cx));
        self.cx.run_until_parked();
    }

    pub fn right_click(&mut self, id: impl Into<ElementId>) {
        self.frame(|window, cx| window.right_click(id, cx));
        self.cx.run_until_parked();
    }

    /// Types into the text field that has the focus.
    pub fn type_text(&mut self, text: &str) {
        self.frame(|window, cx| window.input(text, cx));
        self.cx.run_until_parked();
    }

    pub fn click(&mut self, id: impl Into<ElementId>) {
        self.frame(|window, cx| window.click(id, cx));
        self.cx.run_until_parked();
    }

    pub fn shows(&mut self, id: impl Into<ElementId>) -> bool {
        self.frame(|window, _| window.try_find(id).is_some())
    }

    /// Whether a button looks pressed.
    pub fn is_on(&mut self, id: &'static str) -> bool {
        self.frame(|window, _| window.find(id).checked()) == Some(true)
    }

    pub fn is_selected(&mut self, id: impl Into<ElementId>) -> bool {
        self.frame(|window, _| window.find(id).selected()) == Some(true)
    }

    pub fn bounds(&mut self, id: impl Into<ElementId>) -> Bounds<Pixels> {
        self.frame(|window, _| window.find(id).bounds())
    }

    /// Also `false` when there is no such element.
    pub fn is_enabled(&mut self, id: impl Into<ElementId>) -> bool {
        self.frame(|window, _| {
            let element = window.try_find(id);
            element.is_some_and(|element| element.disabled() != Some(true))
        })
    }

    #[track_caller]
    pub fn assert_label(&mut self, id: impl Into<ElementId>, expected: &str) {
        let label = self.frame(|window, _| Some(window.try_find(id)?.label()?.to_string()));
        assert_eq!(label.as_deref(), Some(expected));
    }

    /// Like `assert_label`, but does not draw the window again before it looks.
    #[track_caller]
    pub fn assert_drawn(&mut self, id: impl Into<ElementId>, expected: &str) {
        let label = self
            .cx
            .update_window(self.window, |_, window, _| {
                Some(window.try_find(id)?.label()?.to_string())
            })
            .unwrap();
        assert_eq!(label.as_deref(), Some(expected));
    }

    /// What the settings of the app do.
    pub fn set_language(&mut self, language: Language) {
        self.cx.update(|cx| set_language(language, cx));
        self.cx.run_until_parked();
    }

    /// How many times the work has said which images to list.
    pub fn lists(&self) -> usize {
        self.lists.load(Ordering::Relaxed)
    }

    /// One step of the work in the background after the other.
    pub fn tick_until(&mut self, is_done: impl Fn(&mut Self) -> bool) {
        while !is_done(self) {
            assert!(self.cx.executor().tick(), "nothing is left to do");
        }
    }

    /// What was saved last for an image, even when it is not on the disk yet.
    #[track_caller]
    pub fn assert_saved(&self, file: &str, expected: Option<&str>) {
        let saver = self.saver.lock().unwrap().clone().unwrap();
        let text = saver.read(&self.folder.join(file)).unwrap();
        assert_eq!(text.as_deref(), expected, "{file}");
    }

    /// Lets closed notices and dialogs disappear.
    pub fn let_animations_end(&mut self) {
        for _ in 0..4 {
            self.frame(|_, _| ());
            self.cx.executor().advance_clock(Duration::from_secs(1));
            self.cx.run_until_parked();
        }
    }

    pub fn is_gone(&self) -> bool {
        self.cx.windows().is_empty()
    }

    /// The way the user closes it. Everything is written after that.
    pub fn close(mut self) {
        assert!(self.try_to_close(), "the window refused to close");
    }

    /// Returns whether the window closes. It stays there in any case.
    pub fn try_to_close(&mut self) -> bool {
        VisualTestContext::from_window(self.window, self.cx).simulate_close()
    }
}
