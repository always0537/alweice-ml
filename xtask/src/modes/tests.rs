use super::mode_ids_in;

#[test]
fn mode_ids_outside_the_modes_fail() {
    for id in ["box", "char", "attr"] {
        let content = format!("fn a() {{\n    b();\n    open(\"{id}\");\n}}\n");
        for path in ["crates/ml-ui/src/a.rs", r"crates\ml-ui\src\a.rs"] {
            assert_eq!(mode_ids_in(path, &content), ["crates/ml-ui/src/a.rs:3"]);
        }
    }
}

#[test]
fn mode_ids_are_allowed_in_modes_and_tests() {
    for path in [
        "crates/ml-mode-box/src/lib.rs",
        "crates/ml-app/src/main.rs",
        "crates/ml-ui/tests/window.rs",
        "crates/ml-ui/src/canvas/tests.rs",
        r"crates\ml-ui\tests\window.rs",
    ] {
        assert_eq!(
            mode_ids_in(path, "open(\"box\");"),
            Vec::<String>::new(),
            "{path}"
        );
    }

    let longer = "let a = \"box model\";\nlet b = \"checkbox\";\nlet c = \"char_attr\";\n";
    assert_eq!(
        mode_ids_in("crates/ml-ui/src/a.rs", longer),
        Vec::<String>::new()
    );
}
