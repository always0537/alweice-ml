#[cfg(test)]
mod tests;

use std::sync::atomic::{AtomicU8, Ordering};

use gpui_kit::{App, component};

static CURRENT: AtomicU8 = AtomicU8::new(Language::Chinese as u8);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Language {
    #[default]
    Chinese,
    English,
}

impl Language {
    pub fn from_code(code: Option<&str>) -> Self {
        [Self::Chinese, Self::English]
            .into_iter()
            .find(|language| Some(language.code()) == code)
            .unwrap_or_default()
    }

    /// Saved in the settings, so it must never change. The components know their
    /// languages by the same codes.
    pub fn code(self) -> &'static str {
        match self {
            Self::Chinese => "zh-TW",
            Self::English => "en",
        }
    }
}

pub fn language() -> Language {
    if CURRENT.load(Ordering::Relaxed) == Language::English as u8 {
        Language::English
    } else {
        Language::Chinese
    }
}

pub fn set_language(language: Language, cx: &mut App) {
    CURRENT.store(language as u8, Ordering::Relaxed);
    component::set_locale(language.code());
    cx.refresh_windows();
}

pub fn text(chinese: &'static str, english: &'static str) -> &'static str {
    match language() {
        Language::Chinese => chinese,
        Language::English => english,
    }
}

#[macro_export]
macro_rules! text_format {
    ($chinese:literal, $english:literal $($values:tt)*) => {
        match $crate::language() {
            $crate::Language::Chinese => ::std::format!($chinese $($values)*),
            $crate::Language::English => ::std::format!($english $($values)*),
        }
    };
}

pub fn plural(count: usize, one: &'static str, many: &'static str) -> &'static str {
    if count == 1 { one } else { many }
}

pub fn with_key(text: &str, key: Option<&str>) -> String {
    match key {
        Some(key) => format!("{text} ({key})"),
        None => text.to_string(),
    }
}
