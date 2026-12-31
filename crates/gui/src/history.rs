//! Past jobs and their logs. The list comes from `sprue_core::history`.
use gpui_kit::component::button::Button;
use gpui_kit::component::label::Label;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use sprue_core::history::{self, HistoryEntry, Outcome};
use sprue_core::job::JobKind;

pub struct HistoryView {
    entries: Result<Vec<HistoryEntry>, String>,
}

impl HistoryView {
    pub fn new() -> Self {
        Self {
            entries: history::list().map_err(|e| e.to_string()),
        }
    }

    fn row(i: usize, entry: &HistoryEntry, cx: &mut Context<Self>) -> Div {
        let (text, color, detail) = match &entry.result {
            None => (
                "No result recorded".to_string(),
                cx.theme().muted_foreground,
                None,
            ),
            Some(result) => {
                let what = match result.kind {
                    JobKind::Build => "Build",
                    JobKind::InstallTest => "Install test",
                };
                match &result.outcome {
                    Outcome::Succeeded(r) => (
                        format!("{what} succeeded"),
                        cx.theme().success,
                        Some(format!("{}\nSHA-256: {}", r.iso_path, r.iso_sha256)),
                    ),
                    Outcome::Failed(e) => {
                        (format!("{what} failed"), cx.theme().danger, Some(e.clone()))
                    }
                    Outcome::Cancelled => (format!("{what} cancelled"), cx.theme().warning, None),
                }
            }
        };
        let log = entry.log.clone();
        let open_log = log.is_file().then(|| {
            Button::new(("log", i))
                .label("Open log")
                .on_click(cx.listener(move |_, _, _, cx| cx.open_with_system(&log)))
        });
        div()
            .flex()
            .flex_col()
            .gap_1()
            .pb_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex()
                    .gap_3()
                    .items_center()
                    .child(Label::new(entry.image.clone()))
                    .child(div().text_color(color).child(text))
                    .child(
                        div()
                            .flex_1()
                            .text_color(cx.theme().muted_foreground)
                            .child(history::age(entry.started)),
                    )
                    .children(open_log),
            )
            .children(detail.map(|d| div().text_sm().child(d)))
    }
}

impl Render for HistoryView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.entries {
            Err(e) => vec![div().text_color(cx.theme().danger).child(e.clone())],
            Ok(entries) if entries.is_empty() => vec![div().child("No builds yet.")],
            Ok(entries) => entries
                .iter()
                .enumerate()
                .map(|(i, entry)| Self::row(i, entry, cx))
                .collect(),
        };
        div()
            .id("history")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .child(Label::new("History"))
            .children(body)
    }
}
