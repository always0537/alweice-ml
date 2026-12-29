//! Every text on the screen, so that another language only changes this file.

pub const LOADING: &str = "正在載入圖片…";

pub fn unreadable(name: &str) -> String {
    format!("{name}\n無法顯示這張圖片")
}
