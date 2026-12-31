//! Sprue desktop app. No build logic here: that lives in `sprue-core`.
mod build;
mod editor;
mod history;
mod setup;
mod ui;

use editor::ImageEditor;
use gpui_kit::*;

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            ui::apply_theme(cx);
            let options = WindowOptions {
                app_id: Some("sprue".into()),
                titlebar: Some(TitlebarOptions {
                    title: Some("Sprue".into()),
                    ..Default::default()
                }),
                window_min_size: Some(size(px(860.), px(560.))),
                ..Default::default()
            };
            let window = gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| ImageEditor::new(window, cx))
            });
            cx.spawn(async move |cx| {
                if let Err(e) = window.await {
                    eprintln!("sprue: cannot open window: {e:#}");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
}
