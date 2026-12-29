use super::*;

const MB: u64 = 1024 * 1024;

fn item(value: &'static str, megabytes: u64) -> Option<Item<&'static str>> {
    Some(Item {
        value,
        bytes: megabytes * MB,
    })
}

fn sorted(mut values: Vec<&'static str>) -> Vec<&'static str> {
    values.sort();
    values
}

#[test]
fn at_most_3_are_read_at_once_and_the_current_one_goes_first() {
    let mut preload = Preload::new();
    preload.want(1, vec![5, 6, 7, 8, 9, 4, 3]);
    assert_eq!(preload.start(), [(1, 5), (1, 6), (1, 7)]);
    assert_eq!(preload.start(), []);

    preload.finish((1, 6), item("6", 1));
    assert_eq!(preload.start(), [(1, 8)]);

    // Everything that is still being read counts, wanted or not.
    preload.want(1, vec![50, 51, 52]);
    assert_eq!(preload.start(), []);
    preload.finish((1, 5), item("5", 1));
    assert_eq!(preload.start(), [(1, 50)]);
}

#[test]
fn an_image_is_read_only_once() {
    let mut preload = Preload::new();
    preload.want(1, vec![0, 1]);
    preload.start();
    preload.finish((1, 0), None);
    assert_eq!(preload.get(0), Some(None));
    assert_eq!(preload.get(1), None);

    // Image 1 is still being read, and image 0 cannot be read.
    preload.want(1, vec![1, 0]);
    assert_eq!(preload.start(), []);
    preload.finish((1, 1), item("1", 1));
    assert_eq!(preload.get(1), Some(Some(&"1")));
    assert_eq!(preload.start(), []);
}

#[test]
fn images_that_are_not_wanted_are_let_go() {
    let mut preload = Preload::new();
    preload.want(1, vec![0, 1, 2]);
    preload.start();
    preload.finish((1, 0), item("0", 1));
    preload.finish((1, 1), item("1", 1));

    assert_eq!(preload.want(1, vec![1, 5]), ["0"]);
    assert_eq!(preload.finish((1, 2), item("2", 1)), ["2"]);
    assert_eq!(preload.get(1), Some(Some(&"1")));
    assert_eq!(preload.start(), [(1, 5)]);
}

#[test]
fn another_folder_shares_nothing() {
    let mut preload = Preload::new();
    preload.want(1, vec![0, 1]);
    preload.start();
    preload.finish((1, 0), item("old 0", 1));

    assert_eq!(preload.want(2, vec![0, 1]), ["old 0"]);
    assert_eq!(preload.start(), [(2, 0), (2, 1)]);
    assert_eq!(preload.finish((1, 1), item("old 1", 1)), ["old 1"]);
    assert_eq!(preload.get(1), None);
    preload.finish((2, 1), item("new 1", 1));
    assert_eq!(preload.get(1), Some(Some(&"new 1")));
}

#[test]
fn only_the_current_image_stays_above_1_gb() {
    let mut preload = Preload::new();
    preload.want(1, vec![0, 1, 2, 3, 4]);
    preload.start();
    assert!(preload.finish((1, 0), item("0", 500)).is_empty());
    assert!(preload.finish((1, 1), item("1", 524)).is_empty());
    assert_eq!(preload.start(), [(1, 3), (1, 4)]);

    assert_eq!(sorted(preload.finish((1, 2), item("2", 1))), ["1", "2"]);
    assert_eq!(preload.get(0), Some(Some(&"0")));
    // Nothing is read ahead any more, even when it would fit.
    assert_eq!(preload.start(), []);
    assert_eq!(preload.finish((1, 3), item("3", 1)), ["3"]);
    assert_eq!(preload.finish((1, 4), item("4", 1)), ["4"]);

    assert!(preload.want(1, vec![1, 2, 0]).is_empty());
    assert_eq!(preload.start(), [(1, 1), (1, 2)]);
}

#[test]
fn the_current_image_is_still_read_when_the_others_are_too_big() {
    let mut preload = Preload::new();
    preload.want(1, vec![0, 1, 2]);
    preload.start();
    preload.finish((1, 1), item("1", 600));
    assert_eq!(sorted(preload.finish((1, 2), item("2", 600))), ["1", "2"]);

    assert!(preload.finish((1, 0), item("0", 600)).is_empty());
    assert_eq!(preload.get(0), Some(Some(&"0")));
    assert_eq!(preload.start(), []);
}

#[test]
fn only_listed_images_are_wanted() {
    let shown = [1, 4, 6, 9, 12, 15, 18];
    assert_eq!(wanted(&shown, Some(9)), [9, 12, 15, 18, 6, 4]);
    // An image that was added later has a higher index than those after it.
    assert_eq!(wanted(&[0, 7, 1], Some(7)), [7, 1, 0]);
    assert!(wanted(&shown, None).is_empty());
}
