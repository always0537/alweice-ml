use super::*;

fn hex(class: u32) -> String {
    let [red, green, blue] = class_color(class);
    format!("#{red:02x}{green:02x}{blue:02x}")
}

#[test]
fn the_first_classes_have_fixed_colors() {
    let expected = "#e6194b #3cb44b #ffe119 #4363d8 #f58231 #911eb4 #42d4f4 #f032e6 #bfef45 \
                    #fabed4 #469990 #dcbeff #9a6324 #fffac8 #800000 #aaffc3 #808000 #ffd8b1 \
                    #000075 #a9a9a9 #ffffff #e6beff #fabebe #008080 #e6194b #3cb44b #ffe119 \
                    #4363d8 #f58231 #911eb4";
    let actual: Vec<String> = (0..30).map(hex).collect();
    assert_eq!(actual.join(" "), expected);
}

#[test]
fn other_classes_have_calculated_colors() {
    for (class, expected) in [
        (30, "#30c3f2"),
        (31, "#f2e930"),
        (32, "#b130f2"),
        (50, "#f230a3"),
        (100, "#cf30f2"),
        (1000, "#f25830"),
        (9998, "#f2a930"),
        (9999, "#ffffff"),
        (10000, "#30f238"),
    ] {
        assert_eq!(hex(class), expected, "{class}");
    }
}

/// The class comes from a file, so it can be any number.
#[test]
fn the_largest_class_has_a_color() {
    assert_ne!(class_color(u32::MAX), WHITE);
}
