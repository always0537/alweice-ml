use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{Disableable, Selectable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, SharedString, TestSupportExt, Window, div};
use ml_ui::keys::{Command, Keys, key_text};
use ml_ui::statistics::{self, Summary};

use crate::board::{Action, Board, FilterResult, Stage};
use crate::statistics::{Kind, statistics};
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
        text: impl Into<SharedString>,
        action: Action,
        cx: &Context<Self>,
    ) -> Button {
        let board = self.board.clone();
        let text = text.into();
        Button::new(id)
            .small()
            .ghost()
            .icon(icon)
            .tooltip(text.clone())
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
            texts::close_filter()
        } else {
            texts::open_filter()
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

    /// Without plates there is nothing to count, but the images are still there.
    fn total_button(&self, cx: &Context<Self>) -> Button {
        let state = self.board.state.read(cx);
        let text = texts::image_total(state.image_count());
        let button = Button::new("attributes-total")
            .small()
            .ghost()
            .tooltip(texts::statistics())
            .accessibility_label(text.clone())
            .label(text);
        let Stage::Ready(sheet) = &state.stage else {
            return button.disabled(true);
        };
        let (sheet, elapsed) = (sheet.clone(), state.elapsed.clone());
        button.on_click(move |_, window, cx| {
            let plates = sheet.plates.clone();
            let content = move |summary: &Summary<Kind>, _: &App| statistics(summary, &plates);
            statistics::open(sheet.summary.clone(), elapsed.clone(), content, window, cx);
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
                texts::undo(),
                Action::Undo,
                cx,
            ))
            .child(self.button(
                "attributes-redo",
                IconName::Redo2,
                texts::redo(),
                Action::Redo,
                cx,
            ))
            .child(self.button(
                "attributes-clear",
                IconName::BrushCleaning,
                texts::clear(Some(&key_text(Keys::current(cx).key(Command::Clear)))),
                Action::Clear,
                cx,
            ))
            .child(self.filter_button(cx))
            .child(self.total_button(cx))
    }
}
