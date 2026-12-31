//! Which host tools are there. The check itself is in `sprue_core`.
use gpui_kit::component::button::Button;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Disableable as _};
use gpui_kit::*;
use sprue_core::backend::ToolCheck;
use sprue_core::job::check_setup;

pub struct SetupView {
    /// `None` while checking.
    tools: Option<Vec<(ToolCheck, bool)>>,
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
        let rows = self.tools.iter().flatten().map(|(tool, to_build)| {
            let (mark, color) = match (tool.found, to_build) {
                (true, _) => ("✓", cx.theme().success),
                (false, true) => ("✗", cx.theme().danger),
                (false, false) => ("✗", cx.theme().warning),
            };
            let need = if *to_build {
                "needed to build"
            } else {
                "needed for VM and install test"
            };
            let detail = if tool.found {
                tool.version.clone().unwrap_or_else(|| "found".into())
            } else {
                format!("missing: {}", tool.hint)
            };
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_color(color)
                        .child(format!("{mark} {} ({need})", tool.name)),
                )
                .child(div().text_sm().child(detail))
        });
        div()
            .id("setup")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .child(Label::new("Setup check"))
            .children(rows)
            .child(
                div().flex().child(
                    Button::new("recheck")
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
                        })),
                ),
            )
    }
}
