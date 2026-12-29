//! Every text on the screen, so that another language only changes this file.

#[cfg(test)]
mod tests;

use ml_files::ImageFile;

pub const LOADING: &str = "正在載入圖片…";

pub fn unreadable(name: &str) -> String {
    format!("{name}\n無法顯示這張圖片")
}

pub fn info(file: &ImageFile, (width, height): (u32, u32), brightness: u16) -> String {
    let name = &file.name;
    let size = file_size(file.bytes);
    format!("{name}\n{width} × {height} px\n{size}\n亮度 {brightness}%")
}

pub fn file_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    match bytes {
        ..KB => format!("{bytes} B"),
        KB..MB => format!("{:.1} KB", bytes as f64 / KB as f64),
        _ => format!("{:.1} MB", bytes as f64 / MB as f64),
    }
}
