//! Every text of this crate that is on the screen, in each language.

#[cfg(test)]
mod tests;

use std::path::Path;
use std::time::Duration;

use ml_files::ImageFile;
use ml_update::{Problem, Version};

use crate::keys::Command;
use crate::language::{Language, plural, text, with_key};
use crate::text_format;

pub fn loading() -> &'static str {
    text("正在載入圖片…", "Loading the image…")
}

pub fn show_left_panel() -> &'static str {
    text("顯示縮圖面板", "Show the thumbnail panel")
}

pub fn hide_left_panel() -> &'static str {
    text("隱藏縮圖面板", "Hide the thumbnail panel")
}

pub fn show_right_panel() -> &'static str {
    text("顯示標註面板", "Show the label panel")
}

pub fn hide_right_panel() -> &'static str {
    text("隱藏標註面板", "Hide the label panel")
}

pub fn open_folder() -> &'static str {
    text("開啟資料夾 (Ctrl+O)", "Open a folder (Ctrl+O)")
}

pub fn first() -> &'static str {
    text("第一張 (Home)", "First image (Home)")
}

pub fn previous(key: Option<&str>) -> String {
    with_key(command(Command::Previous), key)
}

pub fn next(key: Option<&str>) -> String {
    with_key(command(Command::Next), key)
}

pub fn last() -> &'static str {
    text("最後一張 (End)", "Last image (End)")
}

pub fn go_to_button() -> &'static str {
    text("跳轉 (Ctrl+F)", "Go to an image (Ctrl+F)")
}

pub fn info_button() -> &'static str {
    text("圖片資訊 (I)", "Image details (I)")
}

pub fn switch_mode() -> &'static str {
    text("切換工作模式", "Switch the mode")
}

pub fn fit() -> &'static str {
    text("符合視窗大小", "Fit to the window")
}

pub fn image_list() -> &'static str {
    text("圖片列表", "Images")
}

pub fn filtered_list() -> &'static str {
    text("篩選結果", "Filtered")
}

pub fn no_folder_in_list() -> &'static str {
    text("尚未開啟資料夾", "No folder is open")
}

pub fn no_folder() -> &'static str {
    text("請先開啟圖片資料夾", "Open a folder of images first")
}

pub fn no_images() -> &'static str {
    text("資料夾內沒有圖片", "No images in this folder")
}

pub fn no_deleted_images() -> &'static str {
    text("沒有刪除的圖片", "No deleted images")
}

pub fn no_matches() -> &'static str {
    text("篩選結果為空", "No images match the filter")
}

pub fn scanning() -> &'static str {
    text("正在掃描資料夾...", "Scanning the folder…")
}

pub fn cancel() -> &'static str {
    text("取消", "Cancel")
}

pub fn confirm() -> &'static str {
    text("確定", "OK")
}

pub fn choose_mode() -> &'static str {
    text("選擇工作模式", "Choose a mode")
}

pub fn go_to() -> &'static str {
    text("跳轉", "Go to")
}

pub fn not_saved() -> &'static str {
    text("這些檔案沒有存成功：", "These files could not be saved:")
}

pub fn close_unsaved() -> &'static str {
    text("還有檔案沒有存成功", "Some files are not saved")
}

pub fn close_unsaved_warning() -> &'static str {
    text(
        "現在關閉會失去這些檔案最後的修改。",
        "If you close now, the last changes to these files are lost.",
    )
}

pub fn retry() -> &'static str {
    text("重試", "Try again")
}

pub fn discard_and_close() -> &'static str {
    text("放棄並關閉", "Discard and close")
}

pub fn delete_image_button() -> &'static str {
    text("刪除目前圖片 (Delete)", "Delete this image (Delete)")
}

pub fn delete_image_title() -> &'static str {
    text("刪除目前圖片", "Delete this image")
}

pub fn delete() -> &'static str {
    text("刪除", "Delete")
}

pub fn restore_image() -> &'static str {
    text("復原此圖片", "Restore this image")
}

pub fn restore_last() -> &'static str {
    text("還原上一次刪除", "Restore the last deleted image")
}

pub fn open_trash() -> &'static str {
    text("瀏覽 .deleted 資料夾", "Show deleted images")
}

