use std::fs;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[test]
fn version_prints_one_line_and_leaves_no_files() {
    let app_data = tempfile::tempdir().unwrap();
    let mut app = Command::new(env!("CARGO_BIN_EXE_alweice-ml"))
        .arg("--version")
        // If --version ever breaks, the app opens and saves its state here.
        .env("APPDATA", app_data.path())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();

    // An app that opened its window would never end by itself.
    let deadline = Instant::now() + Duration::from_secs(60);
    while app.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            app.kill().unwrap();
            panic!("the app did not end");
        }
        thread::sleep(Duration::from_millis(50));
    }

    let output = app.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", output.status);
    let expected = if cfg!(feature = "test-source") {
        concat!("alweice-ml ", env!("CARGO_PKG_VERSION"), " test-source\n")
    } else {
        concat!("alweice-ml ", env!("CARGO_PKG_VERSION"), "\n")
    };
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
    assert_eq!(fs::read_dir(app_data.path()).unwrap().count(), 0);
}
