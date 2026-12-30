#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
mod db;
mod duplicates;
mod filters;
mod model;
mod operations;
mod platform;
mod recycle_guard;
mod scan;
mod ui;
mod viewer;
use gpui::*;
fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1220.), px(810.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(940.), px(660.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("FilePilot".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| app::Pilot::new(window, cx)),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
#[cfg(test)]
mod tests;
