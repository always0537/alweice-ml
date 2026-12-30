use std::fs::{self, File, OpenOptions};
use std::io::Cursor;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use gpui_kit::base::Root;
use gpui_kit::prelude::*;
use gpui_kit::test::{TestEventExt, TestWindowExt};
use gpui_kit::{
    AnyWindowHandle, App, Bounds, ElementId, InputEvent, KeyDownEvent, Keystroke, MouseButton,
    Pixels, TestAppContext, VisualTestContext, Window, px, size,
};
use image::{ImageFormat, Rgb, RgbImage};
use ml_files::{AppState, folder_key, load_state, save_state};
use ml_session::ModeId;
use ml_ui::{Files, Language, MainView, set_language};
use tempfile::TempDir;

pub use crate::fake_mode::{ALWAYS, MODE_FILE, NEEDS_FILE};
use crate::fake_mode::{Lines, Log, modes};
use crate::fake_updates::FakeUpdates;

pub fn hold(file: &Path) -> File {
    const FILE_SHARE_READ: u32 = 1;
    OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(file)
        .unwrap()
}

pub fn text(file: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(file).ok()
}

pub fn lines(text: &str) -> Option<Lines> {
    Some(text.lines().map(str::to_string).collect())
}

pub fn places(folder: &Path, name: &str) -> (bool, bool) {
    let deleted = folder.join(".deleted");
    (folder.join(name).exists(), deleted.join(name).exists())
}

pub const STAYED: (bool, bool) = (true, false);
pub const MOVED: (bool, bool) = (false, true);

pub fn bmp(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    RgbImage::from_pixel(width, height, Rgb([200, 100, 50]))
        .write_to(&mut bytes, ImageFormat::Bmp)
        .unwrap();
    bytes.into_inner()
}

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

    pub fn state_file(&self) -> PathBuf {
        self.path("state.json")
    }

    fn files(&self) -> Files {
        Files {
            state: self.state_file(),
            settings: self.settings_file(),
            licenses: self.licenses_file(),
        }
    }

    pub fn settings_file(&self) -> PathBuf {
        self.path("settings.json")
    }

    pub fn licenses_file(&self) -> PathBuf {
        self.path("licenses.txt")
    }

    pub fn state(&self) -> AppState {
        load_state(&self.state_file()).unwrap()
    }

    pub fn image_folder(&self, name: &str, count: usize) -> PathBuf {
        let root = self.path(name);
        fs::create_dir(&root).unwrap();
        let bytes = bmp(40, 20);
        for index in 0..count {
            fs::write(root.join(format!("{index:03}.bmp")), &bytes).unwrap();
        }
        root
    }

    pub fn known_folder(&self, name: &str, count: usize) -> PathBuf {
        let root = self.image_folder(name, count);
        self.remember_mode(&root, ALWAYS);
        root
    }

    pub fn labeled_folder(&self, name: &str, count: usize) -> PathBuf {
        let root = self.known_folder(name, count);
        for index in 0..count {
            fs::write(root.join(format!("{index:03}.txt")), own_label(index)).unwrap();
        }
        root
    }

    pub fn fill_trash(&self, root: &Path, names: &[&str]) {
        let trash = root.join(".deleted");
        fs::create_dir_all(&trash).unwrap();
        for name in names {
            fs::write(trash.join(format!("{name}.bmp")), bmp(40, 20)).unwrap();
            fs::write(trash.join(format!("{name}.txt")), format!("always {name}")).unwrap();
        }
    }

    pub fn remember_mode(&self, root: &Path, mode: ModeId) {
        let mut state = self.state();
        state.modes.insert(folder_key(root), mode.to_string());
        save_state(&self.state_file(), &state).unwrap();
    }
}

pub fn own_label(index: usize) -> String {
    format!("always {index}")
}

pub struct Screen<'a> {
    pub cx: &'a mut TestAppContext,
    window: AnyWindowHandle,
    pub log: Log,
}

impl<'a> Screen<'a> {
    pub fn start(place: &Place, cx: &'a mut TestAppContext) -> Self {
        let screen = Self::start_without_waiting(place, cx);
        screen.cx.run_until_parked();
        screen
    }

    pub fn start_with(
        updates: Arc<FakeUpdates>,
        place: &Place,
        cx: &'a mut TestAppContext,
    ) -> Self {
        let screen = Self::open_window(updates, place, cx);
        screen.cx.run_until_parked();
        screen
    }

    pub fn start_without_waiting(place: &Place, cx: &'a mut TestAppContext) -> Self {
        Self::open_window(Arc::default(), place, cx)
    }

