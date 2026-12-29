//! The button of one item of a plate.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::component::{Disableable, Icon, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Pixels, SharedString, black, div, px, rgb, rgba, white};

use crate::color::parse_color;

const SWATCH: Pixels = px(24.0);
const CHECK: Pixels = px(14.0);
/// Leaves some of it around the check mark.
const CHECK_BACKGROUND: Pixels = px(16.0);
const OUTLINE: u32 = 0x71717a;

pub struct Choice {
    /// Counts the items of all plates.
    pub number: usize,
    pub text: SharedString,
    pub is_chosen: bool,
    pub can_edit: bool,
}

impl Choice {
    pub fn text_button(self) -> Button {
        let button = self.button().small().label(self.text);
        // Both have a border, so that a choice does not change the width and with
        // it the lines that the items take.
        if self.is_chosen {
            button.primary().border_1()
        } else {
            button.outline()
        }
    }

    pub fn color_button(self, cx: &App) -> Button {
        let swatch = swatch(&self.text, SWATCH)
            .when(self.is_chosen, |it| it.child(chosen_mark()))
            .when(!self.can_edit, |it| it.opacity(0.5));
        self.button()
            // The other styles would paint over the color under the mouse.
            .custom(ButtonCustomVariant::new(cx))
            .size(SWATCH)
            .p_0()
            .accessibility_label(self.text.clone())
            .tooltip(self.text)
            .child(swatch)
    }

    fn button(&self) -> Button {
        Button::new(("attribute", self.number))
            .max_w_full()
            .toggled(self.is_chosen)
            .disabled(!self.can_edit)
    }
}

/// Without a fill when the text is not a color.
pub fn swatch(text: &str, size: Pixels) -> Div {
    let color = parse_color(text).map(|color| rgba(u32::from_be_bytes(color)));
    div()
        .flex_none()
        .size(size)
        .rounded(size / 4.0)
        .border_1()
        .border_color(rgb(OUTLINE))
        .when_some(color, |this, color| this.bg(color))
}

/// White and black together can be seen on every color.
fn chosen_mark() -> Div {
    let check = div()
        .size(CHECK_BACKGROUND)
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(black().opacity(0.5))
        .child(
            Icon::new(IconName::Check)
                .with_size(CHECK)
                .text_color(white()),
        );
    div()
        .size_full()
        .rounded(px(5.0))
        .border_2()
        .border_color(white())
        .child(
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(3.0))
                .border_1()
                .border_color(black())
                .child(check),
        )
}
