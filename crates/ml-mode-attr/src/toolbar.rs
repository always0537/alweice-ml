use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{Disableable, Selectable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{Context, TestSupportExt, Window, div};

use crate::board::{Action, Board, FilterResult};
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

    /// Looks pressed while there is a condition, also when the panel is closed.
    fn filter_button(&self, cx: &Context<Self>) -> Button {
        let state = self.board.state.read(cx);
        let text = if state.is_filter_open {
            texts::CLOSE_FILTER
        } else {
            texts::OPEN_FILTER
        };
        let result = match state.filter_result(cx) {
            FilterResult::Off => None,
            FilterResult::Reading(..) => Some("…".to_string()),
            FilterResult::Found(count) => Some(count.to_string()),
        };
        let board = self.board.clone();
        Button::new("attributes-filter-toggle")
            .small()
            .ghost()
            .icon(IconName::Funnel)
            .tooltip(text)
            .accessibility_label(text)
            .selected(result.is_some())
            .toggled(result.is_some())
            .children(result.map(|result| {
                div()
                    .id("attributes-filter-result")
                    .aria_label(result.clone())
                    .child(result)
                    .test_support()
            }))
            .on_click(move |_, _, cx| board.toggle_filter(cx))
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
            .child(self.filter_button(cx))
    }
}
