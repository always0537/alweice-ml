//! Every text on the screen, so that another language only changes this file.

pub const LIST: &str = "標註列表";
pub const CLEAR_BUTTON: &str = "清除全部標註 (U)";
pub const READING: &str = "讀取中…";
pub const NO_BOXES: &str = "此圖片尚無標註";
pub const NOT_BOXES: &str = "標註檔的內容不是框，這張圖片不能編輯。";
pub const NOT_TEXT: &str = "標註檔不是 UTF-8 文字，讀不到內容，這張圖片不能編輯。";
pub const UNREADABLE: &str = "讀不到標註檔（可能被其他程式鎖住，或沒有權限），這張圖片不能編輯。";
pub const READ_ONLY: &str = "這是已刪除圖片的資料夾，只能看，不能編輯。";
pub const OVERLAP: &str = "與其他框重疊 (IoU > 0.8)";
pub const CHANGE_CLASS: &str = "更換類別";
pub const DELETE: &str = "刪除";
pub const STATISTICS: &str = "統計";

pub const CLEAR_TITLE: &str = "清除全部標註";
pub const CLEAR_QUESTION: &str = "確定要刪除此圖片的所有標註框嗎？可以用復原 (Ctrl+Z) 救回。";
pub const CLEAR: &str = "清除";

pub const REDACT: &str = "REDACT";
pub const REDACT_HINT: &str = "遮蔽";
pub const CHOOSE_CLASS: &str = "選擇標註類別";
pub const SEARCH_CLASS: &str = "搜尋或新增類別...";
pub const CLOSE: &str = "關閉";
pub const CLASS_DISABLED: &str = "這個類別已停用";
pub const NO_CLASS_FOUND: &str = "沒有符合的類別";
pub const CLASSES_UNREADABLE: &str = "無法讀取 class.name，不能新增類別";
pub const CLASSES_CHANGED: &str = "class.name 已經被改過，請重新開啟資料夾";

pub const CLASS_SETTINGS: &str = "類別設定";
pub const CLASS_SETTINGS_UNREADABLE: &str = "無法讀取類別設定，請重新開啟資料夾";
pub const CLASS_SETTINGS_HINT: &str = "單鍵 = 快捷鍵";
pub const ENABLE_ALL: &str = "全選";
pub const DISABLE_ALL: &str = "全不選";
pub const NO_CLASSES: &str = "尚無類別";
pub const NO_SHORTCUT: &str = "—";
pub const KEY_TAKEN: &str = "這個按鍵已經有別的功能";
pub const SAVE: &str = "儲存";
pub const CANCEL: &str = "取消";

pub const UNDO: &str = "復原 (Ctrl+Z)";
pub const REDO: &str = "重做 (Ctrl+Y)";
pub const ALL_VISIBLE: &str = "標籤可見性 (H)：全顯示";
pub const ONLY_BOXES: &str = "標籤可見性 (H)：僅框";
pub const ALL_HIDDEN: &str = "標籤可見性 (H)：全隱藏";
pub const CROSSHAIR: &str = "十字準線 (G)";
pub const ERASE: &str = "範圍刪除模式 (E)";
pub const CHARACTERS_ON: &str = "字元快捷鍵 (Ctrl+T)：開啟";
pub const CHARACTERS_PAUSED: &str = "字元快捷鍵 (Ctrl+T)：暫停";
pub const DRAWING_CLASS: &str = "點擊更改繪製類別";

pub const FILTER: &str = "依類別篩選";
pub const ALL_IMAGES: &str = "全部";
pub const UNLABELED: &str = "無標註";

pub const FOLDER_STATISTICS: &str = "專案物件統計";
pub const OBJECT_TOTAL: &str = "物件總計";
pub const OBJECTS_PER_HOUR: &str = "平均 / 小時";
pub const CLASS_COLUMN: &str = "類別名稱";
pub const COUNT_COLUMN: &str = "數量 / 比例";
pub const NO_OBJECTS: &str = "尚未偵測到任何標註物件";

pub fn object_count(count: usize) -> String {
    format!("{count} 個物件")
}

/// Of the whole folder. The count can still grow while labels are read.
pub fn object_total(count: usize, is_reading: bool) -> String {
    let more = if is_reading { "…" } else { "" };
    format!("{}{more}", object_count(count))
}

pub fn class_count(count: usize) -> String {
    format!("{count} 類別")
}

pub fn hidden_lines(count: usize) -> String {
    format!("有 {count} 行沒有顯示：不是框，或超出圖片。存檔時會原樣保留。")
}

pub fn add_class(name: &str) -> String {
    format!("新增「{name}」")
}

pub fn class_number(class: u32) -> String {
    format!("#{class}")
}

/// How many items of the filter are chosen.
pub fn chosen(count: usize) -> String {
    format!("已選 {count} 項")
}

pub fn reading_labels(read: usize, all: usize) -> String {
    format!("正在讀取標註 {read} / {all}")
}

/// For a class that is not in the list.
pub fn unnamed_class(class: u32) -> String {
    format!("Class {class}")
}