pub fn leave_trash() -> &'static str {
    text("離開 .deleted 檢視", "Leave the deleted images")
}

pub fn try_in_trash() -> &'static str {
    text(
        "可以按「瀏覽 .deleted 資料夾」處理。",
        "“Show deleted images” lets you look into it.",
    )
}

pub fn pack() -> &'static str {
    text("打包當前資料夾為 ZIP", "Pack this folder into a ZIP file")
}

pub fn saving() -> &'static str {
    text("正在存檔…", "Saving…")
}

pub fn packing() -> &'static str {
    text("打包中…", "Packing…")
}

pub fn cancel_packing() -> &'static str {
    text("取消打包", "Cancel packing")
}

pub fn no_move_while_packing() -> &'static str {
    text(
        "打包中不能刪除或還原圖片",
        "Images cannot be deleted or restored while packing",
    )
}

pub fn replace_file_title() -> &'static str {
    text("取代檔案", "Replace the file")
}

pub fn replace() -> &'static str {
    text("取代", "Replace")
}

pub fn not_packed_unsaved() -> &'static str {
    text(
        "這些檔案沒有存成功，所以沒有打包：",
        "The folder was not packed, because these files could not be saved:",
    )
}

pub fn packing_cancelled() -> &'static str {
    text("已取消打包", "Packing was cancelled")
}

pub fn still_packing() -> &'static str {
    text("還在打包", "Still packing")
}

pub fn close_packing_warning() -> &'static str {
    text(
        "現在關閉會取消打包，不會留下沒做完的檔案。",
        "If you close now, packing is cancelled. No unfinished file is left behind.",
    )
}

pub fn update_packing_warning() -> &'static str {
    text(
        "更新要先取消打包，不會留下沒做完的檔案。",
        "To update, packing has to be cancelled. No unfinished file is left behind.",
    )
}

pub fn cancel_packing_and_update() -> &'static str {
    text("取消打包並更新", "Cancel packing and update")
}

pub fn go_on_packing() -> &'static str {
    text("繼續打包", "Keep packing")
}

pub fn cancel_packing_and_close() -> &'static str {
    text("取消打包並關閉", "Cancel packing and close")
}

pub fn image_total() -> &'static str {
    text("圖片總數", "Images")
}

pub fn time_spent() -> &'static str {
    text("總耗時", "Time spent")
}

pub fn no_data() -> &'static str {
    text("無數據", "No data")
}

pub fn close() -> &'static str {
    text("關閉", "Close")
}

pub fn settings() -> &'static str {
    text("設定", "Settings")
}

pub fn settings_with_update(version: &Version) -> String {
    text_format!(
        "設定（有新版本 {version}）",
        "Settings (version {version} is available)"
    )
}

pub fn check_for_updates() -> &'static str {
    text("檢查更新", "Check for updates")
}

pub fn checking_for_updates() -> &'static str {
    text("檢查中…", "Checking…")
}

pub fn up_to_date() -> &'static str {
    text("目前為最新版本", "This is the newest version")
}

pub fn not_checked(reason: &str) -> String {
    text_format!(
        "無法檢查更新：{reason}",
        "Updates could not be checked: {reason}"
    )
}

pub fn new_version(version: &Version) -> String {
    text_format!("有新版本 {version}", "Version {version} is available")
}

pub fn update_now() -> &'static str {
    text("立即更新", "Update now")
}

/// `amount` is how much is there already.
pub fn downloading(version: &Version, amount: &str) -> String {
    text_format!(
        "正在下載 {version}：{amount}",
        "Downloading {version}: {amount}"
    )
}

pub fn downloaded(version: &Version) -> String {
    text_format!(
        "已下載 {version}，關掉開著的視窗、等目前的工作做完就會安裝",
        "Version {version} is downloaded. It is installed once the open dialogs are closed and the current work is done"
    )
}

pub fn installing() -> &'static str {
    text(
        "正在存檔並啟動安裝…",
        "Saving everything and starting the installer…",
    )
}

pub fn others_open() -> &'static str {
    text(
        "還有別的 Alweice-ML 開著",
        "Another Alweice-ML is still open",
    )
}

