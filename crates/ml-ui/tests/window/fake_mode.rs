//! A mode for tests. It writes down what the main window asks of it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyView, App, Context, CursorStyle, Entity, Hsla, Keystroke, Modifiers, TestSupportExt,
    WeakEntity, Window, div,
};
use ml_session::{Fit, Format, Label, LabelSet, Mode, ModeId, Parsed, Saver};
use ml_ui::keys::Command;
use ml_ui::view::Point;
use ml_ui::{
    Badge, Canvas, Desk, ImageFile, Labels, MainView, Mark, MarkBox, ModeView, Place, Tool, Work,
};

pub const NEEDS_FILE: ModeId = "needs-file";
pub const ALWAYS: ModeId = "always";
/// The file a folder needs for the first mode.
pub const MODE_FILE: &str = "mode.txt";

pub const MARK_BOX: MarkBox = MarkBox {
    left: 0.25,
    top: 0.5,
    width: 0.5,
    height: 0.25,
    color: Hsla {
        h: 0.0,
        s: 1.0,
        l: 0.5,
        a: 1.0,
    },
};

/// A label of a fake mode: one text per line.
pub type Lines = Vec<String>;

/// What the fake modes of a window share with the test.
#[derive(Clone, Default)]
pub struct Log {
    lines: Arc<Mutex<Vec<String>>>,
    keys: Arc<Mutex<Vec<String>>>,
    seen: Arc<Mutex<Vec<Vec<usize>>>>,
    takes_i: Arc<AtomicBool>,
    cancels: Arc<AtomicUsize>,
    /// Of all works, also of those that are gone.
    seats: Arc<Mutex<Vec<WeakEntity<Seat>>>>,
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

    /// The visible thumbnails a work was told of since the last time.
    pub fn take_seen(&self) -> Vec<Vec<usize>> {
        std::mem::take(&mut *self.seen.lock().unwrap())
    }

    /// How many times a tool had to drop what it was doing.
    pub fn cancels(&self) -> usize {
        self.cancels.load(Ordering::Relaxed)
    }

    /// Whether the works handle `i`, which is also a key of the main window.
    pub fn set_takes_i(&self, takes_i: bool) {
        self.takes_i.store(takes_i, Ordering::Relaxed);
    }

    /// The label of each image, as far as they were read.
    pub fn labels(&self, cx: &App) -> Vec<Option<Lines>> {
        self.seat().read(cx).labels(cx)
    }

    /// The work that started last of those that are still there.
    pub fn seat(&self) -> Entity<Seat> {
        let seats = self.seats.lock().unwrap();
        seats.iter().rev().find_map(WeakEntity::upgrade).unwrap()
    }

    pub fn watch(&self, main_view: &Entity<MainView>) {
        *self.main_view.lock().unwrap() = Some(main_view.downgrade());
    }

    pub fn main_view(&self) -> Entity<MainView> {
        let main_view = self.main_view.lock().unwrap().clone().unwrap();
        main_view.upgrade().unwrap()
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

/// What a work got from the main window, for the test to use.
pub struct Seat {
    labels: Entity<Labels<Lines>>,
    #[allow(clippy::type_complexity)]
    list_only: Rc<dyn Fn(Option<Vec<usize>>, &mut App)>,
    elapsed: Rc<dyn Fn(&App) -> Duration>,
    pub saver: Saver,
}

impl Seat {
    pub fn labels(&self, cx: &App) -> Vec<Option<Lines>> {
        let set = self.labels.read(cx).set();
        (0..set.count())
            .map(|index| match set.get(index) {
                Label::Ready(lines) => Some(lines.clone()),
                _ => None,
            })
            .collect()
    }

    /// In the middle of an update, like a work that hears that a label changed.
    pub fn list_only(&self, matches: Option<Vec<usize>>, cx: &mut App) {
        (self.list_only)(matches, cx);
    }

    pub fn elapsed(&self, cx: &App) -> Duration {
        (self.elapsed)(cx)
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
    fn commands(&self) -> &'static [Command] {
        &Command::ALL
    }

    fn fixed_keys(&self) -> &'static [&'static str] {
        &[]
    }

    fn start(&self, desk: Desk, _: &mut Window, cx: &mut App) -> Rc<dyn Work> {
        let folder = desk.root.file_name().unwrap().to_string_lossy();
        let read_only = if desk.read_only { " read-only" } else { "" };
        let removed = match &desk.removed[..] {
            [] => String::new(),
            removed => format!(" without {removed:?}"),
        };
        let mut set = LabelSet::new(desk.images, desk.saver.clone(), format(), desk.read_only);
        for index in desk.removed {
            set.remove(index);
        }
        let labels = cx.new(|cx| Labels::new(set, cx));
        let seat = cx.new(|_| Seat {
            labels: labels.clone(),
            list_only: desk.list_only,
            elapsed: desk.elapsed,
            saver: desk.saver,
        });
        self.log.seats.lock().unwrap().push(seat.downgrade());
        let marks_changed = desk.marks_changed;
        cx.observe(&labels, move |_, cx| marks_changed(cx)).detach();
        let work = FakeWork {
            labels,
            _seat: seat,
            current: Cell::new(0),
            visible: RefCell::default(),
            name: format!("{} {folder}", self.id),
            log: self.log.clone(),
            canvas: desk.canvas,
            panel: cx.new(|_| Panel(self.id)).into(),
            toolbar: cx.new(|_| Toolbar(self.id)).into(),
        };
        work.write(format!("start {}{read_only}{removed}", work.name), cx);
        Rc::new(work)
    }
}

fn format() -> Format<Lines> {
    Format {
        parse: Arc::new(|text| Parsed {
            content: text.lines().map(str::to_string).collect(),
            fits: true,
        }),
        to_text: |lines| (!lines.is_empty()).then(|| lines.join("\n")),
    }
}

struct FakeWork {
    labels: Entity<Labels<Lines>>,
    _seat: Entity<Seat>,
    current: Cell<usize>,
    visible: RefCell<Vec<usize>>,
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

