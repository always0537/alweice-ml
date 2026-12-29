use super::*;

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn a_new_class_goes_last_and_the_text_stays() {
    let known = names(&["car", "bus"]);
    let text = " car\r\n\r\nbus";
    let added = add_class(text, &known, "Truck").unwrap();
    assert_eq!(added.names, names(&["car", "bus", "Truck"]));
    assert_eq!(added.class, 2);
    assert_eq!(added.text.as_deref(), Some(" car\r\n\r\nbus\r\nTruck"));
}

#[test]
fn classes_that_somebody_else_added_are_used() {
    let known = names(&["car"]);
    let added = add_class("car\nbus\n", &known, "van").unwrap();
    assert_eq!((added.class, added.names.len()), (2, 3));

    let added = add_class("car\nbus\nvan\n", &known, "BUS").unwrap();
    let expected = Added {
        names: names(&["car", "bus", "van"]),
        class: 1,
        text: None,
    };
    assert_eq!(added, expected);
}

#[test]
fn nothing_is_added_when_the_numbers_have_changed() {
    let known = names(&["car", "bus"]);
    for text in ["", "car", "van\nbus", "bus\ncar", "van\ncar\nbus"] {
        assert_eq!(add_class(text, &known, "truck"), None, "{text:?}");
    }
}
