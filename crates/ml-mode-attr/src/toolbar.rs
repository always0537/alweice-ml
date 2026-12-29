use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{Disableable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Window, div};

use crate::board::{Action, Board};
use crate::texts;

/// The buttons do the same as the keys.
pub struct Toolbar {
    board: Board,
}

impl Toolbar {
    pub fn new(board: Board, cx: &mut Context<Self>) -> Self {
        cx.observe(&board.state, |_, _, cx| cx.notify()).detach();
        // Nothing can be edited until the picture is ready.
        cx.observe(&board.canvas, |_, _, cx| cx.notify()).detach();
        Self { board }
    }

    fn button(
        &self,
        id: &'static str,
        icon: IconName,
        text: &'static str,
        action: Action,
        cx: &Context<Self>,
    ) -> Button {
        let board = self.board.clone();
        Button::new(id)
            .small()
            .ghost()
            .icon(icon)
            .tooltip(text)
            .accessibility_label(text)
            .disabled(!self.board.has_effect(action, cx))
            .on_click(move |_, _, cx| {
                board.act(action, cx);
            })
    }
}

impl Render for Toolbar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(self.button(
                "attributes-undo",
                IconName::Undo2,
                texts::UNDO,
                Action::Undo,
                cx,
            ))
            .child(self.button(
                "attributes-redo",
                IconName::Redo2,
                texts::REDO,
                Action::Redo,
                cx,
            ))
            .child(self.button(
                "attributes-clear",
                IconName::BrushCleaning,
                texts::CLEAR,
                Action::Clear,
                cx,
            ))
    }
}
