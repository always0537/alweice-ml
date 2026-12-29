use super::*;

#[test]
fn the_state_file_is_in_the_app_data_folder() {
    assert_eq!(
        state_file(r"D:\Data\Roaming"),
        PathBuf::from(r"D:\Data\Roaming\Alweice-ML\state.json")
    );
}
