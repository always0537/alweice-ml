use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{Disableable, Selectable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Window, div};

use crate::board::Board;
use crate::gesture::{Action, Visibility};
use crate::texts;

/// The buttons do the same as the keys, and show what the keys changed.
pub struct Toolbar(Board);

impl Toolbar {
    pub fn new(board: Board, cx: &mut Context<Self>) -> Self {
        cx.observe(&board.state, |_, _, cx| cx.notify()).detach();
        cx.observe(&board.labels, |_, _, cx| cx.notify()).detach();
        Self(board)
    }

    fn button(
        &self,
        id: &'static str,
        icon: IconName,
        text: &'static str,
        action: Action,
    ) -> Button {
        let board = self.0.clone();
        Button::new(id)
            .small()
            .ghost()
            .icon(icon)
            .tooltip(text)
            .accessibility_label(text)
            .on_click(move |_, _, cx| {
                board.act(action, cx);
            })
    }
}

impl Render for Toolbar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.0.state.read(cx);
        let set = self.0.labels.read(cx).set();
        let (can_undo, can_redo) = (set.can_undo(state.index), set.can_redo(state.index));
        let gesture = &state.gesture;
        let (icon, text) = match gesture.visibility() {
            Visibility::All => (IconName::Eye, texts::ALL_VISIBLE),
            Visibility::WithoutTags => (IconName::Eye, texts::ONLY_BOXES),
            Visibility::Hidden => (IconName::EyeOff, texts::ALL_HIDDEN),
        };
        let toggle = |button: Button, is_on| button.selected(is_on).toggled(is_on);
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                self.button("labels-undo", IconName::Undo2, texts::UNDO, Action::Undo)
                    .disabled(!can_undo),
            )
            .child(
                self.button("labels-redo", IconName::Redo2, texts::REDO, Action::Redo)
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
                    texts::CROSSHAIR,
                    Action::ToggleCrosshair,
                ),
                gesture.has_crosshair(),
            ))
            .child(toggle(
                self.button(
                    "labels-erase",
                    IconName::Eraser,
                    texts::ERASE,
                    Action::ToggleErasing,
                ),
                gesture.is_erasing(),
            ))
    }
}
