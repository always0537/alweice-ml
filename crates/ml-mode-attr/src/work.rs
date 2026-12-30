use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{AnyView, App, Keystroke, Window};
use ml_ui::keys::Keys;
use ml_ui::{Desk, ImageFile, Mark, Tool, Work};

use crate::board::{Board, Change};
use crate::filter_panel::FilterPanel;
use crate::keys::action;
use crate::panel::Panel;
use crate::toolbar::Toolbar;

/// The labeling of one folder with attributes.
pub struct AttrWork {
    board: Board,
    panel: AnyView,
    toolbar: Option<AnyView>,
    filter_panel: Option<AnyView>,
}

impl AttrWork {
    pub fn start(desk: Desk, cx: &mut App) -> Self {
        let read_only = desk.read_only;
        let board = Board::new(desk, cx);
        let panel = cx.new(|cx| Panel::new(board.clone(), read_only, cx));
        let toolbar = (!read_only).then(|| {
            let board = board.clone();
            cx.new(|cx| Toolbar::new(board, cx)).into()
        });
        let filter_panel = (!read_only).then(|| {
            let board = board.clone();
            cx.new(|cx| FilterPanel::new(board, cx)).into()
        });
        Self {
            board,
            panel: panel.into(),
            toolbar,
            filter_panel,
        }
    }
}

impl AttrWork {
    fn change(&self, change: Change, cx: &mut App) {
        self.board
            .state
            .update(cx, |state, cx| state.change(change, cx));
    }
}

impl Work for AttrWork {
    fn show(&self, index: usize, _: &mut Window, cx: &mut App) {
        self.board
            .state
            .update(cx, |state, cx| state.show(index, cx));
    }

    fn see(&self, visible: &[usize], cx: &mut App) {
        self.board
            .state
            .update(cx, |state, cx| state.see(visible, cx));
    }

    fn removed(&self, index: usize, cx: &mut App) {
        self.change(Change::Removed(index), cx);
    }

    fn returned(&self, index: usize, cx: &mut App) {
        self.change(Change::Returned(index), cx);
    }

    fn added(&self, images: Arc<[ImageFile]>, cx: &mut App) {
        self.change(Change::Added(images), cx);
    }

    fn right_panel(&self) -> AnyView {
        self.panel.clone()
    }

    fn toolbar(&self) -> Option<AnyView> {
        self.toolbar.clone()
    }

    fn filter_panel(&self) -> Option<AnyView> {
        self.filter_panel.clone()
    }

    fn tool(&self) -> Option<Rc<dyn Tool>> {
        None
    }

    fn mark(&self, _: usize, _: &App) -> Mark {
        Mark::default()
    }

    fn key(&self, key: &Keystroke, _: &mut Window, cx: &mut App) -> bool {
        action(key, Keys::current(cx)).is_some_and(|action| self.board.act(action, cx))
    }

    fn toggle_filter(&self, cx: &mut App) -> bool {
        let has_panel = self.filter_panel.is_some();
        if has_panel {
            self.board.toggle_filter(cx);
        }
        has_panel
    }
}
