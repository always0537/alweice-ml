use std::sync::Arc;

use gpui_kit::{App, RenderImage};
use image::{Frame, RgbaImage};
use ml_image::Picture;

/// A picture that GPUI can draw.
pub struct Loaded {
    pub image: Arc<RenderImage>,
    /// The size in the file. The image itself may have been scaled down.
    pub original: (u32, u32),
}

impl Loaded {
    pub fn new(picture: Picture) -> Option<Self> {
        // `RenderImage` holds BGRA in a type named after RGBA.
        let buffer = RgbaImage::from_raw(picture.width, picture.height, picture.bgra)?;
        Some(Self {
            image: Arc::new(RenderImage::new(vec![Frame::new(buffer)])),
            original: picture.original,
        })
    }
}

pub fn drop_pictures(pictures: impl IntoIterator<Item = Loaded>, cx: &mut App) {
    for picture in pictures {
        cx.drop_image(picture.image, None);
    }
}
