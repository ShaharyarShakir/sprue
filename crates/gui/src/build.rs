//! Build view. The job and its state live in `sprue_core::job`.
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Selectable as _};
use gpui_kit::*;
use sprue_core::config::Config;
use sprue_core::job::{BuildJob, BuildState};
use std::time::Duration;

const REFRESH: Duration = Duration::from_millis(100);

pub struct BuildView {
    /// Kept so that retry builds the same config.
    cfg: Config,
    job: BuildJob,
    scroll: UniformListScrollHandle,
    follow: bool,
    /// Why a retry could not start.
    message: Option<String>,
    _poll: Task<()>,
}

fn poll(cx: &mut Context<BuildView>) -> Task<()> {
    cx.spawn(async move |this, cx| loop {
        cx.background_executor().timer(REFRESH).await;
        let running = this.update(cx, |this, cx| {
            if this.job.poll() {
                if this.follow {
                    this.scroll.scroll_to_bottom();
                }
                cx.notify();
            }
            this.job.is_running()
        });
        if !matches!(running, Ok(true)) {
            break;
        }
    })
}

impl BuildView {
    pub fn new(cfg: Config, job: BuildJob, cx: &mut Context<Self>) -> Self {
        Self {
            cfg,
            job,
            scroll: UniformListScrollHandle::new(),
            follow: true,
            message: None,
            _poll: poll(cx),
        }
    }

    pub fn is_running(&self) -> bool {
        self.job.is_running()
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.job.cancel();
        cx.notify();
    }

    fn retry(&mut self, cx: &mut Context<Self>) {
        match BuildJob::start(self.cfg.clone()) {
            Ok(job) => {
                self.job = job;
                self.follow = true;
                self.message = None;
                self._poll = poll(cx);
            }
            Err(e) => self.message = Some(e.to_string()),
        }
        cx.notify();
    }
}

impl Render for BuildView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (status, color) = match self.job.state() {
            BuildState::Running if self.job.is_cancelling() => {
                ("Cancelling…".to_string(), cx.theme().warning)
            }
            BuildState::Running => ("Building…".to_string(), cx.theme().foreground),
            BuildState::Succeeded(r) => (
                format!("ISO: {}\nSHA-256: {}", r.iso_path, r.iso_sha256),
                cx.theme().success,
            ),
            BuildState::Failed(e) => (e.clone(), cx.theme().danger),
            BuildState::Cancelled => ("Cancelled".to_string(), cx.theme().warning),
        };

        let count = self.job.stages().len();
        let done = matches!(self.job.state(), BuildState::Succeeded(_));
        let stages = self.job.stages().iter().enumerate().map(|(i, name)| {
            let (mark, color) = match self.job.state() {
                _ if done || i + 1 < count => ("✓", cx.theme().success),
                BuildState::Running => ("▶", cx.theme().foreground),
                _ => ("✗", cx.theme().danger),
            };
            div().text_color(color).child(format!("{mark} {name}"))
        });

        let lines = uniform_list(
            "log",
            self.job.log().len(),
            cx.processor(|this, range: std::ops::Range<usize>, _, _| {
                let log = this.job.log();
                range
                    .filter_map(|i| log.get(i))
                    .map(|line| div().whitespace_nowrap().child(line.clone()))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();

        let running = self.job.is_running();
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .child(Label::new(format!("Build of '{}'", self.cfg.name)))
            .child(div().flex().flex_wrap().gap_3().children(stages))
            .child(div().text_color(color).child(status))
            .children(
                self.message
                    .clone()
                    .map(|m| div().text_color(cx.theme().danger).child(m)),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .p_2()
                    .border_1()
                    .border_color(cx.theme().border)
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_sm()
                    .child(lines),
            )
            .child(
                Label::new(format!("Full log: {}", self.job.log_file().display()))
                    .text_color(cx.theme().muted_foreground),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(if running {
                        Button::new("cancel")
                            .danger()
                            .label("Cancel")
                            .on_click(cx.listener(|this, _, _, cx| this.cancel(cx)))
                    } else {
                        Button::new("retry")
                            .primary()
                            .label(if done { "Build again" } else { "Retry" })
                            .on_click(cx.listener(|this, _, _, cx| this.retry(cx)))
                    })
                    .child(
                        Button::new("follow")
                            .outline()
                            .selected(self.follow)
                            .label("Follow log")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.follow = !this.follow;
                                if this.follow {
                                    this.scroll.scroll_to_bottom();
                                }
                                cx.notify();
                            })),
                    )
                    .child(Button::new("open-log").label("Open log").on_click(
                        cx.listener(|this, _, _, cx| cx.open_with_system(this.job.log_file())),
                    )),
            )
    }
}
