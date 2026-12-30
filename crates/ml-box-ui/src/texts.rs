//! Every text of this crate that is on the screen, in each language.

use ml_ui::keys::fixed_label;
use ml_ui::{plural, text, text_format, with_key};

use crate::settings::{Problem, User};

pub fn list() -> &'static str {
    text("標註列表", "Labels")
}

pub fn clear_button(key: Option<&str>) -> String {
    with_key(text("清除全部標註", "Clear all labels"), key)
}

pub fn reading() -> &'static str {
    text("讀取中…", "Reading…")
}

pub fn no_boxes() -> &'static str {
    text("此圖片尚無標註", "This image has no labels yet")
}

pub fn not_boxes() -> &'static str {
    text(
        "標註檔的內容不是框，這張圖片不能編輯。",
        "The content of the label file is not boxes. This image cannot be edited.",
    )
}

pub fn not_text() -> &'static str {
    text(
        "標註檔不是 UTF-8 文字，讀不到內容，這張圖片不能編輯。",
        "The label file is not UTF-8 text, so its content cannot be read. This image cannot be edited.",
    )
}

pub fn unreadable() -> &'static str {
    text(
        "讀不到標註檔（可能被其他程式鎖住，或沒有權限），這張圖片不能編輯。",
        "The label file cannot be read. Another program may have locked it, or you may not have permission. This image cannot be edited.",
    )
}

pub fn read_only() -> &'static str {
    text(
        "這是已刪除圖片的資料夾，只能看，不能編輯。",
        "This folder holds deleted images. You can look at them, but not edit them.",
    )
}

pub fn overlap() -> &'static str {
    text(
        "與其他框重疊 (IoU > 0.8)",
        "Overlaps another box (IoU > 0.8)",
    )
}

pub fn change_class() -> &'static str {
    text("更換類別", "Change the class")
}

pub fn delete() -> &'static str {
    text("刪除", "Delete")
}

pub fn statistics() -> &'static str {
    text("統計", "Statistics")
}

pub fn clear_title() -> &'static str {
    text("清除全部標註", "Clear all labels")
}

pub fn clear_question() -> &'static str {
    text(
        "確定要刪除此圖片的所有標註框嗎？可以用復原 (Ctrl+Z) 救回。",
        "Delete all boxes in this image? Undo (Ctrl+Z) can bring them back.",
    )
}

pub fn clear() -> &'static str {
    text("清除", "Clear")
}

pub const REDACT: &str = "REDACT";
pub fn redact_hint() -> &'static str {
    text("遮蔽", "Redaction")
}

pub fn choose_class() -> &'static str {
    text("選擇標註類別", "Choose a class")
}

pub fn search_class() -> &'static str {
    text("搜尋或新增類別...", "Search or add a class…")
}

pub fn close() -> &'static str {
    text("關閉", "Close")
}

pub fn class_disabled() -> &'static str {
    text("這個類別已停用", "This class is turned off")
}

pub fn no_class_found() -> &'static str {
    text("沒有符合的類別", "No matching class")
}

pub fn classes_unreadable() -> &'static str {
    text(
        "無法讀取 class.name，不能新增類別",
        "class.name cannot be read, so no class can be added",
    )
}

pub fn classes_changed() -> &'static str {
    text(
        "class.name 已經被改過，請重新開啟資料夾",
        "class.name was changed. Open the folder again.",
    )
}

pub fn class_settings() -> &'static str {
    text("類別設定", "Class settings")
}

pub fn class_settings_unreadable() -> &'static str {
    text(
        "無法讀取類別設定，請重新開啟資料夾",
        "The class settings cannot be read. Open the folder again.",
    )
}

pub fn class_settings_hint() -> &'static str {
    text("單鍵 = 快捷鍵", "Single key = shortcut")
}

pub fn enable_all() -> &'static str {
    text("全選", "All")
}

pub fn disable_all() -> &'static str {
    text("全不選", "None")
}

pub fn no_classes() -> &'static str {
    text("尚無類別", "No classes yet")
}

