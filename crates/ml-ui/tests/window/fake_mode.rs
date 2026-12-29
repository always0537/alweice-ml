//! A mode for tests. It writes down what the main window asks of it.

use std::ops::Range;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyView, App, Context, CursorStyle, Entity, Keystroke, Modifiers, TestSupportExt, WeakEntity,
    Window, div,
};
use ml_session::{Fit, Mode, ModeId};
use ml_ui::view::Point;
use ml_ui::{Canvas, Desk, MainView, Mark, ModeView, Place, Tool, Work};

pub const NEEDS_FILE: ModeId = "needs-file";
pub const ALWAYS: ModeId = "always";
/// The file a folder needs for the first mode.
pub const MODE_FILE: &str = "mode.txt";

/// What the fake modes of a window share with the test.
#[derive(Clone, Default)]
pub struct Log {
    lines: Arc<Mutex<Vec<String>>>,
    keys: Arc<Mutex<Vec<String>>>,
    takes_i: Arc<AtomicBool>,
    main_view: Arc<Mutex<Option<WeakEntity<MainView>>>>,
}

impl Log {
    /// What was called since the last time.
    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.lines.lock().unwrap())
    }

    /// The keys a work was asked about since the last time.
    pub fn take_keys(&self) -> Vec<String> {
        std::mem::take(&mut *self.keys.lock().unwrap())
    }

    /// Whether the works handle `i`, which is also a key of the main window.
    pub fn set_takes_i(&self, takes_i: bool) {
        self.takes_i.store(takes_i, Ordering::Relaxed);
    }

    pub fn watch(&self, main_view: &Entity<MainView>) {
        *self.main_view.lock().unwrap() = Some(main_view.downgrade());
    }

    /// Reading a view panics when it is being updated.
    fn write(&self, line: String, canvas: &Entity<Canvas>, cx: &mut App) {
        self.check(canvas, cx);
        self.lines.lock().unwrap().push(line);
    }

    fn check(&self, canvas: &Entity<Canvas>, cx: &mut App) {
        canvas.read(cx).image_size();
        cx.notify(canvas.entity_id());
        if let Some(main_view) = &*self.main_view.lock().unwrap() {
            main_view.upgrade().unwrap().read(cx);
        }
    }
}

struct FakeMode {
    id: ModeId,
    name: &'static str,
    needs: Option<&'static str>,
    log: Log,
}

/// The first mode needs `MODE_FILE`; the second fits every folder.
pub fn modes(log: &Log) -> Vec<Arc<dyn ModeView>> {
    vec![
        Arc::new(FakeMode {
            id: NEEDS_FILE,
            name: "Needs a file",
            needs: Some(MODE_FILE),
            log: log.clone(),
        }),
        Arc::new(FakeMode {
            id: ALWAYS,
            name: "Always",
            needs: None,
            log: log.clone(),
        }),
    ]
}

impl Mode for FakeMode {
    fn id(&self) -> ModeId {
        self.id
    }

    fn name(&self) -> &str {
        self.name
    }

    fn description(&self) -> &str {
        "a mode for tests"
    }

    fn fit(&self, root_file: &dyn Fn(&str) -> Option<String>) -> Fit {
        match self.needs {
            None => Fit::Fits("fits every folder".to_string()),
            Some(file) if root_file(file).is_some() => Fit::Fits(format!("has {file}")),
            Some(file) => Fit::Missing(format!("no {file}")),
        }
    }

    /// The labels of a fake mode start with its id.
    fn label_fits(&self, text: &str) -> bool {
        text.starts_with(self.id)
    }
}

impl ModeView for FakeMode {
    fn start(&self, desk: Desk, _: &mut Window, cx: &mut App) -> Rc<dyn Work> {
        let folder = desk.root.file_name().unwrap().to_string_lossy();
        let read_only = if desk.read_only { " read-only" } else { "" };
        let work = FakeWork {
            name: format!("{} {folder}", self.id),
            log: self.log.clone(),
            canvas: desk.canvas,
            panel: cx.new(|_| Panel(self.id)).into(),
            toolbar: cx.new(|_| Toolbar(self.id)).into(),
        };
        work.write(format!("start {}{read_only}", work.name), cx);
        Rc::new(work)
    }
}

struct FakeWork {
    /// The mode and the folder.
    name: String,
    log: Log,
    canvas: Entity<Canvas>,
    panel: AnyView,
    toolbar: AnyView,
}

impl FakeWork {
    fn write(&self, line: String, cx: &mut App) {
        self.log.write(line, &self.canvas, cx);
    }
}

impl Work for FakeWork {
    fn show(&self, index: usize, _: &mut Window, cx: &mut App) {
        self.write(format!("show {index}"), cx);
    }

    fn see(&self, _: Range<usize>, _: &mut App) {}

    fn right_panel(&self) -> AnyView {
        self.panel.clone()
    }

    fn toolbar(&self) -> Option<AnyView> {
        Some(self.toolbar.clone())
    }

    fn tool(&self) -> Option<Rc<dyn Tool>> {
        Some(Rc::new(FakeTool {
            work: self.name.clone(),
            log: self.log.clone(),
            canvas: self.canvas.clone(),
        }))
    }

    fn mark(&self, _: usize, _: &App) -> Mark {
        Mark::default()
    }

    fn key(&self, key: &Keystroke, _: &mut Window, cx: &mut App) -> bool {
        self.log.check(&self.canvas, cx);
        self.log
            .keys
            .lock()
            .unwrap()
            .push(key.unparse(cx.platform_info().os));
        match key.key.as_str() {
            "x" => true,
            "i" => self.log.takes_i.load(Ordering::Relaxed),
            _ => false,
        }
    }
}

struct Panel(ModeId);

impl Render for Panel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("fake-panel")
            .aria_label(self.0)
            .child(self.0)
            .test_support()
    }
}

struct Toolbar(ModeId);

impl Render for Toolbar {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("fake-toolbar")
            .aria_label(self.0)
            .child(self.0)
            .test_support()
    }
}

/// Only tells of the left button. The tests of the canvas look at the rest.
struct FakeTool {
    work: String,
    log: Log,
    canvas: Entity<Canvas>,
}

impl Tool for FakeTool {
    fn draw(&self, _: &Place, _: &mut Window, _: &mut App) {}

    fn mouse_down(&self, _: Point, _: Modifiers, _: &Place, _: &mut Window, cx: &mut App) {
        let line = format!("mouse_down {}", self.work);
        self.log.write(line, &self.canvas, cx);
    }

    fn mouse_move(&self, _: Point, _: Modifiers, _: &Place, _: &mut Window, _: &mut App) {}

    fn mouse_up(&self, _: Point, _: &Place, _: &mut Window, _: &mut App) {}

    fn right_down(&self, _: &mut App) -> bool {
        false
    }

    fn right_click(&self, _: Point, _: &Place, _: &mut Window, _: &mut App) {}

    fn cancel(&self, _: &mut App) {}

    fn mouse_left(&self, _: &mut App) {}

    fn cursor(&self, _: Point, _: Modifiers, _: &Place, _: &App) -> CursorStyle {
        CursorStyle::Crosshair
    }
}
