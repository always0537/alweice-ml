use std::path::PathBuf;

use super::*;

#[derive(Debug, Clone, Copy)]
enum Step {
    Remove(usize),
    PutBack(usize),
    GoTo(usize),
    GoToPlace(usize),
    ListOnly(&'static [usize]),
    ListAll,
    /// Brings an image back that was removed before the folder was opened.
    RestoreNew,
}

const STEPS: &[Step] = &[
    Step::Remove(0),
    Step::Remove(1),
    Step::Remove(2),
    Step::PutBack(0),
    Step::PutBack(1),
    Step::PutBack(2),
    Step::GoTo(0),
    Step::GoTo(2),
    Step::GoToPlace(2),
    Step::ListOnly(&[]),
    Step::ListOnly(&[1]),
    Step::ListOnly(&[0, 2]),
    Step::ListAll,
    Step::RestoreNew,
];

/// The first three are there at first, the others are added in this order.
const PATHS: &[&str] = &["b", "d", "f", "e", "a", "g", "c"];

fn images(count: usize) -> Vec<ImageFile> {
    PATHS[..count]
        .iter()
        .map(|path| ImageFile {
            path: PathBuf::from(path),
            name: path.to_string(),
            bytes: 0,
        })
        .collect()
}

#[derive(Clone)]
struct Folder {
    listing: Listing,
    count: usize,
}

impl Folder {
    fn new() -> Self {
        Self {
            listing: Listing::new(3, 0),
            count: 3,
        }
    }

    fn take(&mut self, step: Step) {
        match step {
            Step::Remove(index) => drop(self.listing.remove(index)),
            Step::PutBack(index) => drop(self.listing.put_back(index)),
            Step::GoTo(index) => self.listing.go_to(index),
            Step::GoToPlace(place) => self.listing.go_to_place(place),
            Step::ListOnly(matches) => self.listing.list_only(Some(matches)),
            Step::ListAll => self.listing.list_only(None),
            Step::RestoreNew => {
                self.count += 1;
                self.listing.bring_back(&[], &images(self.count));
            }
        }
    }

    fn check(&self, steps: &[Step]) {
        let Self { listing, count } = self;
        let paths = &PATHS[..*count];
        let shown: Vec<_> = listing.shown().iter().map(|index| paths[*index]).collect();
        assert!(shown.is_sorted_by(|a, b| a < b), "{steps:?}: {shown:?}");
        assert!(
            listing.shown().iter().all(|i| !listing.is_removed(*i)),
            "{steps:?}: {shown:?}"
        );

        let Some(index) = listing.index() else {
            assert!(shown.is_empty(), "{steps:?}: {shown:?}");
            assert_eq!(listing.place(), None, "{steps:?}");
            assert_eq!(listing.position(), None, "{steps:?}");
            return;
        };
        let place = listing.place().unwrap();
        assert_eq!(listing.shown()[place - 1], index, "{steps:?}");

        let mut scanned: Vec<_> = (0..paths.len())
            .filter(|index| !listing.is_removed(*index))
            .map(|index| paths[index])
            .collect();
        scanned.sort_unstable();
        let position = listing.position().unwrap();
        assert_eq!(scanned[position], paths[index], "{steps:?}");
    }
}

fn try_all(folder: &Folder, steps: &mut Vec<Step>, more: usize) {
    if more == 0 {
        return;
    }
    for step in STEPS {
        let mut folder = folder.clone();
        steps.push(*step);
        folder.take(*step);
        folder.check(steps);
        try_all(&folder, steps, more - 1);
        steps.pop();
    }
}

#[test]
fn every_order_of_four_steps_is_consistent() {
    let folder = Folder::new();
    folder.check(&[]);
    try_all(&folder, &mut Vec::new(), 4);
}

#[test]
fn a_removed_image_can_come_back_without_being_the_current_one() {
    let mut listing = Listing::new(3, 0);
    listing.remove(1);
    listing.bring_back(&[1], &images(3));
    assert_eq!(listing.shown()[..], [0, 1, 2]);
    assert_eq!(listing.index(), Some(0));
}

#[test]
fn new_images_are_listed_by_the_text_of_their_path() {
    let mut listing = Listing::new(3, 2);
    // Two of them go to the same gap.
    listing.bring_back(&[], &images(7));
    assert_eq!(listing.shown()[..], [4, 0, 6, 1, 3, 2, 5]);
    assert_eq!(listing.index(), Some(2));
    assert_eq!(listing.position(), Some(5));
    listing.remove(2);
    assert_eq!(listing.index(), Some(5), "the next one in the list");
}

#[test]
fn a_remembered_image_that_is_removed_hands_over_to_its_neighbor() {
    let remembered = |removed: &[usize]| {
        let mut listing = Listing::new(4, 2);
        listing.list_only(Some(&[]));
        for index in removed {
            listing.remove(*index);
        }
        assert_eq!(listing.index(), None);
        listing.list_only(None);
        listing.index()
    };
    assert_eq!(remembered(&[0]), Some(2), "another image");
    assert_eq!(remembered(&[2]), Some(3));
    assert_eq!(remembered(&[3, 2]), Some(1), "the last image");
    assert_eq!(remembered(&[2, 3]), Some(1), "one after the other");
    assert_eq!(remembered(&[2, 3, 1, 0]), None);
}
