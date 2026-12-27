#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod ui;

use gpui::{prelude::*, *};
use gpui_platform_windows::WindowsPlatform;
use std::rc::Rc;

fn application() -> Application {
    let platform = WindowsPlatform::new(false).expect("无法初始化 Windows 图形界面");
    Application::with_platform(Rc::new(platform))
}

fn options(cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(1280.), px(840.)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(1000.), px(700.))),
        app_id: Some("com.wiztreediff.desktop".into()),
        titlebar: Some(TitlebarOptions {
            title: Some("WizTree Diff".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn main() {
    application().run(|cx| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        cx.open_window(options(cx), |window, cx| {
            cx.new(|cx| ui::Workspace::new(window, cx))
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    })
}
