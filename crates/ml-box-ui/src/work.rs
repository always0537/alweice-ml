use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::WindowExt;
use gpui_kit::prelude::*;
use gpui_kit::{AnyView, App, Keystroke, Window};
use ml_label::BoxLabels;
use ml_session::{Format, LabelSet, Parsed};
use ml_ui::{Desk, Labels, Mark, Tool, Work};

use crate::board::{Board, State};
use crate::gesture::CharacterKeys;
use crate::keys::action;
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
    visible: RefCell<Range<usize>>,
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
        let set = LabelSet::new(desk.images, desk.saver, format(), desk.read_only);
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
        let toolbar = (!desk.read_only).then(|| {
            let board = board.clone();
            cx.new(|cx| Toolbar::new(board, window, cx)).into()
        });
        Rc::new(Self {
            board,
            read_only: desk.read_only,
            visible: RefCell::new(0..0),
            panel: panel.into(),
            toolbar,
        })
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

    fn see(&self, visible: Range<usize>, cx: &mut App) {
        self.visible.replace(visible);
        self.read_first(cx);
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
        if self.read_only || !self.board.has_picture(cx) {
            return false;
        }
        let state = self.board.state.read(cx);
        let action = action(key, &state.classes, state.gesture.character_keys());
        action.is_some_and(|action| self.board.act(action, cx))
    }
}
