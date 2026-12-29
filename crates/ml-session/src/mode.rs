pub type ModeId = &'static str;

/// Whether a folder can be labeled in a mode. Both texts are shown on screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fit {
    /// Why the mode suits the folder.
    Fits(String),
    /// What the folder lacks.
    Missing(String),
}

/// What a way of labeling knows about its data. How it looks on screen is a
/// separate interface.
pub trait Mode: Send + Sync {
    /// Saved in the app state, so it must never change.
    fn id(&self) -> ModeId;
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    /// `root_file` gives the content of a file directly in the opened folder,
    /// or `None` when it is missing or cannot be read. A byte order mark is
    /// left in.
    fn fit(&self, root_file: &dyn Fn(&str) -> Option<String>) -> Fit;
    /// Whether `text` is in the label format of this mode. Never called for a
    /// blank label file. A byte order mark is left in.
    fn label_fits(&self, text: &str) -> bool;
}
