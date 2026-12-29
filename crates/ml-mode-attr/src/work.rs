use std::ops::Range;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{AnyView, App, Keystroke, Window};
use ml_ui::{Desk, Mark, Tool, Work};

use crate::board::Board;
use crate::panel::Panel;

/// The labeling of one folder with attributes.
pub struct AttrWork {
    board: Board,
    panel: AnyView,
}

impl AttrWork {
    pub fn start(desk: Desk, cx: &mut App) -> Self {
        let read_only = desk.read_only;
        let board = Board::new(desk, cx);
        let panel = cx.new(|cx| Panel::new(board.clone(), read_only, cx));
        Self {
            board,
            panel: panel.into(),
        }
    }
}

impl Work for AttrWork {
    fn show(&self, index: usize, _: &mut Window, cx: &mut App) {
        self.board
            .state
            .update(cx, |state, cx| state.show(index, cx));
    }

    fn see(&self, visible: Range<usize>, cx: &mut App) {
        self.board
            .state
            .update(cx, |state, cx| state.see(visible, cx));
    }

    fn right_panel(&self) -> AnyView {
        self.panel.clone()
    }

    fn toolbar(&self) -> Option<AnyView> {
        None
    }

    fn tool(&self) -> Option<Rc<dyn Tool>> {
        None
    }

    fn mark(&self, _: usize, _: &App) -> Mark {
        Mark::default()
    }

    fn key(&self, _: &Keystroke, _: &mut Window, _: &mut App) -> bool {
        false
    }
}
