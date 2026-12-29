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
