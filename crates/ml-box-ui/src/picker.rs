//! The window next to the mouse in which the user chooses a class.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::notification::NotificationType;
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, ElementId, Entity, EntityInputHandler, FocusHandle, Focusable, Keystroke,
    MouseMoveEvent, Pixels, Point, Role, ScrollHandle, Subscription, TestSupportExt, Window,
    anchored, deferred, div, point, px,
};
use ml_label::REDACT;
use ml_ui::show_notice;

use crate::board::{Board, ChooseClass, State, Target};
use crate::classes::classes_file;
use crate::colors::class_color;
use crate::options::{Choice, Line, first_choice, lines, next_choice};
use crate::paint::dot;
use crate::texts;

const WIDTH: Pixels = px(288.0);
const MAX_LIST_HEIGHT: Pixels = px(240.0);
/// From the edges of the main window.
const MARGIN: Pixels = px(10.0);

/// A class could not be added.
pub struct ClassesNotice;

/// Draws nothing while it is closed.
pub struct Picker {
    board: Board,
    open: Option<Open>,
    _subscriptions: [Subscription; 2],
}

struct Open {
    target: Target,
    at: Point<Pixels>,
    input: Entity<InputState>,
    /// Without the text that an input method is still composing.
    search: String,
    /// What Enter chooses.
    highlighted: Option<Choice>,
    mouse: Point<Pixels>,
    scroll: ScrollHandle,
    focus_before: Option<FocusHandle>,
    _subscriptions: [Subscription; 2],
}

impl Picker {
    pub fn new(board: Board, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let subscriptions = [
            cx.subscribe_in(&board.state, window, Self::open),
            cx.observe(&board.state, |this, _, cx| {
                this.check_highlighted(cx);
                cx.notify();
            }),
        ];
        Self {
            board,
            open: None,
            _subscriptions: subscriptions,
        }
    }