pub fn close_others() -> &'static str {
    text(
        "請先關掉其他的 Alweice-ML 視窗，再按「重試」。",
        "Close the other Alweice-ML windows first, then press “Try again”.",
    )
}

pub fn cancel_update() -> &'static str {
    text("取消更新", "Cancel the update")
}

pub fn not_updated(reason: &str) -> String {
    text_format!("沒有更新：{reason}", "Not updated: {reason}")
}

pub fn keys_not_saved() -> &'static str {
    text(
        "快捷鍵的改動還沒儲存",
        "The changed shortcuts are not saved yet",
    )
}

/// Why a check for updates failed. A check never fails with the last two.
pub fn check_problem(problem: &Problem) -> String {
    let text = match problem {
        Problem::Offline(reason) => {
            return text_format!(
                "連不上更新的網站：{reason}",
                "The site with the updates cannot be reached: {reason}"
            );
        }
        Problem::Io(reason) => reason,
        Problem::NoKey => no_update_key(),
        Problem::NotFound => text("找不到已經發佈的版本", "No published version was found"),
        Problem::Invalid => text(
            "更新的網站回的內容不對",
            "The site with the updates gave a wrong answer",
        ),
        Problem::NoSpace => disk_full(),
        Problem::Cancelled => cancel(),
    };
    text.to_string()
}

/// Why an update stopped.
pub fn update_problem(problem: &Problem) -> String {
    let text = match problem {
        Problem::Offline(reason) => {
            return text_format!("下載中斷：{reason}", "The download broke off: {reason}");
        }
        Problem::Io(reason) => reason,
        Problem::NoKey => no_update_key(),
        Problem::NotFound => text(
            "找不到這個版本的安裝檔",
            "The installer of this version was not found",
        ),
        Problem::Invalid => text(
            "下載的檔案不完整或被改過，沒有安裝",
            "The downloaded file is incomplete or was changed, so it was not installed",
        ),
        Problem::NoSpace => disk_full(),
        Problem::Cancelled => cancel(),
    };
    text.to_string()
}

fn no_update_key() -> &'static str {
    text(
        "這個版本沒有更新用的金鑰，請到下載頁手動安裝",
        "This version has no key for updates. Install the new one from the download page",
    )
}

fn disk_full() -> &'static str {
    text("磁碟空間不夠", "The disk is full")
}

pub fn general() -> &'static str {
    text("一般", "General")
}

pub fn shortcuts() -> &'static str {
    text("快捷鍵", "Shortcuts")
}

pub fn save() -> &'static str {
    text("儲存", "Save")
}

pub fn keys_conflict() -> &'static str {
    text(
        "有按鍵衝突，還不能儲存",
        "Some keys conflict, so nothing can be saved yet",
    )
}

pub fn settings_not_saved(reason: &str) -> String {
    text_format!("沒有存起來：{reason}", "Not saved: {reason}")
}

pub fn press_a_key() -> &'static str {
    text("按一個鍵…", "Press a key…")
}

pub fn reset_key() -> &'static str {
    text("回預設", "Reset")
}

pub fn reset_all_keys() -> &'static str {
    text("全部回預設", "Reset all")
}

pub fn fixed_keys() -> &'static str {
    text("固定的按鍵", "Keys that cannot be changed")
}

pub fn only_one_key() -> &'static str {
    text(
        "只能用一個鍵，不能加 Ctrl 或 Alt",
        "Only a single key works, without Ctrl or Alt",
    )
}

/// `used` tells what the key does, in quotes.
pub fn key_is_fixed(key: &str, used: &str) -> String {
    text_format!(
        "{key} 固定是{used}，不能改用",
        "{key} is always {used} and cannot be used here"
    )
}

/// `others` are the commands with the same key, in quotes.
pub fn key_is_used(others: &str) -> String {
    text_format!("跟{others}衝突", "Conflicts with {others}")
}

/// `modes` are the only ones that have it. `None` for all.
pub fn quoted(label: &str, modes: Option<&str>) -> String {
    with_modes(&text_format!("「{label}」", "“{label}”"), modes)
}

pub fn with_modes(label: &str, modes: Option<&str>) -> String {
    match modes {
        Some(modes) => text_format!("{label}（{modes}）", "{label} ({modes})"),
        None => label.to_string(),
    }
}

