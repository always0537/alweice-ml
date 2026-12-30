//! The plates and their items, with the choices of the current image.

use gpui_kit::component::ActiveTheme;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, ScrollHandle, SharedString, Subscription, TestSupportExt, Window,
    div, px,
};
use ml_label::{Choices, ChoicesError, Plate};
use ml_session::{Label, ReadProblem};
use ml_ui::LockedPanel;

use crate::attributes::Attributes;
use crate::board::{Board, Sheet, Stage};
use crate::option::Choice;
use crate::texts;

pub struct Panel {
    board: Board,
    read_only: bool,
    scroll: ScrollHandle,
    _subscriptions: [Subscription; 2],
}

impl Panel {
    pub fn new(board: Board, read_only: bool, cx: &mut Context<Self>) -> Self {
        let subscriptions = [
            cx.observe(&board.state, |_, _, cx| cx.notify()),
            // Nothing can be edited until the picture is ready.
            cx.observe(&board.canvas, |_, _, cx| cx.notify()),
        ];
        Self {
            board,
            read_only,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    fn header(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let count = match &self.board.state.read(cx).stage {
            Stage::Ready(sheet) => Some(texts::plate_count(sheet.plates.len())),
            _ => None,
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap_2()
            .px_3()
            .py_2()
            .child(texts::attributes())
            .children(count.map(|count| {
                div()
                    .id("attributes-count")
                    .aria_label(count.clone())
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(count)
                    .test_support()
            }))
    }

    /// What there is to say besides the plates.
    fn messages(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let message = |id: &'static str, text: SharedString| {
            div()
                .id(id)
                .aria_label(text.clone())
                .flex_none()
                .px_3()
                .py_1()
                .text_color(cx.theme().muted_foreground)
                .child(text)
                .test_support()
                .into_any_element()
        };
        let state = self.board.state.read(cx);
        let about_label = match &state.stage {
            Stage::Reading(_) => Some(message("attributes-message", texts::reading().into())),
            Stage::Failed(problem) => Some(message("attributes-message", problem.text().into())),
            Stage::Ready(sheet) => match sheet.labels.read(cx).set().get(state.index) {
                // There is nothing to see of an image that was deleted.
                Label::Ready(_) | Label::Removed => None,
                Label::Foreign(attributes) => {
                    Some(self.foreign(attributes, state.index).into_any_element())
                }
                Label::Unreadable(problem) => {
                    let reason = match problem {
                        ReadProblem::NotText => texts::not_text(),
                        ReadProblem::Other => texts::unreadable(),
                    };
                    Some(LockedPanel::new(reason.into()).into_any_element())
                }
                Label::Unread => Some(message("attributes-message", texts::reading().into())),
            },
        };
        let read_only = self
            .read_only
            .then(|| message("attributes-read-only", texts::read_only().into()));
        about_label.into_iter().chain(read_only).collect()
    }

    fn foreign(&self, attributes: &Attributes, index: usize) -> LockedPanel {
        let reason = match attributes.problem {
            Some(ChoicesError::Length { expected, found }) => texts::wrong_length(expected, found),
            _ => texts::other_characters().to_string(),
        };
        let panel = LockedPanel::new(reason.into());
        if self.read_only {
            return panel;
        }
        let board = self.board.clone();
        panel.on_start_over(move |_, cx| board.start_over(index, cx))
    }

    /// Always has every item, because the list would lose its place when it gets
    /// shorter.
    fn plates(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let state = self.board.state.read(cx);
        let Stage::Ready(Sheet { plates, labels, .. }) = &state.stage else {
            return None;
        };
        let nothing = Choices::default();
        let choices = match labels.read(cx).set().get(state.index) {
            Label::Ready(attributes) => &attributes.choices,
            _ => &nothing,
        };
        let can_edit = self.board.can_edit(cx);
        let mut first_number = 0;
        let blocks: Vec<_> = plates
            .iter()
            .enumerate()
            .map(|(index, plate)| {
                let items = plate.items.iter().enumerate().map(|(item, text)| {
                    let choice = Choice {
                        number: first_number + item,
                        text: text.into(),
                        is_chosen: choices.is_chosen(plates, index, item),
                        can_edit,
                    };
                    let button = if plate.color {
                        choice.color_button(cx)
                    } else {
                        choice.text_button()
                    };
                    let board = self.board.clone();
                    button.on_click(move |_, _, cx| board.toggle(index, item, cx))
                });
                let items = div()
                    .flex()
                    .flex_wrap()
                    .gap(px(if plate.color { 4.0 } else { 6.0 }))
                    .children(items);
                first_number += plate.items.len();
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .when(index > 0, |this| {
                        this.border_t_1().border_color(cx.theme().border)
                    })
                    .child(plate_title(index, plate, cx))
                    .child(items)
            })
            .collect();
        let list = div()
            .id("attributes-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .children(blocks)
            .test_support();
        Some(list)
    }
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("attr-panel")
            .aria_label(texts::attributes())
            .size_full()
            .flex()
            .flex_col()
            .text_sm()
            .child(self.header(cx))
            // Outside of the list, so that the list keeps its place.
            .children(self.messages(cx))
            .children(self.plates(cx))
            .test_support()
    }
}

fn plate_title(index: usize, plate: &Plate, cx: &App) -> impl IntoElement + use<> {
    let kind = if plate.multiple {
        texts::MULTIPLE
    } else {
        texts::SINGLE
    };
    div()
        .id(("attribute-plate", index))
        .aria_label(format!("{} {kind}", plate.name))
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(div().min_w_0().truncate().child(plate.name.clone()))
        .child(
            div()
                .flex_none()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(kind),
        )
        .test_support()
}
