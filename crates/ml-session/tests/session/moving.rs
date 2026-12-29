use ml_session::Session;

use crate::common::{Place, open};

fn index(session: &Session) -> Option<usize> {
    session.folder().unwrap().index
}

#[test]
fn moving_stops_at_the_ends() {
    let place = Place::new();
    let mut session = place.session();
    assert!(!session.go_to(0), "no folder");
    assert!(!session.first());
    assert!(!session.previous());
    assert!(!session.next());
    assert!(!session.last());

    open(&mut session, &place.image_folder("three"), 3);
    assert_eq!(index(&session), Some(0));
    assert!(!session.previous(), "at the start");
    assert!(!session.first());
    assert_eq!(index(&session), Some(0));

    assert!(session.next());
    assert_eq!(index(&session), Some(1));
    assert!(session.last());
    assert_eq!(index(&session), Some(2));
    assert!(!session.next(), "at the end");
    assert!(!session.last());
    assert_eq!(index(&session), Some(2));

    assert!(session.previous());
    assert_eq!(index(&session), Some(1));
    assert!(!session.go_to(1), "the same image");
    assert!(!session.go_to(3), "out of range");
    assert!(!session.go_to(usize::MAX));
    assert_eq!(index(&session), Some(1));
    assert!(session.go_to(2));
    assert_eq!(index(&session), Some(2));
    assert!(session.first());
    assert_eq!(index(&session), Some(0));

    open(&mut session, &place.image_folder("empty"), 0);
    assert!(!session.go_to(0), "no images");
    assert!(!session.first());
    assert!(!session.previous());
    assert!(!session.next());
    assert!(!session.last());
    assert_eq!(index(&session), None);
}
