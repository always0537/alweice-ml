use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Disableable, Selectable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{Context, SharedString, TestSupportExt, div};
use ml_session::Session;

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
            .children(self.image_tools(cx))
            .children(self.file_tools(cx))
            .children(
                self.working
                    .as_ref()
                    .and_then(|working| working.toolbar.clone()),
            )
            .child(div().flex_1())
            .children(self.mode().filter(|_| self.outside.is_none()).map(|mode| {
                Button::new("toolbar-mode")
                    .small()
                    .ghost()
                    .label(mode.name().to_string())
                    .tooltip(texts::SWITCH_MODE)
                    .on_click(Self::on_free(cx, Self::choose_mode))
            }))
            .children(self.pack_tools(cx))
            .child(
                tool("toolbar-right-panel", right_text)
                    .icon(right_icon)
                    .on_click(Self::on_free(cx, |this, _, cx| {
                        this.right_open = !this.right_open;
                        cx.notify();
                    })),
            )
    }

    /// Only there while a folder is open.
    fn image_tools(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let folder = self.session.folder()?;
        let total = folder.shown.len();
        let place = self.session.place().map(|(place, _)| place);
        let position: SharedString = texts::position(place, total).into();
        let at_start = place.is_none_or(|place| place == 1);
        let at_end = place.is_none_or(|place| place == total);
        let tools = div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                tool("toolbar-first", texts::FIRST)
                    .label("«")
                    .disabled(at_start)
                    .on_click(Self::on_free(cx, |this, window, cx| {
                        this.go(Session::first, window, cx)
                    })),
            )
            .child(
                tool("toolbar-previous", texts::PREVIOUS)
                    .label("‹")
                    .disabled(at_start)
                    .on_click(Self::on_free(cx, |this, window, cx| {
                        this.go(Session::previous, window, cx)
                    })),
            )
            .child(
                div()
                    .id("toolbar-position")
                    .aria_label(position.clone())
                    .px_1()
                    .text_sm()
                    .child(position)
                    .test_support(),
            )
            .child(
                tool("toolbar-next", texts::NEXT)
                    .label("›")
                    .disabled(at_end)
                    .on_click(Self::on_free(cx, |this, window, cx| {
                        this.go(Session::next, window, cx)
                    })),
            )
            .child(
                tool("toolbar-last", texts::LAST)
                    .label("»")
                    .disabled(at_end)
                    .on_click(Self::on_free(cx, |this, window, cx| {
                        this.go(Session::last, window, cx)
                    })),
            )
            .child(
                tool("toolbar-goto", texts::GO_TO_BUTTON)
                    .label("#")
                    .disabled(total == 0)
                    .on_click(Self::on_free(cx, Self::ask_for_image)),
            )
            .child(
                tool("toolbar-info", texts::INFO)
                    .icon(IconName::Info)
                    .on_click(Self::on_free(cx, Self::toggle_info)),
            );
        Some(tools)
    }

    /// What has to do with deleted images. Only there while a folder is open that was
    /// not opened as one of deleted images.
    fn file_tools(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        self.session.folder()?;
        if self.outside.is_some() {
            let leave = trash_button(texts::LEAVE_TRASH, true)
                .on_click(Self::on_free(cx, Self::close_trash));
            return Some(div().child(leave));
        }
        if self.session.is_trash() {
            return None;
        }
        let is_packing = self.is_packing();
        let text = |text| {
            if is_packing {
                texts::NO_MOVE_WHILE_PACKING
            } else {
                text
            }
        };
        let tools = div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                tool("toolbar-delete", text(texts::DELETE_IMAGE_BUTTON))
                    .icon(IconName::ImageMinus)
                    .disabled(is_packing || self.current().is_none())
                    .on_click(Self::on_free(cx, Self::ask_to_delete)),
            )
            .child(
                tool("toolbar-restore", text(texts::RESTORE_LAST))
                    .icon(IconName::RotateCcw)
                    .disabled(is_packing || self.deleted.is_empty())
                    .on_click(Self::on_free(cx, Self::restore_last)),
            )
            .child(
                trash_button(texts::OPEN_TRASH, false)
                    .on_click(Self::on_free(cx, Self::open_trash)),
            );
        Some(tools)
    }
}

pub fn tool(id: &'static str, text: &'static str) -> Button {
    Button::new(id)
        .small()
        .ghost()
        .tooltip(text)
        .accessibility_label(text)
}

fn trash_button(text: &'static str, is_on: bool) -> Button {
    tool("toolbar-trash", text)
        .icon(IconName::Trash)
        .selected(is_on)
        .toggled(is_on)
}