    fn open(
        &mut self,
        _: &Entity<State>,
        wanted: &ChooseClass,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A menu that asked for this has given the focus back by now.
        let focus_before = window.focused(cx);
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(texts::search_class()));
        let changes = cx.subscribe(&input, |this, input, event, cx| {
            if matches!(event, InputEvent::Change) {
                let search = input.read(cx).value().to_string();
                this.search(search, cx);
            }
        });
        // Key bindings, such as the one of Tab, go before the listeners of an
        // element.
        let this = cx.weak_entity();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            this.update(cx, |this, cx| this.key(&event.keystroke, window, cx))
                .ok();
        });
        input.focus_handle(cx).focus(window, cx);
        self.open = Some(Open {
            target: wanted.target.clone(),
            at: wanted.at,
            input,
            search: String::new(),
            highlighted: None,
            mouse: window.mouse_position(),
            scroll: ScrollHandle::new(),
            focus_before,
            _subscriptions: [changes, keys],
        });
        self.check_highlighted(cx);
        cx.notify();
    }

    /// Without this, nothing would have the focus, and the keys would do nothing.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Open> {
        let open = self.open.take()?;
        if let Some(focus) = &open.focus_before {
            focus.focus(window, cx);
        }
        cx.notify();
        Some(open)
    }

    fn search(&mut self, search: String, cx: &mut Context<Self>) {
        let Some(open) = &mut self.open else {
            return;
        };
        open.search = search;
        let lines = lines(&self.board.state.read(cx).classes, &open.search);
        open.highlight(first_choice(&lines, &open.search), &lines);
        cx.notify();
    }

    /// The classes may be read only now.
    fn check_highlighted(&mut self, cx: &mut Context<Self>) {
        let Some(open) = &mut self.open else {
            return;
        };
        let lines = lines(&self.board.state.read(cx).classes, &open.search);
        let is_there = lines
            .iter()
            .any(|line| line.choice().is_some() && line.choice() == open.highlighted);
        if !is_there {
            open.highlight(first_choice(&lines, &open.search), &lines);
        }
    }

    fn move_highlight(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(open) = &mut self.open else {
            return;
        };
        let lines = lines(&self.board.state.read(cx).classes, &open.search);
        open.highlight(next_choice(&lines, open.highlighted, forward), &lines);
        cx.notify();
    }

    fn choose(&mut self, choice: Choice, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.close(window, cx) else {
            return;
        };
        match choice {
            Choice::Class(class) => self.board.give_class(class, &open.target, cx),
            Choice::Add => {
                let name = open.search.trim().to_string();
                self.add_class(name, open.target, window, cx);
            }
        }
    }

    fn add_class(
        &mut self,
        name: String,
        target: Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.board.state.read(cx);
        let known = state.classes.names.clone();
        let (file, saver) = (classes_file(&state.root), state.saver.clone());
        // Another program may have changed the file since it was read.
        let reading = cx.background_spawn(async move { saver.read(&file) });
        cx.spawn_in(window, async move |this, cx| {
            let text = reading.await;
            this.update_in(cx, |this, window, cx| {
                if this.board.state.read(cx).classes.names != known {
                    // Another class was added meanwhile, and `text` may be older.
                    this.add_class(name, target, window, cx);
                    return;
                }
                match this.board.add_class(text, &name, cx) {
                    Ok(class) => this.board.give_class(class, &target, cx),
                    Err(problem) => show_notice::<ClassesNotice>(
                        "notice-classes",
                        NotificationType::Error,
                        move || problem.text().to_string(),
                        window,
                        cx,
                    ),
                }
            })
            .ok();
        })
        .detach();
    }

    /// Hears each key before the text field.
    fn key(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = &self.open else {
            return;
        };
        // The text field has a menu of its own.
        if !open.input.focus_handle(cx).is_focused(window) {
            return;
        }
        // While an input method composes text, the keys are for its own list.
        let is_composing = open
            .input
            .update(cx, |input, cx| input.marked_text_range(window, cx))
            .is_some();
        if is_composing {
            return;
        }
        let highlighted = open.highlighted;
        let has_modifier = key.modifiers.modified();
        match key.key.as_str() {
            "up" if !has_modifier => self.move_highlight(false, cx),
            "down" if !has_modifier => self.move_highlight(true, cx),
            "escape" => {
                self.close(window, cx);
            }
            "enter" => {
                if let Some(choice) = highlighted {
                    self.choose(choice, window, cx);
                }
            }
            // The focus must not leave: the main window would get the keys.
            "tab" => {}
            _ => return,
        }
        cx.stop_propagation();
    }

    /// The list can move under a mouse that rests, and that must not change what
    /// Enter chooses.
    fn mouse_over(&mut self, choice: Choice, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if let Some(open) = &mut self.open
            && open.mouse != event.position
        {
            open.highlighted = Some(choice);
            cx.notify();
        }
    }

    fn line(&self, line: &Line, open: &Open, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let (id, choice, color, name, hint) = match line {
            Line::Message(text) => {
                return div()
                    .id("class-picker-message")
                    .aria_label(text.clone())
                    .px_2()
                    .py_1()
                    .text_color(muted)
                    .child(text.clone())
                    .test_support()
                    .into_any_element();
            }
            Line::Class { class, name } => (
                ElementId::from(("class-option", *class)),
                Choice::Class(*class),
                Some(class_color(*class)),
                name.clone(),
                Some(texts::class_number(*class)),
            ),
            Line::Add(name) => (
                "class-option-add".into(),
                Choice::Add,
                None,
                texts::add_class(name),
                None,
            ),
            Line::Redact => (
                ("class-option", REDACT).into(),
                Choice::Class(REDACT),
                Some(class_color(REDACT)),
                texts::REDACT.to_string(),
                Some(texts::redact_hint().to_string()),
            ),
        };
        let is_highlighted = open.highlighted == Some(choice);
        div()
            .id(id)
            .role(Role::ListBoxOption)
            .aria_label(name.clone())
            .aria_selected(is_highlighted)
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .when(is_highlighted, |this| this.bg(cx.theme().accent))
            // A line of its own would count as an item when the list scrolls.
            .when(*line == Line::Redact, |this| {
                this.border_t_1().border_color(cx.theme().border)
            })
            .children(color.map(dot))
            .child(div().flex_1().min_w_0().truncate().child(name))
            .children(hint.map(|hint| div().flex_none().text_xs().text_color(muted).child(hint)))
            .on_mouse_move(cx.listener(move |this, event, _, cx| {
                this.mouse_over(choice, event, cx);
            }))
            .on_click(cx.listener(move |this, _, window, cx| this.choose(choice, window, cx)))
            .test_support()
            .into_any_element()
    }

    fn window(&self, open: &Open, classes: &[Line], cx: &mut Context<Self>) -> impl IntoElement {
        let list: Vec<AnyElement> = classes
            .iter()
            .map(|line| self.line(line, open, cx))
            .collect();
        let theme = cx.theme();
        div()
            .id("class-picker")
            .aria_label(texts::choose_class())
            .w(WIDTH)
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .text_sm()
            .border_1()
            .border_color(theme.border)
            .rounded(theme.radius)
            .shadow_lg()
            // A press in here is not one outside.
            .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(texts::choose_class())
                    .child(
                        Button::new("class-picker-close")
                            .xsmall()
                            .ghost()
                            .icon(IconName::Close)
                            .tooltip(texts::close())
                            .accessibility_label(texts::close())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.close(window, cx);
                            })),
                    ),
            )
            .child(
                Input::new(&open.input)
                    .id("class-picker-input")
                    .aria_label(texts::search_class())
                    .small(),
            )
            .child(
                div()
                    .id("class-picker-list")
                    .max_h(MAX_LIST_HEIGHT)
                    .overflow_y_scroll()
                    .track_scroll(&open.scroll)
                    .children(list),
            )
            .test_support()
    }
}

impl Open {
    fn highlight(&mut self, choice: Option<Choice>, lines: &[Line]) {
        self.highlighted = choice;
        let line = lines
            .iter()
            .position(|line| choice.is_some() && line.choice() == choice);
        self.scroll.scroll_to_item(line.unwrap_or(0));
    }
}

impl Render for Picker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(open) = &self.open else {
            return div().absolute().into_any_element();
        };
        let lines = lines(&self.board.state.read(cx).classes, &open.search);
        let view = window.viewport_size();
        // Covers the main window, so that nothing below hears of the mouse.
        let cover = div()
            .occlude()
            .w(view.width)
            .h(view.height)
            .on_any_mouse_down(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.close(window, cx);
            }))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, _| {
                if let Some(open) = &mut this.open {
                    open.mouse = event.position;
                }
            }))
            .child(
                anchored()
                    .position(open.at)
                    .snap_to_window_with_margin(MARGIN)
                    .child(self.window(open, &lines, cx)),
            );
        deferred(anchored().position(point(px(0.0), px(0.0))).child(cover)).into_any_element()
    }
}