pub fn mode_note(mode: &str, note: &str) -> String {
    text_format!("{mode}：{note}", "{mode}: {note}")
}

pub fn about() -> &'static str {
    text("關於", "About")
}

pub fn language() -> &'static str {
    text("語言", "Language")
}

pub fn language_name(language: Language) -> &'static str {
    match language {
        Language::Chinese => text("繁體中文", "Traditional Chinese"),
        Language::English => "English",
    }
}

pub fn language_not_saved(reason: &str) -> String {
    text_format!(
        "語言已經切換，但沒有存起來，下次啟動會變回去：{reason}",
        "The language has changed, but it was not saved. The next start brings the old one back: {reason}"
    )
}

pub fn version(version: &str) -> String {
    text_format!("版本 {version}", "Version {version}")
}

pub fn license() -> &'static str {
    text("授權：MIT", "License: MIT")
}

pub fn package_licenses() -> &'static str {
    text(
        "使用的開源套件與授權",
        "Open-source packages and their licenses",
    )
}

pub fn start_over() -> &'static str {
    text("改用這個格式", "Use this format")
}

pub fn start_over_warning() -> &'static str {
    text(
        "標註檔原本的內容會被換掉，而且不能用復原救回。還沒編輯之前，檔案不會變。",
        "The current content of the label file will be replaced, and undo cannot bring it back. The file does not change before you edit.",
    )
}

pub fn command(command: Command) -> &'static str {
    match command {
        Command::Previous => text("上一張", "Previous image"),
        Command::Next => text("下一張", "Next image"),
        Command::Brighter => text("增亮", "Brighter"),
        Command::Darker => text("減暗", "Darker"),
        Command::PreviousBox => text("上一個框", "Previous box"),
        Command::NextBox => text("下一個框", "Next box"),
        Command::Clear => text("清除標註", "Clear the labels"),
        Command::Erase => text("範圍刪除", "Delete in an area"),
    }
}

/// What a key does that nobody can change. `None` for the other keys.
pub fn fixed_key(key: &str) -> Option<&'static str> {
    let text = match key {
        "home" => text("第一張", "First image"),
        "end" => text("最後一張", "Last image"),
        "delete" | "backspace" => delete(),
        "escape" => cancel(),
        "enter" => confirm(),
        "tab" => text("移動焦點", "Move the focus"),
        "space" => text("按下按鈕", "Press the button"),
        "g" => text("十字準線", "Crosshair"),
        "h" => text("標籤可見性", "Label visibility"),
        "i" => text("圖片資訊", "Image details"),
        "f" => text("屬性篩選面板", "Attribute filter"),
        "ctrl-z" => text("復原", "Undo"),
        "ctrl-y" => text("重做", "Redo"),
        "ctrl-f" => go_to(),
        "ctrl-o" => text("開啟資料夾", "Open a folder"),
        "ctrl-t" => text("字元快捷鍵", "Character shortcuts"),
        _ => return None,
    };
    Some(text)
}

/// `listed` of `all` images are in the list. A filter is on when that is not all.
pub fn list_title(listed: usize, all: usize) -> &'static str {
    if listed < all {
        filtered_list()
    } else {
        image_list()
    }
}

