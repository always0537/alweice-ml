use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::WindowExt;
use gpui_kit::prelude::*;
use gpui_kit::{AnyView, App, Keystroke, Window};
use ml_files::ImageFile;
use ml_label::BoxLabels;
use ml_session::{Format, LabelSet, Parsed};
use ml_ui::{Desk, Labels, Mark, Tool, Work};

use crate::board::{Board, State};
use crate::gesture::{Action, CharacterKeys};
use crate::keys::keystroke;
use crate::marks::mark;
use crate::panel::Panel;
use crate::picker::ClassesNotice;
use crate::tool::BoxTool;
use crate::toolbar::Toolbar;

/// What typing a letter or a digit does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Characters {
    /// Nothing more than the other keys.
    None,
    /// It chooses the class with that name, until the user pauses it.
    Shortcuts,
}

/// The labeling of one folder with boxes.
pub struct BoxWork {
    board: Board,
    read_only: bool,
    /// The thumbnails on the screen.
    visible: RefCell<Vec<usize>>,
    panel: AnyView,
    toolbar: Option<AnyView>,
}

impl BoxWork {
    pub fn start(
        desk: Desk,
        characters: Characters,
        window: &mut Window,
        cx: &mut App,
    ) -> Rc<dyn Work> {
        // It was about the classes of another folder, or they are read again now.
        window.remove_notification::<ClassesNotice>(cx);
        let character_keys = match characters {
            Characters::None => CharacterKeys::None,
            Characters::Shortcuts => CharacterKeys::On,
        };
        let state = cx.new(|cx| State::new(desk.root, desk.saver.clone(), character_keys, cx));
        let mut set = LabelSet::new(desk.images, desk.saver, format(), desk.read_only);
        for index in desk.removed {
            set.remove(index);
        }
        let labels = cx.new(|cx| Labels::new(set, cx));
        let canvas = desk.canvas.entity_id();
        cx.observe(&state, move |_, cx| cx.notify(canvas)).detach();
        let marks_changed = desk.marks_changed;
        cx.observe(&labels, move |_, cx| {
            cx.notify(canvas);
            marks_changed(cx);
        })
        .detach();
        let board = Board::new(&desk.canvas, labels, state);
        let panel = cx.new(|cx| Panel::new(board.clone(), &desk.canvas, desk.read_only, cx));
        let (list_only, elapsed) = (desk.list_only, desk.elapsed);
        let toolbar = (!desk.read_only).then(|| {
            let board = board.clone();
            cx.new(|cx| Toolbar::new(board, list_only, elapsed, window, cx))
                .into()
        });
        Rc::new(Self {
            board,
            read_only: desk.read_only,
            visible: RefCell::default(),
            panel: panel.into(),
            toolbar,
        })
    }

    fn change_set(&self, cx: &mut App, change: impl FnOnce(&mut LabelSet<BoxLabels>)) {
        self.board
            .labels
            .update(cx, |labels, cx| labels.change(cx, change));
    }

    /// What the key does now. `None` leaves it to the main window.
    fn action(&self, key: &Keystroke, cx: &App) -> Option<Action> {
        if self.read_only || !self.board.has_picture(cx) {
            return None;
        }
        self.board.state.read(cx).action(key, cx)
    }

    fn read_first(&self, cx: &mut App) {
        let current = self.board.state.read(cx).index;
        let visible = self.visible.borrow().clone();
        self.board
            .labels
            .update(cx, |labels, _| labels.first(current, visible));
    }
}

fn format() -> Format<BoxLabels> {
    Format {
        parse: Arc::new(|text| {
            let content = BoxLabels::parse(text);
            Parsed {
                fits: !content.boxes.is_empty() || content.kept.is_empty(),
                content,
            }
        }),
        to_text: BoxLabels::to_text,
    }
}

impl Work for BoxWork {
    fn show(&self, index: usize, _: &mut Window, cx: &mut App) {
        self.board.state.update(cx, |state, cx| {
            state.index = index;
            state.gesture.another_image();
            cx.notify();
        });
        self.read_first(cx);
    }

    fn see(&self, visible: &[usize], cx: &mut App) {
        self.visible.replace(visible.to_vec());
        self.read_first(cx);
    }

    fn removed(&self, index: usize, cx: &mut App) {
        self.change_set(cx, |set| set.remove(index));
    }

    fn returned(&self, index: usize, cx: &mut App) {
        self.change_set(cx, |set| set.put_back(index));
    }

    fn added(&self, images: Arc<[ImageFile]>, cx: &mut App) {
        self.change_set(cx, |set| set.add(images));
    }

    fn right_panel(&self) -> AnyView {
        self.panel.clone()
    }

    fn toolbar(&self) -> Option<AnyView> {
        self.toolbar.clone()
    }

    fn tool(&self) -> Option<Rc<dyn Tool>> {
        (!self.read_only).then(|| Rc::new(BoxTool(self.board.clone())) as Rc<dyn Tool>)
    }

    fn mark(&self, index: usize, cx: &App) -> Mark {
        mark(self.board.labels.read(cx).set().get(index))
    }

    fn key(&self, key: &Keystroke, _: &mut Window, cx: &mut App) -> bool {
        self.action(key, cx)
            .is_some_and(|action| self.board.act(action, cx))
    }

    fn takes_key(&self, key: &str, cx: &App) -> bool {
        self.action(&keystroke(key), cx).is_some()
    }
}
