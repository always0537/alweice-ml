//! Every text on the screen, so that another language only changes this file.

#[cfg(test)]
mod tests;

use std::path::Path;
use std::time::Duration;

use ml_files::ImageFile;

pub const LOADING: &str = "正在載入圖片…";

pub const SHOW_LEFT_PANEL: &str = "顯示縮圖面板";
pub const HIDE_LEFT_PANEL: &str = "隱藏縮圖面板";
pub const SHOW_RIGHT_PANEL: &str = "顯示標註面板";
pub const HIDE_RIGHT_PANEL: &str = "隱藏標註面板";
pub const OPEN_FOLDER: &str = "開啟資料夾 (Ctrl+O)";
pub const FIRST: &str = "第一張 (Home)";
pub const PREVIOUS: &str = "上一張 (←)";
pub const NEXT: &str = "下一張 (→)";
pub const LAST: &str = "最後一張 (End)";
pub const GO_TO_BUTTON: &str = "跳轉 (Ctrl+F)";
pub const INFO: &str = "圖片資訊 (I)";
pub const SWITCH_MODE: &str = "切換工作模式";
pub const FIT: &str = "符合視窗大小";

pub const IMAGE_LIST: &str = "圖片列表";
pub const FILTERED_LIST: &str = "篩選結果";
pub const NO_FOLDER_IN_LIST: &str = "尚未開啟資料夾";
pub const NO_FOLDER: &str = "請先開啟圖片資料夾";
pub const NO_IMAGES: &str = "資料夾內沒有圖片";
pub const NO_DELETED_IMAGES: &str = "沒有刪除的圖片";
pub const NO_MATCHES: &str = "篩選結果為空";

pub const SCANNING: &str = "正在掃描資料夾...";
pub const CANCEL: &str = "取消";
pub const CONFIRM: &str = "確定";
pub const CHOOSE_MODE: &str = "選擇工作模式";
pub const GO_TO: &str = "跳轉";

pub const NOT_SAVED: &str = "這些檔案沒有存成功：";
pub const CLOSE_UNSAVED: &str = "還有檔案沒有存成功";
pub const CLOSE_UNSAVED_WARNING: &str = "現在關閉會失去這些檔案最後的修改。";
pub const RETRY: &str = "重試";
pub const DISCARD_AND_CLOSE: &str = "放棄並關閉";

pub const DELETE_IMAGE_BUTTON: &str = "刪除目前圖片 (Delete)";
pub const DELETE_IMAGE: &str = "刪除目前圖片";
pub const DELETE: &str = "刪除";
pub const RESTORE_IMAGE: &str = "復原此圖片";
pub const RESTORE_LAST: &str = "還原上一次刪除";
pub const OPEN_TRASH: &str = "瀏覽 .deleted 資料夾";
pub const LEAVE_TRASH: &str = "離開 .deleted 檢視";
pub const TRY_IN_TRASH: &str = "可以按「瀏覽 .deleted 資料夾」處理。";

pub const PACK: &str = "打包當前資料夾為 ZIP";
pub const SAVING: &str = "正在存檔…";
pub const PACKING: &str = "打包中…";
pub const CANCEL_PACKING: &str = "取消打包";
pub const NO_MOVE_WHILE_PACKING: &str = "打包中不能刪除或還原圖片";
pub const REPLACE_FILE: &str = "取代檔案";
pub const REPLACE: &str = "取代";
pub const NOT_PACKED_UNSAVED: &str = "這些檔案沒有存成功，所以沒有打包：";
pub const PACKING_CANCELLED: &str = "已取消打包";
pub const CLOSE_PACKING: &str = "還在打包";
pub const CLOSE_PACKING_WARNING: &str = "現在關閉會取消打包，不會留下沒做完的檔案。";
pub const GO_ON_PACKING: &str = "繼續打包";
pub const CANCEL_PACKING_AND_CLOSE: &str = "取消打包並關閉";

pub const IMAGE_TOTAL: &str = "圖片總數";
pub const TIME_SPENT: &str = "總耗時";
pub const NO_DATA: &str = "無數據";
pub const CLOSE: &str = "關閉";

pub const START_OVER: &str = "改用這個格式";
pub const START_OVER_WARNING: &str =
    "標註檔原本的內容會被換掉，而且不能用復原救回。還沒編輯之前，檔案不會變。";

/// `listed` of `all` images are in the list. A filter is on when that is not all.
pub fn list_title(listed: usize, all: usize) -> &'static str {
    if listed < all {
        FILTERED_LIST
    } else {
        IMAGE_LIST
    }
}

pub fn image_count(listed: usize, all: usize) -> String {
    if listed < all {
        format!("{listed} 張 / {all} 張")
    } else {
        format!("{all} 張")
    }
}

