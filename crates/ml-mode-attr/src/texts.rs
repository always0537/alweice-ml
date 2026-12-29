//! Every text on the screen, so that another language only changes this file.

pub const ATTRIBUTES: &str = "圖片屬性";
pub const DESCRIPTION: &str = "替整張圖片選擇屬性";
pub const PLATES_FOUND: &str = "找到 plate.names";
pub const PLATES_MISSING: &str = "找不到 plate.names";

pub const READING: &str = "讀取中…";
pub const PLATES_UNREADABLE: &str = "讀不到 plate.names，不能標記。請重新開啟資料夾。";
pub const OTHER_CHARACTERS: &str = "標註檔的內容有 0 和 1 以外的字，這張圖片不能標記。";
pub const NOT_TEXT: &str = "標註檔不是 UTF-8 文字，讀不到內容，這張圖片不能標記。";
pub const UNREADABLE: &str = "讀不到標註檔（可能被其他程式鎖住，或沒有權限），這張圖片不能標記。";
pub const READ_ONLY: &str = "這是已刪除圖片的資料夾，只能看，不能編輯。";

pub const SINGLE: &str = "SINGLE";
pub const MULTIPLE: &str = "MULTI";

pub const UNDO: &str = "復原 (Ctrl+Z)";
pub const REDO: &str = "重做 (Ctrl+Y)";
pub const CLEAR: &str = "清除屬性選擇 (U)";

pub fn broken_plates_do_not_fit(line: usize) -> String {
    format!("plate.names 第 {line} 行的格式不對")
}

pub fn broken_plates(line: usize) -> String {
    format!("plate.names 第 {line} 行的格式不對，不能標記。請修正後重新開啟資料夾。")
}

pub fn wrong_length(expected: usize, found: usize) -> String {
    format!(
        "標註檔的長度跟 plate.names 不符：應該有 {expected} 個字，實際有 {found} 個字。這張圖片不能標記。"
    )
}

pub fn plate_count(count: usize) -> String {
    format!("{count} 組")
}
