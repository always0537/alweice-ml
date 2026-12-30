use gpui_kit::component::WindowExt;
use gpui_kit::component::notification::{Notification, NotificationType};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, SharedString, TestSupportExt, Window, div};

/// The folder cannot be opened.
pub struct FolderNotice;

/// The labels are in the format of another mode.
pub struct LabelsNotice;

/// About the image that was moved last, or was not.
struct MoveNotice;

/// How packing a folder ended.
struct PackNotice;

/// A newer version of the app.
struct UpdateNotice;

/// Some files could not be saved.
struct FailedSavesNotice;

/// Stays until the user closes it. Replaces an earlier notice of the same kind. `text`
/// is called each time the notice is drawn, so that it follows the language.
pub fn show<Kind: 'static>(
    id: &'static str,
    type_: NotificationType,
    text: impl Fn() -> String + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    window.push_notification(build::<Kind>(id, type_, text), cx);
}

/// Unlike the other notices, the user cannot close this one and `clear` leaves
/// it alone: it has to stay as long as something is not saved.
pub fn show_failed_saves(text: impl Fn() -> String + 'static, window: &mut Window, cx: &mut App) {
    let notice = build::<FailedSavesNotice>("notice-save", NotificationType::Error, text);
    window.push_notification(notice.closable(false), cx);
}

pub fn clear_failed_saves(window: &mut Window, cx: &mut App) {
    window.remove_notification::<FailedSavesNotice>(cx);
}

pub fn show_move(
    type_: NotificationType,
    text: impl Fn() -> String + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    show::<MoveNotice>("notice-move", type_, text, window, cx);
}

pub fn clear_move(window: &mut Window, cx: &mut App) {
    window.remove_notification::<MoveNotice>(cx);
}

/// Stays when another folder opens, like the packing itself.
pub fn show_pack(
    type_: NotificationType,
    text: impl Fn() -> String + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    show::<PackNotice>("notice-pack", type_, text, window, cx);
}

pub fn clear_pack(window: &mut Window, cx: &mut App) {
    window.remove_notification::<PackNotice>(cx);
}

/// `content` is called each time the notice is drawn.
pub fn show_update(
    type_: NotificationType,
    closable: bool,
    content: impl Fn(&mut App) -> AnyElement + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let notice = build_with::<UpdateNotice>(type_, content);
    window.push_notification(notice.closable(closable), cx);
}

pub fn clear_update(window: &mut Window, cx: &mut App) {
    window.remove_notification::<UpdateNotice>(cx);
}

pub fn clear(window: &mut Window, cx: &mut App) {
    clear_move(window, cx);
    window.remove_notification::<FolderNotice>(cx);
    window.remove_notification::<LabelsNotice>(cx);
}

fn build<Kind: 'static>(
    id: &'static str,
    type_: NotificationType,
    text: impl Fn() -> String + 'static,
) -> Notification {
    // Tests cannot find the text given to `message`.
    build_with::<Kind>(type_, move |_| {
        let text = SharedString::from(text());
        div()
            .id(id)
            .aria_label(text.clone())
            .text_sm()
            .child(text)
            .test_support()
            .into_any_element()
    })
}

fn build_with<Kind: 'static>(
    type_: NotificationType,
    content: impl Fn(&mut App) -> AnyElement + 'static,
) -> Notification {
    Notification::new()
        .id::<Kind>()
        .with_type(type_)
        .autohide(false)
        .content(move |_, _, cx| content(cx))
}