pub fn image_count(listed: usize, all: usize) -> String {
    if listed < all {
        // Longer English does not fit next to the title.
        text_format!("{listed} 張 / {all} 張", "{listed} of {all}")
    } else {
        let images = plural(all, "image", "images");
        text_format!("{all} 張", "{all} {images}")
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
    let images = plural(count, "image", "images");
    text_format!("已找到 {count} 張圖片", "{count} {images} found")
}

pub fn folder_not_found(folder: &Path) -> String {
    text_format!("找不到資料夾：{}", "Folder not found: {}", folder.display())
}

pub fn folder_unreadable(folder: &Path) -> String {
    text_format!(
        "無法讀取資料夾：{}",
        "The folder cannot be read: {}",
        folder.display()
    )
}

pub fn suggested(reason: &str) -> String {
    text_format!("建議：{reason}", "Suggested: {reason}")
}

pub fn not_usable(missing: &str) -> String {
    text_format!("不能使用：{missing}", "Cannot be used: {missing}")
}

pub fn lost_mode(reason: &str) -> String {
    text_format!(
        "上次的工作模式不能用了：{reason}",
        "The last mode cannot be used any more: {reason}"
    )
}

pub fn labels_look_wrong(mode: &str) -> String {
    text_format!(
        "標註檔的格式跟「{mode}」不同，可能選錯工作模式",
        "The label files are not in the format of “{mode}”. This may be the wrong mode."
    )
}

pub fn more_files(count: usize) -> String {
    text_format!("還有 {count} 個", "and {count} more")
}

pub fn delete_image(name: &str) -> String {
    text_format!(
        "確定要刪除「{name}」嗎？圖片會移到 .deleted 資料夾，可以用「還原上一次刪除」復原。",
        "Delete “{name}”? The image moves to the .deleted folder. “Restore the last deleted image” brings it back."
    )
}

pub fn not_deleted_unsaved(label: &Path) -> String {
    text_format!(
        "標註存不進去，所以沒有刪除圖片：{}",
        "The image was not deleted, because its label could not be saved: {}",
        label.display()
    )
}

pub fn not_deleted(file: &Path) -> String {
    text_format!(
        "沒有刪除，因為這個檔案搬不動，可能正被其他程式使用：{}",
        "The image was not deleted, because this file could not be moved. Another program may be using it: {}",
        file.display()
    )
}

pub fn not_restored_unsaved(label: &Path) -> String {
    text_format!(
        "標註存不進去，所以沒有還原圖片：{}",
        "The image was not restored, because its label could not be saved: {}",
        label.display()
    )
}

pub fn not_restored(file: &Path) -> String {
    text_format!(
        "沒有還原，因為這個檔案搬不動，可能不見了或正被其他程式使用：{}",
        "The image was not restored, because this file could not be moved. It may be gone, or another program may be using it: {}",
        file.display()
    )
}

pub fn not_restored_file_exists(file: &Path) -> String {
    text_format!(
        "沒有還原，因為原本的位置已經有檔案：{}",
        "The image was not restored, because there is already a file in its old place: {}",
        file.display()
    )
}

pub fn kept_label(name: &str) -> String {
    text_format!(
        "已還原「{name}」，沿用現在的標註，.deleted 裡的標註檔留著。",
        "“{name}” was restored and keeps the label it has now. The label file in .deleted stays there."
    )
}

pub fn replace_file(name: &str) -> String {
    text_format!(
        "「{name}」已經存在，要取代它嗎？",
        "“{name}” already exists. Replace it?"
    )
}

pub fn packing_progress(done: usize, total: usize) -> String {
    text_format!("打包中 {done} / {total}", "Packing {done} / {total}")
}

pub fn packed(count: usize) -> String {
    let files = plural(count, "file", "files");
    text_format!("已打包 {count} 個檔案", "{count} {files} packed")
}

pub fn not_packed(file: &Path, reason: &str) -> String {
    text_format!(
        "打包失敗：{}\n{reason}",
        "Packing failed: {}\n{reason}",
        file.display()
    )
}

pub fn unreadable(name: &str) -> String {
    text_format!(
        "{name}\n無法顯示這張圖片",
        "{name}\nThis image cannot be shown"
    )
}

pub fn info(file: &ImageFile, (width, height): (u32, u32), brightness: u16) -> String {
    let name = &file.name;
    let size = file_size(file.bytes);
    text_format!(
        "{name}\n{width} × {height} px\n{size}\n亮度 {brightness}%",
        "{name}\n{width} × {height} px\n{size}\nBrightness {brightness}%"
    )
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
    text_format!(
        "正在讀取標註 {read} / {all}，下面的數字還會變",
        "Reading labels {read} / {all}. The numbers below can still change."
    )
}

pub fn uncounted(images: usize) -> String {
    let images_word = plural(images, "image", "images");
    text_format!(
        "{images} 張圖有內容沒有算進去：不是這個模式的格式、讀不到，或有不能顯示的行。",
        "{images} {images_word} with something that is not counted: a label that is not in the format of this mode or cannot be read, or lines that cannot be shown."
    )
}

/// Between the parts of a list.
pub fn separator() -> &'static str {
    text("、", ", ")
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