pub const NO_SHORTCUT: &str = "—";
pub fn shortcut_problem(problem: Problem) -> String {
    let taken = |user| match user {
        User::Fixed(key) => {
            let label = fixed_label(key).unwrap_or_default();
            text_format!("這個按鍵固定是「{label}」", "This key is always “{label}”")
        }
        User::Command(command) => {
            let label = command.label();
            text_format!("這個按鍵已經是「{label}」", "This key is already “{label}”")
        }
    };
    match problem {
        Problem::Refused(user) => taken(user),
        Problem::NoEffect(user) => {
            let taken = taken(user);
            text_format!(
                "{taken}，這個類別的快捷鍵沒有作用",
                "{taken}, so the shortcut of this class does nothing"
            )
        }
        Problem::Replaces(command) => {
            let label = command.label();
            text_format!("「{label}」會沒有作用", "“{label}” will not work")
        }
    }
}

pub fn save() -> &'static str {
    text("儲存", "Save")
}

pub fn cancel() -> &'static str {
    text("取消", "Cancel")
}

pub fn undo() -> &'static str {
    text("復原 (Ctrl+Z)", "Undo (Ctrl+Z)")
}

pub fn redo() -> &'static str {
    text("重做 (Ctrl+Y)", "Redo (Ctrl+Y)")
}

pub fn all_visible() -> &'static str {
    text("標籤可見性 (H)：全顯示", "Label visibility (H): show all")
}

pub fn only_boxes() -> &'static str {
    text("標籤可見性 (H)：僅框", "Label visibility (H): boxes only")
}

pub fn all_hidden() -> &'static str {
    text("標籤可見性 (H)：全隱藏", "Label visibility (H): hide all")
}

pub fn crosshair() -> &'static str {
    text("十字準線 (G)", "Crosshair (G)")
}

pub fn erase(key: Option<&str>) -> String {
    with_key(text("範圍刪除模式", "Delete boxes in an area"), key)
}

pub fn characters_on() -> &'static str {
    text(
        "字元快捷鍵 (Ctrl+T)：開啟",
        "Character shortcuts (Ctrl+T): on",
    )
}

pub fn characters_paused() -> &'static str {
    text(
        "字元快捷鍵 (Ctrl+T)：暫停",
        "Character shortcuts (Ctrl+T): paused",
    )
}

pub fn drawing_class() -> &'static str {
    text("點擊更改繪製類別", "Click to change the class of new boxes")
}

pub fn filter() -> &'static str {
    text("依類別篩選", "Filter by class")
}

pub fn all_images() -> &'static str {
    text("全部", "All")
}

pub fn unlabeled() -> &'static str {
    text("無標註", "No labels")
}

pub fn folder_statistics() -> &'static str {
    text("專案物件統計", "Object statistics")
}

pub fn total_objects() -> &'static str {
    text("物件總計", "Objects")
}

pub fn objects_per_hour() -> &'static str {
    text("平均 / 小時", "Average / hour")
}

pub fn class_column() -> &'static str {
    text("類別名稱", "Class")
}

pub fn count_column() -> &'static str {
    text("數量 / 比例", "Count / share")
}

pub fn no_objects() -> &'static str {
    text("尚未偵測到任何標註物件", "No labeled objects yet")
}

pub fn object_count(count: usize) -> String {
    let objects = plural(count, "object", "objects");
    text_format!("{count} 個物件", "{count} {objects}")
}

/// Of the whole folder. The count can still grow while labels are read.
pub fn object_total(count: usize, is_reading: bool) -> String {
    let more = if is_reading { "…" } else { "" };
    format!("{}{more}", object_count(count))
}

pub fn class_count(count: usize) -> String {
    let classes = plural(count, "class", "classes");
    text_format!("{count} 類別", "{count} {classes}")
}

pub fn hidden_lines(count: usize) -> String {
    let lines = plural(count, "line", "lines");
    text_format!(
        "有 {count} 行沒有顯示：不是框，或超出圖片。存檔時會原樣保留。",
        "{count} {lines} not shown: not a box, or outside the image. Saving keeps this part of the file as it is."
    )
}

pub fn add_class(name: &str) -> String {
    text_format!("新增「{name}」", "Add “{name}”")
}

pub fn class_number(class: u32) -> String {
    format!("#{class}")
}

/// How many items of the filter are chosen.
pub fn chosen(count: usize) -> String {
    text_format!("已選 {count} 項", "{count} selected")
}

pub fn reading_labels(read: usize, all: usize) -> String {
    text_format!(
        "正在讀取標註 {read} / {all}",
        "Reading labels {read} / {all}"
    )
}

/// For a class that is not in the list.
pub fn unnamed_class(class: u32) -> String {
    format!("Class {class}")
}
