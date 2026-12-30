use std::sync::Arc;

use ml_label::{Choices, ChoicesError, Plate, parse_choices};
use ml_session::{Format, Parsed};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Attributes {
    pub choices: Choices,
    pub problem: Option<ChoicesError>,
}

impl From<Choices> for Attributes {
    fn from(choices: Choices) -> Self {
        Self {
            choices,
            problem: None,
        }
    }
}

pub fn format(plates: Arc<[Plate]>) -> Format<Attributes> {
    Format {
        parse: Arc::new(move |text| match parse_choices(text, &plates) {
            Ok(choices) => Parsed {
                content: choices.into(),
                fits: true,
            },
            Err(problem) => Parsed {
                content: Attributes {
                    choices: Choices::default(),
                    problem: Some(problem),
                },
                fits: false,
            },
        }),
        to_text: |attributes| attributes.choices.to_text(),
    }
}
