use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{Context, SharedString, TestSupportExt, div};

use super::MainView;
use crate::texts;

impl MainView {
    pub(super) fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (left_icon, left_text) = if self.left_open {
            (IconName::PanelLeftClose, texts::HIDE_LEFT_PANEL)
        } else {
            (IconName::PanelLeftOpen, texts::SHOW_LEFT_PANEL)
        };
        let (right_icon, right_text) = if self.right_open {
            (IconName::PanelRightClose, texts::HIDE_RIGHT_PANEL)
        } else {
            (IconName::PanelRightOpen, texts::SHOW_RIGHT_PANEL)
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .px_2()
            .py_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                tool("toolbar-left-panel", left_text)
                    .icon(left_icon)
                    .on_click(Self::on_free(cx, |this, _, cx| {
                        this.left_open = !this.left_open;
                        cx.notify();
                    })),
            )
            .child(
                tool("toolbar-open", texts::OPEN_FOLDER)
                    .icon(IconName::FolderOpen)
                    .on_click(Self::on_free(cx, Self::choose_folder)),
            )
            .children(self.position())
            .child(div().flex_1())
            .children(self.mode().map(|mode| {
                Button::new("toolbar-mode")
                    .small()
                    .ghost()
                    .label(mode.name().to_string())
                    .tooltip(texts::SWITCH_MODE)
                    .on_click(Self::on_free(cx, Self::choose_mode))
            }))
            .child(
                tool("toolbar-right-panel", right_text)
                    .icon(right_icon)
                    .on_click(Self::on_free(cx, |this, _, cx| {
                        this.right_open = !this.right_open;
                        cx.notify();
                    })),
            )
    }

    fn position(&self) -> Option<impl IntoElement> {
        let folder = self.session.folder()?;
        let text: SharedString = texts::position(folder.index, folder.images.len()).into();
        let position = div()
            .id("toolbar-position")
            .aria_label(text.clone())
            .px_1()
            .text_sm()
            .child(text)
            .test_support();
        Some(position)
    }
}

fn tool(id: &'static str, text: &'static str) -> Button {
    Button::new(id)
        .small()
        .ghost()
        .tooltip(text)
        .accessibility_label(text)
}
