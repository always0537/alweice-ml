use super::*;

/// The line and the message of each problem.
fn check(content: &str) -> Vec<(usize, String)> {
    let problems = problems_in(content).unwrap();
    problems
        .into_iter()
        .map(|Problem { line, what }| (line, what))
        .collect()
}

#[track_caller]
fn assert_fine(content: &str) {
    assert_eq!(check(content), [], "{content}");
}

/// `found` has the texts in the messages, in their order.
#[track_caller]
fn assert_found(content: &str, found: &[&str]) {
    let problems = check(content);
    let is_right = problems.len() == found.len()
        && problems
            .iter()
            .zip(found)
            .all(|((_, what), text)| what.contains(text));
    assert!(is_right, "{content}: {problems:?}");
}

#[test]
fn both_languages_in_one_call_pass() {
    for call in [
        r#"text("中", "en")"#,
        r#"text("中", "en",)"#,
        r#"ml_ui::text("中", "en")"#,
        r#"text_format!("中 {n}", "en {n}")"#,
        r#"text_format!("中 {n}", "en {n}",)"#,
        r#"text_format!("中 {}", "en {}", n + 1)"#,
        r#"ml_ui::text_format!("中 {n}", "en {n}")"#,
        r#"text_format!("中 {}", "en {}", text("一", "one"))"#,
        r#"vec![text("中", "en")]"#,
        r#"text("、", ", ")"#,
        r#"text("same", "same")"#,
        r#"text(package, "name")"#,
        r#"f("… — × « ✓ “”")"#,
    ] {
        assert_fine(&format!("fn a() {{ {call}; }}"));
    }
}

#[test]
fn a_text_without_english_fails() {
    for (call, found) in [
        (r#"text("一", "二")"#, &["二"][..]),
        (r#"text_format!("一", "二")"#, &["二"]),
        (r#"text("中", x)"#, &["\"中\" has no English"]),
        (r#"text("中")"#, &["\"中\" has no English"]),
        (r#"text("中", "en".trim())"#, &["\"中\" has no English"]),
        (r#"text("中", f("二"))"#, &["\"中\" has no English", "二"]),
        (r#"text_format!("中 {}", x)"#, &["中 {}"]),
        (r#"text_format!("一 {}", "en {}", "二")"#, &["二"]),
        (r#"text(x, "二")"#, &["二"]),
        // Not the ones of ml-ui.
        (r#"a.text("中", "en")"#, &["中"]),
        (r#"other::text("中", "en")"#, &["中"]),
        (r#"texts("中", "en")"#, &["中"]),
        (r#"text["中", "en"]"#, &["中"]),
    ] {
        assert_found(&format!("fn a() {{ {call}; }}"), found);
    }
    assert_fine("fn text(a: &str, b: &str) -> &str { a }");
}

#[test]
fn every_kind_of_literal_is_looked_at() {
    for literal in [
        r#""中""#,
        r##"r#"中"#"##,
        r#""\u{4e2d}""#,
        r#"b"\xe4\xb8\xad""#,
        r#"c"中""#,
        r#"c"\u{4e2d}""#,
        "'中'",
        r"'\u{4e2d}'",
    ] {
        for content in [
            format!("const X: Y = {literal};"),
            format!("fn a() {{ b([({literal})]); }}"),
            format!("fn a() {{ format!({literal}); }}"),
            format!("fn a() {{ vec![{literal}]; }}"),
            format!("#[error({literal})] struct A;"),
        ] {
            assert_found(&content, &["中"]);
        }
    }
}

#[test]
fn chinese_is_more_than_the_common_characters() {
    for character in ['㐀', '一', '豈', '𠀀', 'ㄅ', 'ㆠ', '、', '「', '：', '！'] {
        assert!(is_chinese(character), "{character}");
    }
    for character in ['a', 'é', '…', '—', '×', '«', '✓', '“', '←'] {
        assert!(!is_chinese(character), "{character}");
    }
}

#[test]
fn comments_are_left_out() {
    assert_fine(
        r#"
        //! 中
        #![doc = "中"]
        // 中
        /* 中 */
        /// 中
        #[doc = "中"]
        fn a() {}
        "#,
    );
}

#[test]
fn only_the_item_for_tests_is_left_out() {
    for item in [
        "mod tests;",
        r#"mod tests { const A: &str = "中"; }"#,
        r#"pub(crate) fn a() { b("中"); }"#,
        r#"pub const fn a() -> B { c("中") }"#,
        r#"const A: B = if C { "中" } else { "中" };"#,
        r#"static A: B = B { c: "中" };"#,
        "use a::{b, c};",
        r#"#[doc = "中"] #[test] fn a() { b("中"); }"#,
        r#"impl A { const B: &str = "中"; }"#,
        "struct A(u32);",
        r#"macro_rules! a { () => { "中" }; }"#,
        "union A { b: u32 }",
    ] {
        assert_fine(&format!("#[cfg(test)] {item}"));
        let content = format!("#[cfg(test)] {item}\nconst X: &str = \"二\";");
        assert_eq!(check(&content), [(2, "\"二\"".to_string())], "{content}");
    }
}

#[test]
fn a_cfg_test_that_is_not_on_an_item_fails() {
    for content in [
        r#"struct A { #[cfg(test)] b: u32, c: u32 }"#,
        r#"struct A { #[cfg(test)] pub union: u32, c: u32 }"#,
        r#"fn a() { match b { #[cfg(test)] 1 => {} _ => {} } }"#,
        r#"fn a() { match b { #[cfg(test)] C => {} _ => {} } }"#,
    ] {
        assert_found(content, &["cannot tell"]);
    }
    assert_found(
        r#"fn a() { match b { #[cfg(test)] C => {} _ => d("中") } }"#,
        &["cannot tell", "中"],
    );
}

#[test]
fn other_conditions_are_looked_at() {
    for condition in ["any(test, windows)", "not(test)", "windows"] {
        let content = format!("#[cfg({condition})] fn a() {{ b(\"中\"); }}");
        assert_found(&content, &["中"]);
    }
}

#[test]
fn a_problem_has_the_line_and_the_text() {
    let content = "fn a() {\n    b(\n        \"中\\n文\",\n    );\n    text(\"一\", c);\n}\n";
    let expected = [
        (3, r#""中\n文""#.to_string()),
        (5, r#""一" has no English text next to it"#.to_string()),
    ];
    assert_eq!(check(content), expected);
}

#[test]
fn only_the_program_has_texts() {
    for (path, expected) in [
        ("crates/ml-ui/src/texts.rs", true),
        ("crates/ml-ui/src/main_view/notice.rs", true),
        ("crates/ml-ui/src/texts/tests.rs", false),
        ("crates/ml-ui/tests/window/common.rs", false),
        ("crates/ml-app/build.rs", false),
    ] {
        assert_eq!(has_texts(path), expected, "{path}");
    }
}
