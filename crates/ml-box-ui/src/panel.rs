//! The list of the boxes of the current image.

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::menu::{ContextMenuExt, PopupMenu, PopupMenuItem};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, MouseButton, Role, ScrollStrategy, SharedString,
    Subscription, TestSupportExt, UniformListScrollHandle, Window, div, relative, uniform_list,
};
use ml_label::LabelBox;
use ml_session::{Label, ReadProblem};
use ml_ui::dialog::{Act, Buttons, ask, closer};
use ml_ui::keys::Command;
use ml_ui::{Canvas, LockedPanel};

use crate::board::{Board, boxes};
use crate::classes::Classes;
use crate::colors::class_color;
use crate::gesture::Action;
use crate::overview::{counts, overlaps};
use crate::paint::dot;
use crate::texts;

pub struct Panel {
    board: Board,
    read_only: bool,
    scroll: UniformListScrollHandle,
    /// The image and the box that the list has scrolled to.
    shown: (usize, Option<usize>),
    /// For each box of the image, whether another one overlaps it.
    overlaps: Vec<bool>,
    _subscriptions: [Subscription; 3],
}

impl Panel {
    pub fn new(
        board: Board,
        canvas: &Entity<Canvas>,
        read_only: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = [
            cx.observe(&board.state, |this, _, cx| {
                this.follow(cx);
                cx.notify();
            }),
            cx.observe(&board.labels, |this, _, cx| {
                this.compare(cx);
                cx.notify();
            }),
            // Nothing can be edited until the picture is ready.
            cx.observe(canvas, |_, _, cx| cx.notify()),
        ];
        Self {
            board,
            read_only,
            scroll: UniformListScrollHandle::new(),
            shown: (0, None),
            overlaps: Vec::new(),
            _subscriptions: subscriptions,
        }
    }