    fn open_window(updates: Arc<FakeUpdates>, place: &Place, cx: &'a mut TestAppContext) -> Self {
        // The thread that writes files wakes the window, at the latest when it ends.
        cx.executor().allow_parking();
        cx.update(gpui_kit::init);
        cx.update(|cx| cx.set_reduce_motion(true));
        let files = place.files();
        let log = Log::default();
        let window = cx.open_window(size(px(1200.0), px(800.0)), |window, cx| {
            let view = cx.new(|cx| MainView::new(modes(&log), files, updates, window, cx));
            log.watch(&view);
            Root::new(view, window, cx)
        });
        Self {
            cx,
            window: window.into(),
            log,
        }
    }

    pub fn wait_until(&mut self, condition: impl Fn(&mut Self) -> bool) {
        self.cx.run_until_parked();
        while !condition(self) {
            thread::yield_now();
            self.cx.run_until_parked();
        }
    }

    pub fn set_language(&mut self, language: Language) {
        self.cx.update(|cx| set_language(language, cx));
        self.cx.run_until_parked();
    }

    pub fn close_notice(&mut self, id: &'static str) {
        self.let_animations_end();
        let center = self.bounds(id).center();
        self.frame(|window, cx| {
            window.pointer_down(center, MouseButton::Middle, cx);
            window.pointer_up(center, MouseButton::Middle, cx);
        });
        self.let_animations_end();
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
        self.press_without_waiting(key);
        self.cx.run_until_parked();
    }

    pub fn press_without_waiting(&mut self, key: &str) {
        self.frame(|window, cx| window.press(key, cx));
    }

    pub fn click(&mut self, id: impl Into<ElementId>) {
        self.click_without_waiting(id);
        self.cx.run_until_parked();
    }

    pub fn click_without_waiting(&mut self, id: impl Into<ElementId>) {
        self.frame(|window, cx| window.click(id, cx));
    }

    pub fn choose(&mut self, folder: &Path) {
        self.press("ctrl-o");
        let folder = folder.to_path_buf();
        self.cx
            .simulate_path_prompt_response(|_| Some(vec![folder]));
        while !self.shows("scan") {
            assert!(self.cx.executor().tick(), "the scan did not start");
        }
    }

    pub fn open(&mut self, folder: &Path) {
        self.choose(folder);
        self.cx.run_until_parked();
    }

    pub fn list_only(&mut self, matches: Option<&[usize]>) {
        self.list_only_without_waiting(matches);
        self.cx.run_until_parked();
    }

    pub fn list_only_without_waiting(&mut self, matches: Option<&[usize]>) {
        let matches = matches.map(<[usize]>::to_vec);
        let seat = self.log.seat();
        seat.update(self.cx, |seat, cx| seat.list_only(matches, cx));
    }

    pub fn labels(&mut self) -> Vec<Option<Lines>> {
        let log = self.log.clone();
        self.cx.read(|cx| log.labels(cx))
    }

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

    pub fn listed(&mut self) -> Vec<String> {
        self.frame(|window, _| {
            let mut items: Vec<_> = (0..1000_usize)
                .filter_map(|index| window.try_find(("thumbnail", index)))
                .map(|item| (item.bounds().top(), item.label().unwrap().to_string()))
                .collect();
            items.sort_by(|a, b| a.partial_cmp(b).unwrap());
            items.into_iter().map(|(_, name)| name).collect()
        })
    }

    pub fn is_disabled(&mut self, id: impl Into<ElementId>) -> bool {
        self.frame(|window, _| window.find(id).disabled()) == Some(true)
    }

    pub fn shows(&mut self, id: impl Into<ElementId>) -> bool {
        self.frame(|window, _| window.try_find(id).is_some())
    }

    pub fn label(&mut self, id: impl Into<ElementId>) -> Option<String> {
        self.frame(|window, _| Some(window.try_find(id)?.label()?.to_string()))
    }

    #[track_caller]
    pub fn assert_label(&mut self, id: impl Into<ElementId>, expected: &str) {
        assert_eq!(self.label(id).as_deref(), Some(expected));
    }

    pub fn bounds(&mut self, id: impl Into<ElementId>) -> Bounds<Pixels> {
        self.frame(|window, _| window.find(id).bounds())
    }

    pub fn let_animations_end(&mut self) {
        for _ in 0..4 {
            self.frame(|_, _| ());
            self.cx.executor().advance_clock(Duration::from_secs(1));
            self.cx.run_until_parked();
        }
    }

    pub fn close(mut self) {
        assert!(self.try_to_close(), "the window refused to close");
    }

    pub fn try_to_close(&mut self) -> bool {
        VisualTestContext::from_window(self.window, self.cx).simulate_close()
    }

    pub fn is_gone(&self) -> bool {
        self.cx.windows().is_empty()
    }
}
