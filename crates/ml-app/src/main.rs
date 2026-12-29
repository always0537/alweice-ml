// A release build is a window without a console next to it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;

use gpui_kit::{App, TitlebarOptions, WindowBounds, WindowOptions, px, size};

fn main() {
    let app_data = env::var_os("APPDATA").expect("Windows sets APPDATA");
    let state_file = ml_app::state_file(app_data);
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            let window = gpui_kit::open_window(window_options(cx), cx, |window, cx| {
                ml_app::main_view(state_file, window, cx)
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
