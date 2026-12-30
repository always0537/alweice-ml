//! Every text of this crate that is on the screen, in each language.

use ml_ui::{plural, text, text_format, with_key};

pub fn attributes() -> &'static str {
    text("圖片屬性", "Image attributes")
}

pub fn description() -> &'static str {
    text(
        "替整張圖片選擇屬性",
        "Choose attributes for the whole image",
    )
}

pub fn plates_found() -> &'static str {
    text("找到 plate.names", "plate.names found")
}

pub fn plates_missing() -> &'static str {
    text("找不到 plate.names", "plate.names not found")
}

pub fn reading() -> &'static str {
    text("讀取中…", "Reading…")
}

pub fn plates_unreadable() -> &'static str {
    text(
        "讀不到 plate.names，不能標記。請重新開啟資料夾。",
        "plate.names cannot be read, so nothing can be labeled. Open the folder again.",
    )
}

pub fn other_characters() -> &'static str {
    text(
        "標註檔的內容有 0 和 1 以外的字，這張圖片不能標記。",
        "The label file has characters other than 0 and 1. This image cannot be labeled.",
    )
}

pub fn not_text() -> &'static str {
    text(
        "標註檔不是 UTF-8 文字，讀不到內容，這張圖片不能標記。",
        "The label file is not UTF-8 text, so its content cannot be read. This image cannot be labeled.",
    )
}

pub fn unreadable() -> &'static str {
    text(
        "讀不到標註檔（可能被其他程式鎖住，或沒有權限），這張圖片不能標記。",
        "The label file cannot be read. Another program may have locked it, or you may not have permission. This image cannot be labeled.",
    )
}

pub fn read_only() -> &'static str {
    text(
        "這是已刪除圖片的資料夾，只能看，不能編輯。",
        "This folder holds deleted images. You can look at them, but not edit them.",
    )
}

pub const SINGLE: &str = "SINGLE";
pub const MULTIPLE: &str = "MULTI";

pub fn undo() -> &'static str {
    text("復原 (Ctrl+Z)", "Undo (Ctrl+Z)")
}

pub fn redo() -> &'static str {
    text("重做 (Ctrl+Y)", "Redo (Ctrl+Y)")
}

pub fn clear(key: Option<&str>) -> String {
    with_key(text("清除屬性選擇", "Clear the chosen options"), key)
}

pub fn open_filter() -> &'static str {
    text("開啟屬性篩選面板 (F)", "Open the attribute filter (F)")
}

pub fn close_filter() -> &'static str {
    text("關閉屬性篩選面板 (F)", "Close the attribute filter (F)")
}

pub fn filter() -> &'static str {
    text("屬性篩選", "Attribute filter")
}

pub fn clear_filter() -> &'static str {
    text("清除全部篩選條件", "Clear all filter conditions")
}

pub fn status() -> &'static str {
    text("標註狀態", "Label status")
}

pub fn any_status() -> &'static str {
    text("不限", "Any")
}

pub fn labeled() -> &'static str {
    text("已標註", "Labeled")
}

pub fn unlabeled() -> &'static str {
    text("未標註", "Unlabeled")
}

pub fn any() -> &'static str {
    text("不指定", "Any")
}

pub fn has() -> &'static str {
    text("必須有此屬性", "Must have this attribute")
}

pub fn has_not() -> &'static str {
    text("必須沒有此屬性", "Must not have this attribute")
}

pub fn statistics() -> &'static str {
    text("圖片屬性統計", "Attribute statistics")
}

pub fn choice_total() -> &'static str {
    text("紀錄總數", "Total choices")
}

pub fn images_per_hour() -> &'static str {
    text("圖片 / 小時", "Images / hour")
}

pub fn images_with_choice() -> &'static str {
    text("已選圖片", "Images with a choice")
}

pub fn choices() -> &'static str {
    text("勾選次數", "Times chosen")
}

pub fn image_total(count: usize) -> String {
    let images = plural(count, "image", "images");
    text_format!("{count} 張圖片", "{count} {images}")
}

pub fn found(count: usize) -> String {
    let matches = plural(count, "match", "matches");
    text_format!("命中 {count}", "{count} {matches}")
}

pub fn reading_labels(read: usize, all: usize) -> String {
    text_format!(
        "正在讀取標註 {read} / {all}",
        "Reading labels {read} / {all}"
    )
}

pub fn broken_plates_do_not_fit(line: usize) -> String {
    text_format!(
        "plate.names 第 {line} 行的格式不對",
        "Line {line} of plate.names is not in the right format"
    )
}

pub fn broken_plates(line: usize) -> String {
    text_format!(
        "plate.names 第 {line} 行的格式不對，不能標記。請修正後重新開啟資料夾。",
        "Line {line} of plate.names is not in the right format, so nothing can be labeled. Correct it and open the folder again."
    )
}

pub fn wrong_length(expected: usize, found: usize) -> String {
    let characters = plural(expected, "character", "characters");
    text_format!(
        "標註檔的長度跟 plate.names 不符：應該有 {expected} 個字，實際有 {found} 個字。這張圖片不能標記。",
        "The length of the label file does not match plate.names: it should have {expected} {characters}, but has {found}. This image cannot be labeled."
    )
}

pub fn plate_count(count: usize) -> String {
    let groups = plural(count, "group", "groups");
    text_format!("{count} 組", "{count} {groups}")
}
