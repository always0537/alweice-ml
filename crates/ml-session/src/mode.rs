pub type ModeId = &'static str;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fit {
    Fits(String),
    Missing(String),
}

pub trait Mode: Send + Sync {
    /// Saved in the app state, so it must never change.
    fn id(&self) -> ModeId;
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn fit(&self, root_file: &dyn Fn(&str) -> Option<String>) -> Fit;
    fn label_fits(&self, text: &str) -> bool;
}
