use ml_session::ReadProblem;

use super::*;

/// Counts the letters. Digits have no kind.
fn letters(text: &&str) -> Count<char> {
    let mut kinds = BTreeMap::from([('z', 0)]);
    for letter in text.chars().filter(char::is_ascii_alphabetic) {
        *kinds.entry(letter).or_default() += 1;
    }
    Count {
        kinds,
        has_uncounted: text.contains(|c: char| c.is_ascii_digit()),
    }
}

#[test]
fn the_labels_of_all_images_are_added_up() {
    let labels = [
        Label::Ready(&"aab"),
        Label::Unread,
        Label::Ready(&"b1c23"),
        Label::Removed,
        Label::Foreign(&"abc"),
        Label::Unreadable(ReadProblem::Other),
        Label::Unreadable(ReadProblem::NotText),
        Label::Ready(&""),
        Label::Ready(&"b"),
    ];
    let totals = Totals::new(labels, letters);
    assert_eq!(
        totals,
        Totals {
            kinds: BTreeMap::from([('a', 2), ('b', 3), ('c', 1)]),
            sum: 6,
            uncounted: 4,
        }
    );
    assert_eq!(totals.of(&'b'), 3);
    assert_eq!(totals.of(&'z'), 0);
}