    fn change_set(&self, cx: &mut App, change: impl FnOnce(&mut LabelSet<Lines>)) {
        self.labels
            .update(cx, |labels, cx| labels.change(cx, change));
    }

    fn read_first(&self, cx: &mut App) {
        let (current, visible) = (self.current.get(), self.visible.borrow().clone());
        self.labels
            .update(cx, |labels, _| labels.first(current, visible));
    }

    /// Adds a line to the label of the current image.
    fn edit(&self, cx: &mut App) {
        let index = self.current.get();
        self.change_set(cx, |set| {
            if let Label::Ready(lines) = set.get(index) {
                let mut lines = lines.clone();
                lines.push("edited".to_string());
                set.edit(index, lines);
            }
        });
    }
}

impl Work for FakeWork {
    fn show(&self, index: usize, _: &mut Window, cx: &mut App) {
        self.write(format!("show {index}"), cx);
        self.current.set(index);
        self.read_first(cx);
    }

    fn see(&self, visible: &[usize], cx: &mut App) {
        self.log.check(&self.canvas, cx);
        self.log.seen.lock().unwrap().push(visible.to_vec());
        self.visible.replace(visible.to_vec());
        self.read_first(cx);
    }

    fn removed(&self, index: usize, cx: &mut App) {
        self.write(format!("removed {index}"), cx);
        self.change_set(cx, |set| set.remove(index));
    }

    fn returned(&self, index: usize, cx: &mut App) {
        self.write(format!("returned {index}"), cx);
        self.change_set(cx, |set| set.put_back(index));
    }

    fn added(&self, images: Arc<[ImageFile]>, cx: &mut App) {
        self.write(format!("added {}", images.len()), cx);
        self.change_set(cx, |set| set.add(images));
    }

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

    /// A box and a count for each line.
    fn mark(&self, index: usize, cx: &App) -> Mark {
        let Label::Ready(lines) = self.labels.read(cx).set().get(index) else {
            return Mark::default();
        };
        Mark {
            boxes: vec![MARK_BOX; lines.len()],
            badge: match lines.len() {
                0 => Badge::Empty,
                count => Badge::Count(count),
            },
        }
    }

    fn key(&self, key: &Keystroke, _: &mut Window, cx: &mut App) -> bool {
        self.log.check(&self.canvas, cx);
        self.log
            .keys
            .lock()
            .unwrap()
            .push(key.unparse(cx.platform_info().os));
        match key.key.as_str() {
            "x" => {
                self.edit(cx);
                true
            }
            "z" => {
                let index = self.current.get();
                self.change_set(cx, |set| {
                    set.undo(index);
                });
                true
            }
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

    fn cancel(&self, _: &mut App) {
        self.log.cancels.fetch_add(1, Ordering::Relaxed);
    }

    fn mouse_left(&self, _: &mut App) {}

    fn cursor(&self, _: Point, _: Modifiers, _: &Place, _: &App) -> CursorStyle {
        CursorStyle::Crosshair
    }
}
