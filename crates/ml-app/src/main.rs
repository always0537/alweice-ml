// A release build is a window without a console next to it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;
use std::sync::{Arc, OnceLock};

use gpui_kit::{App, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use ml_app::OnlineUpdates;
use ml_app::running::{self, HeldMutex};

/// Never dropped, unlike the main window. Files can still be written after the window
/// closed, and the installer must not start before that is done. `None` when there is
/// no mutex: only the installer needs it, so the app opens anyway.
static MUTEX: OnceLock<Option<HeldMutex>> = OnceLock::new();

fn main() {
    // The installer and its tests expect exactly this line, so they refuse a program
    // that takes updates from anywhere else.
    if env::args_os().nth(1).is_some_and(|arg| arg == "--version") {
        let source = if cfg!(feature = "test-source") {
            " test-source"
        } else {
            ""
        };
        println!("alweice-ml {}{source}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let mutex = MUTEX.get_or_init(|| running::hold_mutex(running::MUTEX_NAME).ok());

    let app_data = env::var_os("APPDATA").expect("Windows sets APPDATA");
    // Without it, only the licenses cannot be shown.
    let program = env::current_exe().unwrap_or_default();
    let files = ml_app::files(app_data, &program);
    let local_app_data = env::var_os("LOCALAPPDATA").expect("Windows sets LOCALAPPDATA");
    let folder = ml_app::update_folder(local_app_data);
    let updates = Arc::new(OnlineUpdates::new(folder, mutex.as_ref()));
    gpui_kit::application()
        .with_assets(ml_app::Icons)
        .run(|cx| {
            gpui_kit::init(cx);
            let window = gpui_kit::open_window(window_options(cx), cx, |window, cx| {
                ml_app::main_view(files, updates, window, cx)
            });
            cx.spawn(async move |_| {
                // Without a window nothing would ever end the process.
                window.await.expect("the window cannot be opened");
            })
            .detach();
        });
}

fn window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::centered(
            None,
            size(px(1280.0), px(800.0)),
            cx,
        )),
        titlebar: Some(TitlebarOptions {
            title: Some("Alweice-ML".into()),
            ..Default::default()
        }),
        ..Default::default()
    }
}
