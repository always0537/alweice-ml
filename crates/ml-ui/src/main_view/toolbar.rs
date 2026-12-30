use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Disableable, Selectable};
use gpui_kit::prelude::*;
use gpui_kit::{Context, SharedString, TestSupportExt, div};
use ml_session::Session;

use super::MainView;
use crate::keys::Command;
use crate::texts;

impl MainView {
    pub(super) fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (left_icon, left_text) = if self.left_open {
            (IconName::PanelLeftClose, texts::hide_left_panel())
        } else {
            (IconName::PanelLeftOpen, texts::show_left_panel())
        };
        let (right_icon, right_text) = if self.right_open {
            (IconName::PanelRightClose, texts::hide_right_panel())
        } else {
            (IconName::PanelRightOpen, texts::show_right_panel())
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .flex_wrap()
            .p_2()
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
                tool("toolbar-open", texts::open_folder())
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
            .child(self.right_tools(right_icon, right_text, cx))
    }

    fn right_tools(
        &self,
        panel_icon: IconName,
        panel_text: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .flex()
            .items_center()
            .gap_1()
            .ml_auto()
            .children(self.mode().filter(|_| self.outside.is_none()).map(|mode| {
                Button::new("toolbar-mode")
                    .ghost()
                    .label(mode.name().to_string())
                    .tooltip(texts::switch_mode())
                    .on_click(Self::on_free(cx, Self::choose_mode))
            }))
            .children(self.pack_tools(cx))
            .child(
                div()
                    .relative()
                    .child(
                        tool("toolbar-settings", self.settings_text())
                            .icon(IconName::Settings)
                            .on_click(Self::on_free(cx, Self::open_settings)),
                    )
                    .children(self.settings_badge(cx)),
            )
            .child(
                tool("toolbar-right-panel", panel_text)
                    .icon(panel_icon)
                    .on_click(Self::on_free(cx, |this, _, cx| {
                        this.right_open = !this.right_open;
                        cx.notify();
                    })),
            )
    }

    fn image_tools(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let folder = self.session.folder()?;
        let total = folder.shown.len();
        let place = self.session.place().map(|(place, _)| place);
        let position: SharedString = texts::position(place, total).into();
        let at_start = place.is_none_or(|place| place == 1);
        let at_end = place.is_none_or(|place| place == total);
        let previous = self.shown_key(Command::Previous, cx);
        let next = self.shown_key(Command::Next, cx);
        let tools = div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                tool("toolbar-first", texts::first())
                    .icon(IconName::ChevronFirst)
                    .disabled(at_start)
                    .on_click(Self::on_free(cx, |this, window, cx| {
                        this.go(Session::first, window, cx)
                    })),
            )
            .child(
                tool("toolbar-previous", texts::previous(previous.as_deref()))
                    .icon(IconName::ChevronLeft)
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
                tool("toolbar-next", texts::next(next.as_deref()))
                    .icon(IconName::ChevronRight)
                    .disabled(at_end)
                    .on_click(Self::on_free(cx, |this, window, cx| {
                        this.go(Session::next, window, cx)
                    })),
            )
            .child(
                tool("toolbar-last", texts::last())
                    .icon(IconName::ChevronLast)
                    .disabled(at_end)
                    .on_click(Self::on_free(cx, |this, window, cx| {
                        this.go(Session::last, window, cx)
                    })),
            )
            .child(
                tool("toolbar-goto", texts::go_to_button())
                    .icon(IconName::Hash)
                    .disabled(total == 0)
                    .on_click(Self::on_free(cx, Self::ask_for_image)),
            )
            .child(
                tool("toolbar-info", texts::info_button())
                    .icon(IconName::Info)
                    .on_click(Self::on_free(cx, Self::toggle_info)),
            );
        Some(tools)
    }

    fn file_tools(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        self.session.folder()?;
        if self.outside.is_some() {
            let leave = trash_button(texts::leave_trash(), true)
                .on_click(Self::on_free(cx, Self::close_trash));
            return Some(div().child(leave));
        }
        if self.session.is_trash() {
            return None;
        }
        let is_packing = self.is_packing();
        let text = |text| {
            if is_packing {
                texts::no_move_while_packing()
            } else {
                text
            }
        };
        let tools = div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                tool("toolbar-delete", text(texts::delete_image_button()))
                    .icon(IconName::ImageMinus)
                    .disabled(is_packing || self.current().is_none())
                    .on_click(Self::on_free(cx, Self::ask_to_delete)),
            )
            .child(
                tool("toolbar-restore", text(texts::restore_last()))
                    .icon(IconName::RotateCcw)
                    .disabled(is_packing || self.deleted.is_empty())
                    .on_click(Self::on_free(cx, Self::restore_last)),
            )
            .child(
                trash_button(texts::open_trash(), false)
                    .on_click(Self::on_free(cx, Self::open_trash)),
            );
        Some(tools)
    }
}

pub fn tool(id: &'static str, text: impl Into<SharedString>) -> Button {
    let text = text.into();
    Button::new(id)
        .ghost()
        .tooltip(text.clone())
        .accessibility_label(text)
}

fn trash_button(text: &'static str, is_on: bool) -> Button {
    tool("toolbar-trash", text)
        .icon(IconName::Trash)
        .selected(is_on)
        .toggled(is_on)
}
