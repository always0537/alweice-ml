use std::env;

use super::*;

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn only_the_line_of_the_same_version_passes() {
    check_version_output("alweice-ml 1.2.3\n", "1.2.3").unwrap();

    for output in ["alweice-ml 1.2.4\n", "alweice-ml 1.2.3\ntest-source\n", ""] {
        let error = check_version_output(output, "1.2.3").unwrap_err();
        assert!(error.contains("alweice-ml 1.2.3"), "{error}");
        assert!(error.contains(output.trim_end()), "{error}");
    }
}

#[test]
fn versions_with_unusual_numbers_fail() {
    check_version_format("0.10.65535").unwrap();
    for version in [
        "",
        "1.2",
        "v1.2.3",
        "1.2.3.4",
        "1.02.3",
        "1.+2.3",
        "1.2.65536",
    ] {
        assert!(check_version_format(version).is_err(), "{version}");
    }
}

#[test]
fn programs_that_need_the_visual_cpp_runtime_fail() {
    check_imports(&names(&["KERNEL32.dll", "icuuc.dll", "ntdll.dll"])).unwrap();

    for name in ["VCRUNTIME140.dll", "vcruntime140_1.dll", "MSVCP140.dll"] {
        let error = check_imports(&names(&["KERNEL32.dll", name])).unwrap_err();
        assert!(error.contains(name), "{error}");
        assert!(!error.contains("KERNEL32"), "{error}");
    }
}

#[test]
fn imports_are_read_from_a_program() {
    let names = imports(&env::current_exe().unwrap()).unwrap();
    assert!(
        names
            .iter()
            .any(|name| name.eq_ignore_ascii_case("KERNEL32.dll")),
        "{names:?}"
    );
}
