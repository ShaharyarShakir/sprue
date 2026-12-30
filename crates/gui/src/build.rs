//! Build and result view. Jobs and their state live in `sprue_core`.
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Selectable as _};
use gpui_kit::*;
use sprue_core::backend::BuildDirs;
use sprue_core::config::Config;
use sprue_core::job::{BuildJob, BuildState, JobKind};
use sprue_core::record::BuildRecord;
use sprue_core::vm::Desktop;
use std::path::Path;
use std::time::Duration;

const REFRESH: Duration = Duration::from_millis(100);

pub struct BuildView {
    /// Kept so that retry builds the same config.
    cfg: Config,
    job: BuildJob,
    /// The ISO of the last successful build.
    record: Option<BuildRecord>,
    vm: Option<Desktop>,
    scroll: UniformListScrollHandle,
    follow: bool,
    /// Why a retry or VM failed.
    message: Option<String>,
    _poll: Task<()>,
    _watch_vm: Option<Task<()>>,
}

fn poll(cx: &mut Context<BuildView>) -> Task<()> {
    cx.spawn(async move |this, cx| loop {
        cx.background_executor().timer(REFRESH).await;
        let running = this.update(cx, |this, cx| {
            if this.job.poll() {
                if let BuildState::Succeeded(record) = this.job.state() {
                    this.record = Some(record.clone());
                }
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
            record: None,
            vm: None,
            scroll: UniformListScrollHandle::new(),
            follow: true,
            message: None,
            _poll: poll(cx),
            _watch_vm: None,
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
        match self.job.kind() {
            JobKind::Build => {
                let job = BuildJob::start(self.cfg.clone());
                self.run(job, cx);
            }
            JobKind::InstallTest => self.install_test(cx),
        }
    }

    fn install_test(&mut self, cx: &mut Context<Self>) {
        let Some(record) = self.record.clone() else {
            return;
        };
        let job = BuildJob::start_install_test(self.cfg.clone(), record);
        self.run(job, cx);
    }

    fn run(&mut self, job: sprue_core::Result<BuildJob>, cx: &mut Context<Self>) {
        match job {
            Ok(job) => {
                // A new build replaces the ISO the old record points at.
                if job.kind() == JobKind::Build {
                    self.record = None;
                }
                self.job = job;
                self.follow = true;
                self.message = None;
                self._poll = poll(cx);
            }
            Err(e) => self.message = Some(e.to_string()),
        }
        cx.notify();
    }

    fn boot(&mut self, cx: &mut Context<Self>) {
        let Some(record) = &self.record else { return };
        let started = BuildDirs::for_config(&self.cfg)
            .and_then(|dirs| Desktop::boot(Path::new(&record.iso_path), &dirs));
        match started {
            Ok(vm) => {
                self.vm = Some(vm);
                self.message = None;
                self._watch_vm = Some(cx.spawn(async move |this, cx| loop {
                    cx.background_executor().timer(REFRESH).await;
                    let running = this.update(cx, |this, cx| {
                        let Some(end) = this.vm.as_mut().and_then(Desktop::poll) else {
                            return true;
                        };
                        this.vm = None;
                        this.message = end.err().map(|e| e.to_string());
                        cx.notify();
                        false
                    });
                    if !matches!(running, Ok(true)) {
                        break;
                    }
                }));
            }
            Err(e) => self.message = Some(e.to_string()),
        }
        cx.notify();
    }

    fn result(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let record = self.record.as_ref()?;
        let idle = !self.job.is_running();
        let info = format!(
            "ISO: {}\nSize: {:.2} GiB\nSHA-256: {}",
            record.iso_path,
            record.iso_size as f64 / f64::from(1u32 << 30),
            record.iso_sha256
        );
        Some(
            div().flex().flex_col().gap_2().child(info).child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("open-folder")
                            .label("Open folder")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let iso = this.record.as_ref().map(|r| Path::new(&r.iso_path));
                                if let Some(dir) = iso.and_then(Path::parent) {
                                    cx.open_with_system(dir);
                                }
                            })),
                    )
                    .child(
                        Button::new("boot")
                            .label(if self.vm.is_some() {
                                "VM running"
                            } else {
                                "Boot in VM"
                            })
                            .disabled(self.vm.is_some())
                            .on_click(cx.listener(|this, _, _, cx| this.boot(cx))),
                    )
                    .child(
                        Button::new("install-test")
                            .label("Run install test")
                            .disabled(!idle)
                            .on_click(cx.listener(|this, _, _, cx| this.install_test(cx))),
                    ),
            ),
        )
    }
}

impl Render for BuildView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let testing = self.job.kind() == JobKind::InstallTest;
        let (status, color) = match self.job.state() {
            BuildState::Running if self.job.is_cancelling() => {
                ("Cancelling…".to_string(), cx.theme().warning)
            }
            BuildState::Running if testing => {
                ("Running install test…".to_string(), cx.theme().foreground)
            }
            BuildState::Running => ("Building…".to_string(), cx.theme().foreground),
            BuildState::Succeeded(_) if testing => {
                ("Install test passed".to_string(), cx.theme().success)
            }
            BuildState::Succeeded(_) => ("Build succeeded".to_string(), cx.theme().success),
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
            .children(self.result(cx))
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
                            .label(match (testing, done) {
                                (false, true) => "Build again",
                                (false, false) => "Retry",
                                (true, _) => "Run test again",
                            })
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
