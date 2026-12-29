use super::*;

#[test]
fn lists_five_files_and_counts_the_others() {
    let files: Vec<_> = (0..7)
        .map(|index| PathBuf::from(format!(r"C:\a\{index}.txt")))
        .collect();
    let root = Some(Path::new(r"C:\a"));
    let five = "0.txt\n1.txt\n2.txt\n3.txt\n4.txt";
    assert_eq!(list(&files[..5], root), five);
    assert_eq!(list(&files, root), format!("{five}\n還有 2 個"));
}

#[test]
fn files_in_the_open_folder_are_relative() {
    for (file, root, expected) in [
        (r"C:\a\class.name", Some(r"C:\a"), "class.name"),
        (r"C:\a\cam1\001.txt", Some(r"C:\a"), r"cam1\001.txt"),
        (r"C:\A\Cam1\001.txt", Some("c:/a/"), r"Cam1\001.txt"),
        (r"C:\001.txt", Some(r"C:\"), "001.txt"),
        (r"C:\a", Some(r"C:\a"), r"C:\a"),
        (r"C:\ab\001.txt", Some(r"C:\a"), r"C:\ab\001.txt"),
        (r"C:\a\001.txt", None, r"C:\a\001.txt"),
    ] {
        let shown = shown_path(Path::new(file), root.map(Path::new));
        assert_eq!(shown, Path::new(expected), "{file} in {root:?}");
    }
}
