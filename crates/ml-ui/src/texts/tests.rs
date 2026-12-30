use super::*;

#[test]
fn file_size_picks_the_unit() {
    for (bytes, expected) in [
        (0, "0 B"),
        (1023, "1023 B"),
        (1024, "1.0 KB"),
        (1536, "1.5 KB"),
        (1024 * 1024 - 1, "1024.0 KB"),
        (1024 * 1024, "1.0 MB"),
        (2500 * 1024 * 1024, "2500.0 MB"),
    ] {
        assert_eq!(file_size(bytes), expected);
    }
}

#[test]
fn the_list_tells_when_images_are_left_out() {
    for (listed, all, title, count) in [
        (10, 10, "圖片列表", "10 張"),
        (3, 10, "篩選結果", "3 張 / 10 張"),
        (0, 10, "篩選結果", "0 張 / 10 張"),
        // Two were deleted.
        (8, 8, "圖片列表", "8 張"),
        (0, 0, "圖片列表", "0 張"),
    ] {
        assert_eq!(list_title(listed, all), title);
        assert_eq!(image_count(listed, all), count);
    }
}

#[test]
fn time_has_whole_seconds_and_any_number_of_hours() {
    for (seconds, expected) in [
        (0.0, "00:00:00"),
        (59.9, "00:00:59"),
        (3661.0, "01:01:01"),
        (360_000.0, "100:00:00"),
    ] {
        assert_eq!(time(Duration::from_secs_f64(seconds)), expected);
    }
}

#[test]
fn the_rate_is_rounded_and_needs_five_minutes() {
    for (count, seconds, expected) in [
        (10, 4 * 60 + 59, "—"),
        (10, 5 * 60, "120"),
        (3, 2 * 3600, "2"),
        (0, 3600, "0"),
    ] {
        assert_eq!(per_hour(count, Duration::from_secs(seconds)), expected);
    }
}

#[test]
fn a_half_of_the_last_digit_is_rounded_up() {
    for (part, whole, expected) in [
        (49, 400, "12.3%"),
        (1, 16, "6.3%"),
        (1, 3, "33.3%"),
        (0, 0, "0.0%"),
        (7, 7, "100.0%"),
    ] {
        assert_eq!(percent(part, whole), expected, "{part} / {whole}");
    }
}

#[test]
fn a_failed_check_or_update_says_why() {
    let reason = || "no route".to_string();
    let no_key = "這個版本沒有更新用的金鑰，請到下載頁手動安裝";
    // What cannot happen has no text of its own.
    for (problem, check, update) in [
        (Problem::NoKey, Some(no_key), Some(no_key)),
        (
            Problem::Offline(reason()),
            Some("連不上更新的網站：no route"),
            Some("下載中斷：no route"),
        ),
        (
            Problem::NotFound,
            Some("找不到已經發佈的版本"),
            Some("找不到這個版本的安裝檔"),
        ),
        (
            Problem::Invalid,
            Some("更新的網站回的內容不對"),
            Some("下載的檔案不完整或被改過，沒有安裝"),
        ),
        (Problem::NoSpace, None, Some("磁碟空間不夠")),
        (Problem::Io(reason()), Some("no route"), Some("no route")),
        (Problem::Cancelled, None, None),
    ] {
        for (found, expected) in [
            (check_problem(&problem), check),
            (update_problem(&problem), update),
        ] {
            assert_ne!(found, up_to_date(), "{problem:?}");
            if let Some(expected) = expected {
                assert_eq!(found, expected, "{problem:?}");
            }
        }
    }
}