/// `place` counts from 1 and is `None` without a current image.
pub fn position(place: Option<usize>, total: usize) -> String {
    let number = place.unwrap_or(0);
    format!("{number} / {total}")
}

pub fn image_numbers(total: usize) -> String {
    format!("1 – {total}")
}

pub fn out_of(total: usize) -> String {
    format!("/ {total}")
}

pub fn images_found(count: usize) -> String {
    format!("已找到 {count} 張圖片")
}

pub fn folder_not_found(folder: &Path) -> String {
    format!("找不到資料夾：{}", folder.display())
}

pub fn folder_unreadable(folder: &Path) -> String {
    format!("無法讀取資料夾：{}", folder.display())
}

pub fn suggested(reason: &str) -> String {
    format!("建議：{reason}")
}

pub fn not_usable(missing: &str) -> String {
    format!("不能使用：{missing}")
}

pub fn lost_mode(reason: &str) -> String {
    format!("上次的工作模式不能用了：{reason}")
}

pub fn labels_look_wrong(mode: &str) -> String {
    format!("標註檔的格式跟「{mode}」不同，可能選錯工作模式")
}

pub fn more_files(count: usize) -> String {
    format!("還有 {count} 個")
}

pub fn delete_image(name: &str) -> String {
    format!("確定要刪除「{name}」嗎？圖片會移到 .deleted 資料夾，可以用「還原上一次刪除」復原。")
}

pub fn not_deleted_unsaved(label: &Path) -> String {
    format!("標註存不進去，所以沒有刪除圖片：{}", label.display())
}

pub fn not_deleted(file: &Path) -> String {
    format!(
        "沒有刪除，因為這個檔案搬不動，可能正被其他程式使用：{}",
        file.display()
    )
}

pub fn not_restored_unsaved(label: &Path) -> String {
    format!("標註存不進去，所以沒有還原圖片：{}", label.display())
}

pub fn not_restored(file: &Path) -> String {
    format!(
        "沒有還原，因為這個檔案搬不動，可能不見了或正被其他程式使用：{}",
        file.display()
    )
}

pub fn not_restored_file_exists(file: &Path) -> String {
    format!("沒有還原，因為原本的位置已經有檔案：{}", file.display())
}

pub fn kept_label(name: &str) -> String {
    format!("已還原「{name}」，沿用現在的標註，.deleted 裡的標註檔留著。")
}

pub fn replace_file(name: &str) -> String {
    format!("「{name}」已經存在，要取代它嗎？")
}

pub fn packing(done: usize, total: usize) -> String {
    format!("打包中 {done} / {total}")
}

pub fn packed(count: usize) -> String {
    format!("已打包 {count} 個檔案")
}

pub fn not_packed(file: &Path, reason: &str) -> String {
    format!("打包失敗：{}\n{reason}", file.display())
}

pub fn unreadable(name: &str) -> String {
    format!("{name}\n無法顯示這張圖片")
}

pub fn info(file: &ImageFile, (width, height): (u32, u32), brightness: u16) -> String {
    let name = &file.name;
    let size = file_size(file.bytes);
    format!("{name}\n{width} × {height} px\n{size}\n亮度 {brightness}%")
}

/// `size` is `None` while it is not known.
pub fn image_details(file: &ImageFile, size: Option<(u32, u32)>) -> String {
    let name = &file.name;
    let size = size.map_or(String::new(), |(width, height)| {
        format!("{width} × {height}\n")
    });
    format!("{name}\n{size}{}", file_size(file.bytes))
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

pub fn still_reading(read: usize, all: usize) -> String {
    format!("正在讀取標註 {read} / {all}，下面的數字還會變")
}

pub fn uncounted(images: usize) -> String {
    format!("{images} 張圖有內容沒有算進去：不是這個模式的格式、讀不到，或有不能顯示的行。")
}

/// Hours, minutes and whole seconds.
pub fn time(time: Duration) -> String {
    let seconds = time.as_secs();
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    format!("{hours:02}:{minutes:02}:{:02}", seconds % 60)
}

/// After a few minutes the rate still says nothing.
pub fn per_hour(count: usize, time: Duration) -> String {
    const HOUR: u128 = 3_600_000;
    const MIN_TIME: Duration = Duration::from_secs(5 * 60);
    if time < MIN_TIME {
        return "—".to_string();
    }
    rounded(count as u128 * HOUR, time.as_millis()).to_string()
}

/// `format!` alone would round 12.25 down to 12.2, because it rounds half to even.
pub fn percent(part: usize, whole: usize) -> String {
    let tenths = if whole == 0 {
        0
    } else {
        rounded(part as u128 * 1000, whole as u128)
    };
    format!("{}.{}%", tenths / 10, tenths % 10)
}

/// The quotient, where a half is rounded up.
fn rounded(dividend: u128, divisor: u128) -> u128 {
    (dividend * 2 + divisor) / (divisor * 2)
}