    fn boxes<'a>(&self, cx: &'a App) -> &'a [LabelBox] {
        let index = self.board.state.read(cx).index;
        boxes(self.board.labels.read(cx).set(), index)
    }

    /// Scrolls only when something else is selected, so that the user can look at
    /// the rest of the list.
    fn follow(&mut self, cx: &App) {
        let state = self.board.state.read(cx);
        let now = (state.index, state.gesture.selected());
        if now == self.shown {
            return;
        }
        if now.0 != self.shown.0 {
            self.scroll.scroll_to_item(0, ScrollStrategy::Top);
            self.compare(cx);
        }
        self.shown = now;
        if let Some(selected) = now.1 {
            self.scroll
                .scroll_to_item(selected, ScrollStrategy::Nearest);
        }
    }

    /// Every box with every other, so this is not done for each frame.
    fn compare(&mut self, cx: &App) {
        self.overlaps = overlaps(self.boxes(cx));
    }

    fn header(&self, boxes: &[LabelBox], cx: &Context<Self>) -> impl IntoElement + use<> {
        let count: usize = counts(boxes).values().sum();
        let count = SharedString::from(texts::object_count(count));
        let can_clear = !boxes.is_empty() && self.board.can_edit(cx);
        let board = self.board.clone();
        let state = self.board.state.read(cx);
        let clear_key = state.shown_key(Command::Clear, Action::Clear, cx);
        let clear = SharedString::from(texts::clear_button(clear_key.as_deref()));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .child(texts::list())
            .child(
                div()
                    .id("labels-count")
                    .aria_label(count.clone())
                    .flex_1()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(count)
                    .test_support(),
            )
            .child(
                Button::new("labels-clear")
                    .small()
                    .ghost()
                    .icon(IconName::Trash)
                    .tooltip(clear.clone())
                    .accessibility_label(clear)
                    .disabled(!can_clear)
                    .on_click(move |_, window, cx| ask_to_clear(&board, window, cx)),
            )
    }

    /// What there is to say besides the list.
    fn messages(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let index = self.board.state.read(cx).index;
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
        let mut messages = Vec::new();
        match self.board.labels.read(cx).set().get(index) {
            Label::Unread => messages.push(message("labels-message", texts::reading().into())),
            // There is nothing to see of an image that was deleted.
            Label::Removed => {}
            Label::Unreadable(problem) => {
                let reason = match problem {
                    ReadProblem::NotText => texts::not_text(),
                    ReadProblem::Other => texts::unreadable(),
                };
                messages.push(LockedPanel::new(reason.into()).into_any_element());
            }
            Label::Foreign(_) => {
                let mut panel = LockedPanel::new(texts::not_boxes().into());
                if !self.read_only {
                    let board = self.board.clone();
                    panel = panel.on_start_over(move |_, cx| board.start_over(index, cx));
                }
                messages.push(panel.into_any_element());
            }
            Label::Ready(labels) => {
                if labels.boxes.is_empty() {
                    messages.push(message("labels-message", texts::no_boxes().into()));
                }
                if !labels.kept.is_empty() {
                    let text = texts::hidden_lines(labels.kept.len());
                    messages.push(message("labels-hidden", text.into()));
                }
            }
        }
        if self.read_only {
            messages.push(message("labels-read-only", texts::read_only().into()));
        }
        messages
    }

    fn rows(
        &mut self,
        range: Range<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<impl IntoElement + use<>> {
        range
            .filter_map(|index| {
                let class = self.boxes(cx).get(index)?.class;
                Some(self.row(index, class, cx))
            })
            .collect()
    }

    fn row(&self, index: usize, class: u32, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.board.state.read(cx);
        let name = class_name(&state.classes, class);
        let is_selected = state.gesture.selected() == Some(index);
        let is_hovered = state.gesture.hovered() == Some(index);
        let overlaps = self.overlaps.get(index) == Some(&true);
        let theme = cx.theme();
        let (accent, primary, warning) = (theme.accent, theme.primary, theme.warning);
        let [click, press, hover, menu] = [(); 4].map(|()| self.board.clone());
        div()
            .id(("label-row", index))
            .role(Role::ListBoxOption)
            .aria_label(name.clone())
            .aria_selected(is_selected)
            .relative()
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_1()
            .when(is_selected, |this| this.bg(accent))
            .children(is_hovered.then(|| {
                div()
                    .id(("label-hover", index))
                    .absolute()
                    .left_0()
                    .top_0()
                    .h_full()
                    .w_1()
                    .bg(primary)
                    .test_support()
            }))
            .child(dot(class_color(class)))
            .child(div().flex_1().min_w_0().truncate().child(name))
            .children(overlaps.then(|| {
                div()
                    .id(("label-overlap", index))
                    .aria_label(texts::overlap())
                    .flex_none()
                    .text_color(warning)
                    .tooltip(|window, cx| Tooltip::new(texts::overlap()).build(window, cx))
                    .child(Icon::new(IconName::TriangleAlert).small())
                    .test_support()
            }))
            .on_click(move |_, _, cx| click.tell(cx, |gesture| gesture.select(index)))
            // The menu opens after this, for the selected box.
            .on_mouse_down(MouseButton::Right, move |_, _, cx| {
                press.tell(cx, |gesture| gesture.select(index));
            })
            .on_hover(move |is_over, _, cx| {
                hover.tell(cx, |gesture| gesture.hover(index, *is_over));
            })
            .test_support()
            .context_menu(move |items, _, cx| {
                // Without items it does not open.
                if menu.can_edit(cx) {
                    row_menu(items, &menu, index)
                } else {
                    items
                }
            })
    }

    fn statistics(&self, boxes: &[LabelBox], cx: &Context<Self>) -> Option<impl IntoElement> {
        let counts = counts(boxes);
        if counts.is_empty() {
            return None;
        }
        let classes = &self.board.state.read(cx).classes;
        let lines = counts.into_iter().map(|(class, count)| {
            let name = class_name(classes, class);
            div()
                .id(("label-stat", class))
                .aria_label(format!("{name} {count}"))
                .flex()
                .items_center()
                .gap_2()
                .child(dot(class_color(class)))
                .child(div().flex_1().min_w_0().truncate().child(name))
                .child(count.to_string())
                .test_support()
        });
        let statistics = div()
            .id("label-stats")
            .flex_none()
            .max_h(relative(0.4))
            .overflow_y_scroll()
            .px_3()
            .py_2()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(texts::statistics())
            .children(lines);
        Some(statistics)
    }
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let boxes = self.boxes(cx);
        div()
            .id("labels-panel")
            .aria_label(texts::list())
            .size_full()
            .flex()
            .flex_col()
            .text_sm()
            .child(self.header(boxes, cx))
            .children(self.messages(cx))
            .child(
                uniform_list("label-rows", boxes.len(), cx.processor(Self::rows))
                    .track_scroll(&self.scroll)
                    .flex_1()
                    .min_h_0(),
            )
            .children(self.statistics(boxes, cx))
            .test_support()
    }
}

fn class_name(classes: &Classes, class: u32) -> String {
    match classes.name(class) {
        Some(name) => name.to_string(),
        None => texts::class_number(class),
    }
}

/// For the box that is selected.
fn row_menu(menu: PopupMenu, board: &Board, index: usize) -> PopupMenu {
    let item = |id: &'static str, text: &'static str| {
        PopupMenuItem::element(move |_, _| div().id(id).aria_label(text).child(text).test_support())
            .accessibility_label(text)
    };
    let (change, delete) = (board.clone(), board.clone());
    menu.item(
        item("label-menu-class", texts::change_class()).on_click(move |_, window, cx| {
            if let Some(target) = change.box_target(index, cx) {
                change.choose_class(target, window.mouse_position(), cx);
            }
        }),
    )
    .item(
        item("label-menu-delete", texts::delete()).on_click(move |_, _, cx| {
            delete.act(Action::Delete, cx);
        }),
    )
}

fn ask_to_clear(board: &Board, window: &mut Window, cx: &mut App) {
    let close = closer(window, cx);
    let clear: Act = Rc::new({
        let (board, close) = (board.clone(), close.clone());
        move |window, cx| {
            close(window, cx);
            board.act(Action::Clear, cx);
        }
    });
    let buttons = Buttons {
        cancel_id: "clear-cancel",
        cancel_label: texts::cancel(),
        cancel: close.clone(),
        escape: close,
        confirm_id: "clear-confirm",
        confirm_label: texts::clear(),
        confirm: clear,
    };
    ask(
        "clear",
        texts::clear_title(),
        texts::clear_question(),
        buttons,
        window,
        cx,
    );
}
