//! The panel where the user sets the conditions of the filter.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Selectable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, ElementId, Pixels, ScrollHandle, SharedString, TestSupportExt, Window, div, px,
};
use ml_label::Plate;

use crate::board::{Board, FilterResult, Sheet, Stage};
use crate::filter::{Status, Want};
use crate::option::swatch;
use crate::texts;

const WIDTH: Pixels = px(288.0);
const SWATCH: Pixels = px(16.0);

pub struct FilterPanel {
    board: Board,
    scroll: ScrollHandle,
}

impl FilterPanel {
    pub fn new(board: Board, cx: &mut Context<Self>) -> Self {
        cx.observe(&board.state, |_, _, cx| cx.notify()).detach();
        Self {
            board,
            scroll: ScrollHandle::new(),
        }
    }

    fn header(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let state = self.board.state.read(cx);
        let result = match state.filter_result(cx) {
            FilterResult::Off => None,
            FilterResult::Reading(read, all) => Some(texts::reading_labels(read, all)),
            FilterResult::Found(count) => Some(texts::found(count)),
        };
        let board = self.board.clone();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .child(Icon::new(IconName::Funnel).small())
            .child(div().flex_1().child(texts::filter()))
            .children(result.map(|result| {
                div()
                    .id("attributes-filter-count")
                    .aria_label(result.clone())
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(result)
                    .test_support()
            }))
            .child(
                Button::new("attributes-filter-clear")
                    .xsmall()
                    .ghost()
                    .icon(IconName::RotateCcw)
                    .tooltip(texts::clear_filter())
                    .accessibility_label(texts::clear_filter())
                    .on_click(move |_, _, cx| {
                        board.change_filter(cx, |conditions, _| *conditions = Default::default());
                    }),
            )
    }

    fn status(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let state = self.board.state.read(cx);
        let current = state.conditions().status;
        let is_ready = matches!(state.stage, Stage::Ready(_));
        let buttons = [
            ("attributes-status-any", texts::any_status(), Status::Any),
            (
                "attributes-status-labeled",
                texts::labeled(),
                Status::Labeled,
            ),
            (
                "attributes-status-unlabeled",
                texts::unlabeled(),
                Status::Unlabeled,
            ),
        ]
        .map(|(id, text, status)| {
            let board = self.board.clone();
            one_of(Button::new(id).label(text), status == current)
                .disabled(!is_ready)
                .on_click(move |_, _, cx| {
                    board.change_filter(cx, |conditions, _| conditions.status = status);
                })
        });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_2()
            .px_3()
            .py_2()
            .child(texts::status())
            .child(div().flex().gap_1().children(buttons))
    }

    fn plates(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let state = self.board.state.read(cx);
        let Stage::Ready(Sheet { plates, .. }) = &state.stage else {
            return None;
        };
        let is_used = state.conditions().use_items();
        let mut first_number = 0;
        let blocks: Vec<_> = plates
            .iter()
            .enumerate()
            .map(|(index, plate)| {
                let rows: Vec<_> = (0..plate.items.len())
                    .map(|item| self.row(plates, (index, item), first_number + item, cx))
                    .collect();
                first_number += plate.items.len();
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px_3()
                    .py_2()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(div().truncate().child(plate.name.clone()))
                    .children(rows)
            })
            .collect();
        let list = div()
            .id("attributes-filter-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .when(!is_used, |this| this.opacity(0.5))
            .children(blocks)
            .test_support();
        Some(list)
    }

    /// `number` counts the items of all plates.
    fn row(
        &self,
        plates: &[Plate],
        (plate, item): (usize, usize),
        number: usize,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let conditions = self.board.state.read(cx).conditions();
        let current = conditions.want(plates, plate, item);
        let text = SharedString::from(&plates[plate].items[item]);
        let name = if plates[plate].color {
            let color = swatch(&text, SWATCH);
            div()
                .id(("attributes-filter-color", number))
                .aria_label(text.clone())
                .tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
                .child(color)
                .test_support()
                .into_any_element()
        } else {
            div().min_w_0().truncate().child(text).into_any_element()
        };
        let buttons = [
            ("attributes-any", "—", texts::any(), Want::Any),
            ("attributes-has", "✓", texts::has(), Want::Has),
            ("attributes-not", "✗", texts::has_not(), Want::Not),
        ]
        .map(|(id, sign, text, want)| {
            let board = self.board.clone();
            let id = ElementId::from((id, number));
            one_of(Button::new(id).label(sign), want == current)
                .tooltip(text)
                .accessibility_label(text)
                .disabled(!conditions.use_items())
                .on_click(move |_, _, cx| {
                    board.change_filter(cx, |conditions, plates| {
                        conditions.set_want(plates, plate, item, want);
                    });
                })
        });
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(name)
            .child(div().flex().flex_none().gap_1().children(buttons))
    }
}

/// A button of several, one of which is always chosen.
fn one_of(button: Button, is_chosen: bool) -> Button {
    button
        .xsmall()
        .ghost()
        .selected(is_chosen)
        .toggled(is_chosen)
}

impl Render for FilterPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.board.state.read(cx).is_filter_open {
            return div().into_any_element();
        }
        div()
            .id("attributes-filter")
            .aria_label(texts::filter())
            .flex_none()
            .w(WIDTH)
            .h_full()
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(cx.theme().border)
            .text_sm()
            .child(self.header(cx))
            .child(self.status(cx))
            .children(self.plates(cx))
            .test_support()
            .into_any_element()
    }
}
