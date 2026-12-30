//! The language of every text on the screen.

#[cfg(test)]
mod tests;

use std::sync::atomic::{AtomicU8, Ordering};

use gpui_kit::{App, component};

/// One value for the whole program: the name of a mode, for example, is asked for
/// where there is no `App` to keep it in.
static CURRENT: AtomicU8 = AtomicU8::new(Language::Chinese as u8);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Language {
    #[default]
    Chinese,
    English,
}

impl Language {
    /// Chinese for a code that is missing or not known.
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

/// Changes what is on the screen too, as long as its texts are made while it is drawn.
pub fn set_language(language: Language, cx: &mut App) {
    CURRENT.store(language as u8, Ordering::Relaxed);
    component::set_locale(language.code());
    cx.refresh_windows();
}

/// The one of the two that is in the current language. Do not keep the result: it
/// stays the same when the language changes.
pub fn text(chinese: &'static str, english: &'static str) -> &'static str {
    match language() {
        Language::Chinese => chinese,
        Language::English => english,
    }
}

/// Like `text`, and fills in the values like `format!`.
#[macro_export]
macro_rules! text_format {
    ($chinese:literal, $english:literal $($values:tt)*) => {
        match $crate::language() {
            $crate::Language::Chinese => ::std::format!($chinese $($values)*),
            $crate::Language::English => ::std::format!($english $($values)*),
        }
    };
}

/// The English word that goes with this number.
pub fn plural(count: usize, one: &'static str, many: &'static str) -> &'static str {
    if count == 1 { one } else { many }
}

/// Tells which key does the same as a button, if one does: `Next image (→)`.
pub fn with_key(text: &str, key: Option<&str>) -> String {
    match key {
        Some(key) => format!("{text} ({key})"),
        None => text.to_string(),
    }
}
