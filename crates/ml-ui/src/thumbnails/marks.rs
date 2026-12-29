//! What a thumbnail shows of the label.

use gpui_kit::component::ActiveTheme;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, FontWeight, ObjectFit, Pixels, SharedString, TestSupportExt, canvas, div, px,
    relative, size,
};

use crate::mode_view::{Badge, MarkBox};

const DOT: Pixels = px(8.0);
const BADGE_MARGIN: Pixels = px(2.0);

/// Fills the area of the picture. `image` is the size in the file.
pub fn boxes(index: usize, boxes: Vec<MarkBox>, image: (u32, u32)) -> impl IntoElement {
    canvas(
        move |area, window, cx| {
            // Where the picture really is in the area is only known after layout.
            let image = size(image.0.into(), image.1.into());
            let picture = ObjectFit::Contain.get_bounds(area, image);
            let mut layer = div()
                .relative()
                .w(picture.size.width)
                .h(picture.size.height)
                .overflow_hidden()
                .children(
                    boxes
                        .iter()
                        .enumerate()
                        .map(|(number, mark)| outline(index, number, mark)),
                )
                .into_any_element();
            layer.prepaint_as_root(picture.origin, picture.size.map(Into::into), window, cx);
            layer
        },
        |_, mut layer, window, cx| layer.paint(window, cx),
    )
    .absolute()
    .size_full()
}

fn outline(index: usize, number: usize, mark: &MarkBox) -> impl IntoElement {
    div()
        .id(SharedString::from(format!(
            "thumbnail-box-{index}-{number}"
        )))
        .absolute()
        .left(relative(mark.left))
        .top(relative(mark.top))
        .w(relative(mark.width))
        .h(relative(mark.height))
        .border_1()
        .border_color(mark.color)
        .test_support()
}

/// In the corner of the area of the picture.
pub fn badge(index: usize, badge: Badge, cx: &App) -> Option<AnyElement> {
    let corner = div().absolute().right(BADGE_MARGIN).bottom(BADGE_MARGIN);
    let theme = cx.theme();
    match badge {
        Badge::None => None,
        Badge::Empty => Some(
            corner
                .id(("thumbnail-empty", index))
                .size(DOT)
                .rounded_full()
                .bg(theme.muted_foreground)
                .test_support()
                .into_any_element(),
        ),
        Badge::Count(count) => {
            let count = SharedString::from(count.to_string());
            Some(
                corner
                    .id(("thumbnail-badge", index))
                    .aria_label(count.clone())
                    .px_1()
                    .rounded_sm()
                    .bg(theme.primary)
                    .text_color(theme.primary_foreground)
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .child(count)
                    .test_support()
                    .into_any_element(),
            )
        }
    }
}
