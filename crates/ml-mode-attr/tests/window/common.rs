use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use gpui_kit::base::Root;
use gpui_kit::prelude::*;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, App, Bounds, ElementId, Pixels, ScrollDelta, TestAppContext,
    VisualTestContext, Window, point, px, size,
};
use image::{Rgb, RgbImage};
use ml_mode_attr::AttrMode;
use ml_session::{Fit, Mode, ModeId, Saver};
use ml_ui::keys::Command;
use ml_ui::{
    Check, Desk, Files, Language, MainView, ModeView, Problem, Release, Start, Updates, Version,
    Work, set_language,
};
use tempfile::TempDir;

/// 2, 3 and 2 items.
pub const PLATES: &str = "single text GENDER Male Female
multiple color TOP 255,0,0 White other
single text AGE Young Old
";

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

    /// A folder with `PLATES`, images named `0.bmp`, `1.bmp` and so on, and the
    /// given files.
    pub fn image_folder(&self, name: &str, count: usize, files: &[(&str, &str)]) -> PathBuf {
        let root = self.path(name);
        fs::create_dir(&root).unwrap();
        for index in 0..count {
            RgbImage::from_pixel(40, 20, Rgb([200, 100, 50]))
                .save(root.join(format!("{index}.bmp")))
                .unwrap();
        }
        for (file, text) in [("plate.names", PLATES)].iter().chain(files) {
            fs::write(root.join(file), text).unwrap();
        }
        root
    }
}

/// The content and the time of the last change of each label file.
pub fn label_files(folder: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "txt"))
        .map(|path| {
            let modified = fs::metadata(&path).unwrap().modified().unwrap();
            (path.clone(), (fs::read(path).unwrap(), modified))
        })
        .collect()
}

/// The real mode, but a test can see what it saves and change the folder right
/// before it starts.
struct TestMode {
    before_start: fn(&Path),
    saver: Arc<Mutex<Option<Saver>>>,
}

impl Mode for TestMode {
    fn id(&self) -> ModeId {
        AttrMode.id()
    }

    fn name(&self) -> &str {
        AttrMode.name()
    }

    fn description(&self) -> &str {
        AttrMode.description()
    }

    fn fit(&self, root_file: &dyn Fn(&str) -> Option<String>) -> Fit {
        AttrMode.fit(root_file)
    }

    fn label_fits(&self, text: &str) -> bool {
        AttrMode.label_fits(text)
    }
}

impl ModeView for TestMode {
    fn commands(&self) -> &'static [Command] {
        AttrMode.commands()
    }

    fn fixed_keys(&self) -> &'static [&'static str] {
        AttrMode.fixed_keys()
    }

    fn start(&self, desk: Desk, window: &mut Window, cx: &mut App) -> Rc<dyn Work> {
        (self.before_start)(&desk.root);
        *self.saver.lock().unwrap() = Some(desk.saver.clone());
        AttrMode.start(desk, window, cx)
    }
}

/// These tests are not about updates.
struct NoUpdates;

impl Updates for NoUpdates {
    fn current(&self) -> &Version {
        const { &Version::new(1, 2, 3) }
    }

    fn check(&self) -> Result<Check, Problem> {
        Ok(Check::UpToDate)
    }

    fn download(
        &self,
        _: &Release,
        _: &AtomicBool,
        _: &dyn Fn(u64, u64),
    ) -> Result<Start, Problem> {
        panic!("this test does not download anything");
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
}

impl<'a> Screen<'a> {
    /// Opens the folder at its first image.
    pub fn open(place: &Place, folder: &Path, cx: &'a mut TestAppContext) -> Self {
        Self::open_after(|_| (), place, folder, cx)
    }

    /// Calls `before_start` with the folder each time the mode starts.
    pub fn open_after(
        before_start: fn(&Path),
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
        let mode = Arc::new(TestMode {
            before_start,
            saver: saver.clone(),
        });
        let updates = Arc::new(NoUpdates);
        let window = cx.open_window(size(px(1200.0), px(800.0)), |window, cx| {
            let view = cx.new(|cx| MainView::new(vec![mode], files, updates, window, cx));
            Root::new(view, window, cx)
        });
        cx.run_until_parked();
        let mut screen = Self {
            cx,
            window: window.into(),
            folder: folder.to_path_buf(),
            saver,
        };
        screen.open_folder(folder);
        // The mode of a folder that was open before is known.
        if screen.shows("mode-confirm") {
            screen.click("mode-confirm");
        }
        screen
    }

    fn open_folder(&mut self, folder: &Path) {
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

    pub fn press(&mut self, key: &str) {
        self.frame(|window, cx| window.press(key, cx));
        self.cx.run_until_parked();
    }

    pub fn click(&mut self, id: impl Into<ElementId>) {
        self.click_without_waiting(id);
        self.cx.run_until_parked();
    }

    pub fn click_without_waiting(&mut self, id: impl Into<ElementId>) {
        self.frame(|window, cx| window.click(id, cx));
    }

    /// Clicks an item, counted over all plates.
    pub fn choose(&mut self, item: usize) {
        self.click(("attribute", item));
    }

    /// With the mouse over the list.
    pub fn scroll_down(&mut self, distance: f32) {
        self.frame(|window, cx| {
            let delta = ScrollDelta::Pixels(point(px(0.0), px(-distance)));
            window.scroll("attributes-list", delta, cx);
        });
        self.cx.run_until_parked();
    }

    pub fn shows(&mut self, id: impl Into<ElementId>) -> bool {
        self.frame(|window, _| window.try_find(id).is_some())
    }

    pub fn bounds(&mut self, id: impl Into<ElementId>) -> Bounds<Pixels> {
        self.frame(|window, _| window.find(id).bounds())
    }

    pub fn is_enabled(&mut self, id: impl Into<ElementId>) -> bool {
        self.frame(|window, _| window.find(id).disabled()) != Some(true)
    }

    pub fn label(&mut self, id: impl Into<ElementId>) -> Option<String> {
        self.frame(|window, _| Some(window.try_find(id)?.label()?.to_string()))
    }

    #[track_caller]
    pub fn assert_label(&mut self, id: impl Into<ElementId>, expected: &str) {
        assert_eq!(self.label(id).as_deref(), Some(expected));
    }

    /// The choices on the screen, written like in a label file.
    #[track_caller]
    pub fn assert_chosen(&mut self, expected: &str) {
        let chosen: String = (0..expected.len())
            .map(|item| {
                let checked = self.frame(|window, _| window.find(("attribute", item)).checked());
                match checked {
                    Some(true) => '1',
                    Some(false) => '0',
                    None => '?',
                }
            })
            .collect();
        assert_eq!(chosen, expected);
    }

    /// What the settings of the app do.
    pub fn set_language(&mut self, language: Language) {
        self.cx.update(|cx| set_language(language, cx));
        self.cx.run_until_parked();
    }

    /// What was saved last for an image, even when it is not on the disk yet.
    #[track_caller]
    pub fn assert_saved(&self, file: &str, expected: Option<&str>) {
        let saver = self.saver.lock().unwrap().clone().unwrap();
        let text = saver.read(&self.folder.join(file)).unwrap();
        assert_eq!(text.as_deref(), expected, "{file}");
    }

    /// The way the user closes it. Everything is written after that.
    pub fn close(self) {
        let mut window = VisualTestContext::from_window(self.window, self.cx);
        assert!(window.simulate_close(), "the window refused to close");
    }
}
