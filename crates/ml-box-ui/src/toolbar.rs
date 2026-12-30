use std::rc::Rc;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{Disableable, Selectable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Pixels, SharedString, Window, div, px};
use ml_ui::keys::Command;
use ml_ui::statistics::{self, Summary};

use crate::board::{Board, Target};
use crate::classes::Reading;
use crate::colors::class_color;
use crate::filter_menu::FilterMenu;
use crate::gesture::{Action, CharacterKeys, Visibility};
use crate::paint::dot;
use crate::picker::Picker;
use crate::statistics::{count, statistics};
use crate::{settings_dialog, texts};

const MAX_NAME_WIDTH: Pixels = px(140.0);

/// The buttons do the same as the keys, and show what the keys changed.
pub struct Toolbar {
    board: Board,
    filter: Entity<FilterMenu>,
    /// Here and not in the panel, because the panel can be hidden.
    picker: Entity<Picker>,
    /// Of the whole folder.
    summary: Entity<Summary<u32>>,
    elapsed: Rc<dyn Fn(&App) -> Duration>,
}

impl Toolbar {
    #[allow(clippy::type_complexity)]
    pub fn new(
        board: Board,
        list_only: Rc<dyn Fn(Option<Vec<usize>>, &mut App)>,
        elapsed: Rc<dyn Fn(&App) -> Duration>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&board.state, |_, _, cx| cx.notify()).detach();
        cx.observe(&board.labels, |_, _, cx| cx.notify()).detach();
        let filter = cx.new(|cx| FilterMenu::new(board.clone(), list_only, window, cx));
        let picker = cx.new(|cx| Picker::new(board.clone(), window, cx));
        let summary = Summary::watch(&board.labels, count, cx);
        cx.observe(&summary, |_, _, cx| cx.notify()).detach();
        Self {
            board,
            filter,
            picker,
            summary,
            elapsed,
        }
    }

    fn settings_button(&self, cx: &Context<Self>) -> Button {
        let classes = &self.board.state.read(cx).classes;
        // Saving would replace settings that could not be read.
        let is_ready =
            classes.settings_read == Reading::Done && classes.names_read != Reading::Waiting;
        let text = if classes.settings_read == Reading::Failed {
            texts::class_settings_unreadable()
        } else {
            texts::class_settings()
        };
        let board = self.board.clone();
        Button::new("labels-class-settings")
            .small()
            .ghost()
            .icon(IconName::Settings2)
            .tooltip(text)
            .accessibility_label(text)
            .disabled(!is_ready)
            .on_click(move |_, window, cx| settings_dialog::open(&board, window, cx))
    }

    fn class_button(&self, cx: &Context<Self>) -> Button {
        let state = self.board.state.read(cx);
        let class = state.gesture.drawing_class();
        let name = match state.classes.name(class) {
            Some(name) => name.to_string(),
            None => texts::unnamed_class(class),
        };
        let board = self.board.clone();
        Button::new("labels-class")
            .small()
            .ghost()
            .tooltip(texts::drawing_class())
            .accessibility_label(name.clone())
            .child(dot(class_color(class)))
            .child(div().max_w(MAX_NAME_WIDTH).truncate().child(name))
            .on_click(move |_, window, cx| {
                board.choose_class(Target::Drawing, window.mouse_position(), cx);
            })
    }

    fn total_button(&self, cx: &Context<Self>) -> Button {
        let summary = self.summary.read(cx);
        let text = texts::object_total(summary.totals.sum, summary.is_reading());
        let (summary, elapsed) = (self.summary.clone(), self.elapsed.clone());
        let state = self.board.state.clone();
        Button::new("labels-total")
            .small()
            .ghost()
            .tooltip(texts::folder_statistics())
            .accessibility_label(text.clone())
            .label(text)
            .on_click(move |_, window, cx| {
                let state = state.clone();
                let content = move |summary: &Summary<u32>, cx: &App| {
                    statistics(&summary.totals, &state.read(cx).classes)
                };
                statistics::open(summary.clone(), elapsed.clone(), content, window, cx);
            })
    }

    fn button(
        &self,
        id: &'static str,
        icon: IconName,
        text: impl Into<SharedString>,
        action: Action,
    ) -> Button {
        let board = self.board.clone();
        let text = text.into();
        Button::new(id)
            .small()
            .ghost()
            .icon(icon)
            .tooltip(text.clone())
            .accessibility_label(text)
            .on_click(move |_, _, cx| {
                board.act(action, cx);
            })
    }
}

impl Render for Toolbar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.board.state.read(cx);
        let set = self.board.labels.read(cx).set();
        let (can_undo, can_redo) = (set.can_undo(state.index), set.can_redo(state.index));
        let gesture = &state.gesture;
        let (icon, text) = match gesture.visibility() {
            Visibility::All => (IconName::Eye, texts::all_visible()),
            Visibility::WithoutTags => (IconName::Eye, texts::only_boxes()),
            Visibility::Hidden => (IconName::EyeOff, texts::all_hidden()),
        };
        let characters = match gesture.character_keys() {
            CharacterKeys::None => None,
            CharacterKeys::On => Some((texts::characters_on(), true)),
            CharacterKeys::Paused => Some((texts::characters_paused(), false)),
        };
        let erase_key = state.shown_key(Command::Erase, Action::ToggleErasing, cx);
        let toggle = |button: Button, is_on| button.selected(is_on).toggled(is_on);
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                self.button("labels-undo", IconName::Undo2, texts::undo(), Action::Undo)
                    .disabled(!can_undo),
            )
            .child(
                self.button("labels-redo", IconName::Redo2, texts::redo(), Action::Redo)
                    .disabled(!can_redo),
            )
            .child(toggle(
                self.button("labels-visibility", icon, text, Action::NextVisibility),
                gesture.visibility() != Visibility::All,
            ))
            .child(toggle(
                self.button(
                    "labels-crosshair",
                    IconName::Crosshair,
                    texts::crosshair(),
                    Action::ToggleCrosshair,
                ),
                gesture.has_crosshair(),
            ))
            .child(toggle(
                self.button(
                    "labels-erase",
                    IconName::Eraser,
                    texts::erase(erase_key.as_deref()),
                    Action::ToggleErasing,
                ),
                gesture.is_erasing(),
            ))
            .children(characters.map(|(text, is_on)| {
                let action = Action::ToggleCharacters;
                toggle(
                    self.button("labels-characters", IconName::Type, text, action),
                    is_on,
                )
            }))
            .child(self.filter.clone())
            .child(self.settings_button(cx))
            .child(self.class_button(cx))
            .child(self.total_button(cx))
            .child(self.picker.clone())
    }
}
