use super::*;

const GB: u64 = 1024 * 1024 * 1024;

#[test]
fn memory_limit_covers_the_decoded_and_the_final_size() {
    assert!(fits_in_memory(GB, (16384, 16384)));
    assert!(!fits_in_memory(GB + 1, (100, 100)));
    assert!(!fits_in_memory(100, (16385, 16384)));
    assert!(!fits_in_memory(30000 * 30000, (30000, 30000)));
    assert!(!fits_in_memory(100, (u32::MAX, u32::MAX)));
}

#[test]
fn a_panic_becomes_an_error() {
    assert_eq!(
        catch_panic::<()>(|| panic!("broken decoder")),
        Err(PictureError)
    );
    assert_eq!(catch_panic(|| Ok(1)), Ok(1));
}

#[test]
fn brighten_scales_the_colors_but_not_the_alpha() {
    let picture = Picture {
        width: 1,
        height: 2,
        bgra: [10, 100, 200, 128].repeat(2),
        original: (3, 6),
    };
    for (percent, expected) in [
        (100, [10, 100, 200, 128]),
        (50, [5, 50, 100, 128]),
        (200, [20, 200, 255, 128]),
        (300, [30, 255, 255, 128]),
        (10, [1, 10, 20, 128]),
        // 10 × 25% is 2.5, which rounds up.
        (25, [3, 25, 50, 128]),
    ] {
        let expected = Picture {
            bgra: expected.repeat(2),
            ..picture.clone()
        };
        assert_eq!(brighten(&picture, percent), expected, "{percent}%");
    }
}

#[test]
fn wanted_is_the_current_one_then_4_ahead_and_2_behind() {
    assert_eq!(wanted(10, 100), [10, 11, 12, 13, 14, 9, 8]);
}

#[test]
fn wanted_stays_inside_the_list() {
    assert_eq!(wanted(0, 100), [0, 1, 2, 3, 4]);
    assert_eq!(wanted(99, 100), [99, 98, 97]);
    assert_eq!(wanted(0, 1), [0]);
    assert!(wanted(0, 0).is_empty());
    assert!(wanted(5, 3).is_empty());
}
