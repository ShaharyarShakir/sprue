//! Sprue desktop app. No build logic here: that lives in `sprue-core`.
use gpui_kit::component::label::Label;
use gpui_kit::*;

struct Sprue;

impl Render for Sprue {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2()
            .child(Label::new("Sprue"))
            .child(Label::new("One config, one installable OS image."))
    }
}

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            let options = WindowOptions {
                app_id: Some("sprue".into()),
                titlebar: Some(TitlebarOptions {
                    title: Some("Sprue".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let window = gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| Sprue));
            cx.spawn(async move |cx| {
                if let Err(e) = window.await {
                    eprintln!("sprue: cannot open window: {e:#}");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
}
