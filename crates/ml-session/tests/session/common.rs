use std::sync::Arc;

use ml_session::{Fit, Mode, ModeId};

pub const FIRST: ModeId = "first";
pub const SECOND: ModeId = "second";
/// The file a folder needs for the first mode.
pub const FIRST_FILE: &str = "first.names";

struct FakeMode {
    id: ModeId,
    needs: Option<&'static str>,
}

impl Mode for FakeMode {
    fn id(&self) -> ModeId {
        self.id
    }

    fn name(&self) -> &str {
        self.id
    }

    fn description(&self) -> &str {
        "a mode for tests"
    }

    fn fit(&self, root_file: &dyn Fn(&str) -> Option<String>) -> Fit {
        match self.needs {
            None => Fit::Fits("always".to_string()),
            Some(file) => match root_file(file) {
                Some(text) => Fit::Fits(format!("{file}: {text}")),
                None => Fit::Missing(format!("no {file}")),
            },
        }
    }

    /// The labels of a fake mode start with its id.
    fn label_fits(&self, text: &str) -> bool {
        text.starts_with(self.id)
    }
}

/// The first mode needs `FIRST_FILE`; the second fits every folder.
pub fn modes() -> Vec<Arc<dyn Mode>> {
    vec![
        Arc::new(FakeMode {
            id: FIRST,
            needs: Some(FIRST_FILE),
        }),
        Arc::new(FakeMode {
            id: SECOND,
            needs: None,
        }),
    ]
}
