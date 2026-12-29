use gpui_kit::component::WindowExt;
use gpui_kit::component::notification::{Notification, NotificationType};
use gpui_kit::prelude::*;
use gpui_kit::{App, SharedString, TestSupportExt, Window, div};

/// The folder cannot be opened.
pub struct FolderNotice;

/// The labels are in the format of another mode.
pub struct LabelsNotice;

/// Stays until the user closes it. Replaces an earlier notice of the same kind.
pub fn show<Kind: 'static>(
    id: &'static str,
    type_: NotificationType,
    text: String,
    window: &mut Window,
    cx: &mut App,
) {
    let text = SharedString::from(text);
    let notice = Notification::new()
        .id::<Kind>()
        .with_type(type_)
        .autohide(false)
        // Tests cannot find the text given to `message`.
        .content(move |_, _, _| {
            div()
                .id(id)
                .aria_label(text.clone())
                .text_sm()
                .child(text.clone())
                .test_support()
                .into_any_element()
        });
    window.push_notification(notice, cx);
}

pub fn clear(window: &mut Window, cx: &mut App) {
    window.remove_notification::<FolderNotice>(cx);
    window.remove_notification::<LabelsNotice>(cx);
}
