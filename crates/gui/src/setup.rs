//! Which host tools are there. The check itself is in `sprue_core`.
use crate::ui;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName};
use gpui_kit::*;
use sprue_core::backend::ToolCheck;
use sprue_core::config::Distro;
use sprue_core::job::check_setup;

pub struct SetupView {
    /// `None` while checking.
    tools: Option<Vec<(Distro, Vec<ToolCheck>)>>,
    _check: Task<()>,
}

/// Runs the tools, so off the UI thread.
fn check(cx: &mut Context<SetupView>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        let tools = cx
            .background_executor()
            .spawn(async { check_setup() })
            .await;
        this.update(cx, |this, cx| {
            this.tools = Some(tools);
            cx.notify();
        })
        .ok();
    })
}

impl SetupView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            tools: None,
            _check: check(cx),
        }
    }
}

impl Render for SetupView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row = |tool: &ToolCheck| {
            let (icon, color) = match (tool.found, tool.to_build) {
                (true, _) => (IconName::CircleCheck, cx.theme().success),
                (false, true) => (IconName::CircleX, cx.theme().danger),
                (false, false) => (IconName::TriangleAlert, cx.theme().warning),
            };
            let need = if tool.to_build {
                "needed to build"
            } else {
                "needed for VM and install test"
            };
            let detail = if tool.found {
                tool.version.clone().unwrap_or_else(|| "found".into())
            } else {
                format!("missing: {}", tool.hint)
            };
            ui::card(cx)
                .flex_row()
                .items_start()
                .child(Icon::new(icon).flex_none().mt_1().text_color(color))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .items_center()
                                .child(ui::card_title(tool.name.clone()))
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(need),
                                ),
                        )
                        .child(div().text_sm().child(detail)),
                )
        };
        let mut rows = Vec::new();
        for (distro, tools) in self.tools.iter().flatten() {
            rows.push(ui::card_title(format!(
                "{} images",
                ui::distro_name(*distro)
            )));
            rows.extend(tools.iter().map(row));
        }
        let recheck = Button::new("recheck")
            .outline()
            .icon(IconName::RefreshCw)
            .label(if self.tools.is_some() {
                "Check again"
            } else {
                "Checking…"
            })
            .disabled(self.tools.is_none())
            .on_click(cx.listener(|this, _, _, cx| {
                this.tools = None;
                this._check = check(cx);
                cx.notify();
            }));
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(ui::header(
                "Setup check",
                "Host tools Sprue needs",
                [recheck.into_any_element()],
                cx,
            ))
            .child(ui::body("setup", rows))
    }
}
