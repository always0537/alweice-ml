//! The mode that picks attributes for a whole image.

mod attributes;
mod board;
mod color;
mod filter;
mod filter_panel;
mod keys;
mod option;
mod panel;
mod statistics;
#[cfg(test)]
mod tests;
mod texts;
mod toolbar;
mod work;

use std::rc::Rc;

use gpui_kit::{App, Window};
use ml_label::{is_bit_string, parse_plates};
use ml_session::{Fit, Mode, ModeId};
use ml_ui::keys::Command;
use ml_ui::{Desk, ModeView, Work};

use crate::work::AttrWork;

const PLATES_FILE: &str = "plate.names";

pub struct AttrMode;

impl Mode for AttrMode {
    fn id(&self) -> ModeId {
        "attr"
    }

    fn name(&self) -> &str {
        texts::attributes()
    }

    fn description(&self) -> &str {
        texts::description()
    }

    fn fit(&self, root_file: &dyn Fn(&str) -> Option<String>) -> Fit {
        let Some(text) = root_file(PLATES_FILE) else {
            return Fit::Missing(texts::plates_missing().to_string());
        };
        match parse_plates(&text) {
            Ok(_) => Fit::Fits(texts::plates_found().to_string()),
            Err(error) => Fit::Missing(texts::broken_plates_do_not_fit(error.line)),
        }
    }

    fn label_fits(&self, text: &str) -> bool {
        is_bit_string(text)
    }
}

impl ModeView for AttrMode {
    fn start(&self, desk: Desk, _: &mut Window, cx: &mut App) -> Rc<dyn Work> {
        Rc::new(AttrWork::start(desk, cx))
    }

    fn commands(&self) -> &'static [Command] {
        &[
            Command::Previous,
            Command::Next,
            Command::Brighter,
            Command::Darker,
            Command::Clear,
        ]
    }

    fn fixed_keys(&self) -> &'static [&'static str] {
        &["f"]
    }
}
