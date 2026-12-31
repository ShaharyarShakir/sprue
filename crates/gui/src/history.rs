//! Past jobs and their logs. The list comes from `sprue_core::history`.
use crate::ui;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, IconName};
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
                .ghost()
                .icon(IconName::ExternalLink)
                .label("Open log")
                .on_click(cx.listener(move |_, _, _, cx| cx.open_with_system(&log)))
        });
        ui::card(cx)
            .gap_2()
            .child(
                div()
                    .flex()
                    .gap_3()
                    .items_center()
                    .child(div().size(px(8.)).flex_none().rounded_full().bg(color))
                    .child(ui::card_title(entry.image.clone()))
                    .child(div().text_color(color).child(text))
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(history::age(entry.started)),
                    )
                    .children(open_log),
            )
            .children(detail.map(|d| {
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(d)
            }))
    }
}

impl Render for HistoryView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = match &self.entries {
            Err(e) => vec![ui::banner(
                IconName::CircleX,
                cx.theme().danger,
                e.clone(),
                cx,
            )],
            Ok(entries) if entries.is_empty() => vec![ui::empty(
                "No builds yet",
                "Finished builds and install tests show up here.",
                cx,
            )],
            Ok(entries) => entries
                .iter()
                .enumerate()
                .map(|(i, entry)| Self::row(i, entry, cx))
                .collect(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(ui::header("History", "Past builds and their logs", [], cx))
            .child(ui::body("history", rows))
    }
}
