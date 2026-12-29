use super::*;

/// Moving the label back cannot be made to fail with files that a test can hold.
#[test]
fn only_a_label_that_stays_away_is_lost() {
    let image = Path::new("a/1.bmp");
    let failed = |file: &str| Problem::Move(MoveProblem::Failed(file.into()));
    assert!(failed("a/.deleted/1.txt").is_label_lost(image));
    assert!(!failed("a/1.txt").is_label_lost(image));
    assert!(!failed("a/1.bmp").is_label_lost(image));
    assert!(!Problem::Unsaved("a/1.txt".into()).is_label_lost(image));
}
