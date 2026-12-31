//! Image list and editor. All build, file and validation logic is in `sprue-core`.
use crate::build::BuildView;
use crate::history::HistoryView;
use crate::setup::SetupView;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Selectable as _};
use gpui_kit::*;
use sprue_core::config::{Config, Distro, PackageSet};
use sprue_core::images::{Entry, ImageStore};
use sprue_core::job::BuildJob;
use std::time::Duration;

/// The open image: what is on disk and the fields not held by an input.
struct Open {
    saved: Config,
    draft: Config,
}

/// What the main area shows.
enum Page {
    Editor,
    Build,
    History(Entity<HistoryView>),
    Setup(Entity<SetupView>),
}

pub struct ImageEditor {
    store: Option<ImageStore>,
    entries: Vec<Entry>,
    open: Option<Open>,
    /// Outcome of the last file action.
    message: Option<String>,
    /// The running or last build.
    build: Option<(Entity<BuildView>, Subscription)>,
    page: Page,
    name: Entity<InputState>,
    hostname: Entity<InputState>,
    locale: Entity<InputState>,
    timezone: Entity<InputState>,
    keyboard: Entity<InputState>,
    packages: Entity<TextareaState>,
    _subscriptions: Vec<Subscription>,
}

fn packages_of(cfg: &Config) -> String {
    let set = match cfg.distro {
        Distro::Arch => &cfg.arch,
        _ => &cfg.nixos,
    };
    set.as_ref()
        .map_or_else(String::new, |s| s.packages.join("\n"))
}

fn set_packages(cfg: &mut Config, text: &str) {
    // The editor has no AUR field yet: keep what the file had.
    let aur = cfg.arch.as_ref().map(|a| a.aur.clone()).unwrap_or_default();
    let mut set = PackageSet {
        packages: text.split_whitespace().map(String::from).collect(),
        aur: Vec::new(),
    };
    match cfg.distro {
        Distro::Arch => {
            set.aur = aur;
            cfg.arch = Some(set);
        }
        _ => cfg.nixos = Some(set),
    }
}

impl ImageEditor {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut input = || cx.new(|cx| InputState::new(window, cx));
        let [name, hostname, locale, timezone, keyboard] =
            [input(), input(), input(), input(), input()];
        let packages = cx.new(|cx| TextareaState::new(window, cx).rows(10));

        // Re-render on every keystroke so validation is live.
        let changed = |_: &mut Self, event: &InputEvent, cx: &mut Context<Self>| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        };
        let mut subscriptions: Vec<Subscription> =
            [&name, &hostname, &locale, &timezone, &keyboard]
                .into_iter()
                .map(|i| cx.subscribe(i, move |this, _, e, cx| changed(this, e, cx)))
                .collect();
        subscriptions.push(cx.subscribe(&packages, move |this, _, e, cx| changed(this, e, cx)));

        let (store, message) = match ImageStore::user() {
            Ok(s) => (Some(s), None),
            Err(e) => (None, Some(e.to_string())),
        };
        let mut this = Self {
            store,
            entries: Vec::new(),
            open: None,
            message,
            build: None,
            page: Page::Editor,
            name,
            hostname,
            locale,
            timezone,
            keyboard,
            packages,
            _subscriptions: subscriptions,
        };
        this.refresh();

        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            weak.update(cx, |this, cx| {
                if this.building(cx) {
                    this.confirm_quit(window, cx);
                    return false;
                }
                if !this.dirty(cx) {
                    return true;
                }
                this.confirm_discard(window, cx, |_, window, _| window.remove_window());
                false
            })
            .unwrap_or(true)
        });
        this
    }

    fn building(&self, cx: &App) -> bool {
        self.build
            .as_ref()
            .is_some_and(|(view, _)| view.read(cx).is_running())
    }

    fn start_build(&mut self, cx: &mut Context<Self>) {
        let Some(open) = &self.open else { return };
        let cfg = open.saved.clone();
        match BuildJob::start(cfg.clone()) {
            Ok(job) => {
                let view = cx.new(|cx| BuildView::new(cfg, job, cx));
                // The sidebar and the build button follow the job's state.
                let watch = cx.observe(&view, |_, _, cx| cx.notify());
                self.build = Some((view, watch));
                self.page = Page::Build;
                self.message = None;
            }
            Err(e) => self.message = Some(e.to_string()),
        }
        cx.notify();
    }

    /// Closing while building: stop the build first, so nix is not left running.
    fn confirm_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = window.prompt(
            PromptLevel::Warning,
            "A build or install test is running. Cancel it and quit?",
            None,
            &["Keep running", "Cancel it and quit"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await != Ok(1) {
                return;
            }
            this.update(cx, |this, cx| {
                if let Some((view, _)) = &this.build {
                    view.update(cx, |view, cx| view.cancel(cx));
                }
            })
            .ok();
            while this
                .update(cx, |this, cx| this.building(cx))
                .unwrap_or(false)
            {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
            }
            this.update_in(cx, |this, window, cx| {
                this.confirm_discard(window, cx, |_, window, _| window.remove_window());
            })
            .ok();
        })
        .detach();
    }

    fn refresh(&mut self) {
        let Some(store) = &self.store else { return };
        match store.list() {
            Ok(entries) => self.entries = entries,
            Err(e) => self.message = Some(e.to_string()),
        }
    }

    /// The config as currently shown, valid or not.
    fn current(&self, cx: &App) -> Option<Config> {
        let mut cfg = self.open.as_ref()?.draft.clone();
        let text = |i: &Entity<InputState>| i.read(cx).value().trim().to_string();
        cfg.name = text(&self.name);
        cfg.hostname = text(&self.hostname);
        cfg.locale = text(&self.locale);
        cfg.timezone = text(&self.timezone);
        cfg.keyboard = text(&self.keyboard);
        set_packages(&mut cfg, &self.packages.read(cx).value());
        Some(cfg)
    }

    fn dirty(&self, cx: &App) -> bool {
        match (&self.open, self.current(cx)) {
            (Some(open), Some(now)) => open.saved != now,
            _ => false,
        }
    }

    fn show(&mut self, cfg: Config, window: &mut Window, cx: &mut Context<Self>) {
        for (input, value) in [
            (&self.name, &cfg.name),
            (&self.hostname, &cfg.hostname),
            (&self.locale, &cfg.locale),
            (&self.timezone, &cfg.timezone),
            (&self.keyboard, &cfg.keyboard),
        ] {
            input.update(cx, |i, cx| i.set_value(value.clone(), window, cx));
        }
        let text = packages_of(&cfg);
        self.packages
            .update(cx, |i, cx| i.set_value(text, window, cx));
        self.open = Some(Open {
            saved: cfg.clone(),
            draft: cfg,
        });
        self.page = Page::Editor;
        cx.notify();
    }

    /// Run `then` now, or after the user agrees to drop unsaved changes.
    fn confirm_discard(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if !self.dirty(cx) {
            return then(self, window, cx);
        }
        let answer = window.prompt(
            PromptLevel::Warning,
            "Discard unsaved changes?",
            None,
            &["Cancel", "Discard"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(1) {
                this.update_in(cx, |this, window, cx| {
                    if let Some(open) = &this.open {
                        let saved = open.saved.clone();
                        this.show(saved, window, cx);
                    }
                    then(this, window, cx)
                })
                .ok();
            }
        })
        .detach();
    }

    /// Run a store action that yields the image to show next.
    fn act(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        action: impl FnOnce(&ImageStore) -> sprue_core::Result<Config>,
    ) {
        let Some(store) = &self.store else { return };
        let result = action(store);
        self.refresh();
        match result {
            Ok(cfg) => {
                self.message = None;
                self.show(cfg, window, cx);
            }
            Err(e) => self.message = Some(e.to_string()),
        }
        cx.notify();
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(cfg), Some(open)) = (self.current(cx), &self.open) else {
            return;
        };
        let previous = open.saved.name.clone();
        self.act(window, cx, move |store| {
            store.save(&cfg, Some(&previous))?;
            Ok(cfg)
        });
    }

    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = &self.open else { return };
        let name = open.saved.name.clone();
        let answer = window.prompt(
            PromptLevel::Critical,
            &format!("Delete image '{name}'?"),
            Some("Its config file is removed. Built ISOs are kept."),
            &["Cancel", "Delete"],
            cx,
        );
        cx.spawn(async move |this, cx| {
            if answer.await == Ok(1) {
                this.update(cx, |this, cx| {
                    let Some(store) = &this.store else { return };
                    match store.delete(&name) {
                        Ok(()) => {
                            this.open = None;
                            this.message = None;
                        }
                        Err(e) => this.message = Some(e.to_string()),
                    }
                    this.refresh();
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let picked = paths.await;
            this.update_in(cx, |this, window, cx| match picked {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.first() {
                        this.act(window, cx, |store| store.import(path));
                    }
                }
                Ok(Err(e)) => {
                    this.message = Some(format!("cannot open the file picker: {e:#}"));
                    cx.notify();
                }
                _ => {}
            })
            .ok();
        })
        .detach();
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.open.as_ref().map(|o| o.saved.name.as_str());
        let rows = self.entries.iter().map(|entry| {
            let name = entry.name.clone();
            let label = match entry.config {
                Ok(_) => entry.name.clone(),
                Err(_) => format!("{} (broken)", entry.name),
            };
            Button::new(SharedString::from(format!("image-{name}")))
                .ghost()
                .selected(selected == Some(name.as_str()))
                .label(label)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let name = name.clone();
                    this.confirm_discard(window, cx, move |this, window, cx| {
                        this.act(window, cx, |store| store.load(&name))
                    });
                }))
        });
        div()
            .w(px(220.))
            .h_full()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .border_r_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("new")
                    .primary()
                    .label("New image")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.confirm_discard(window, cx, |this, window, cx| {
                            this.act(window, cx, ImageStore::create)
                        });
                    })),
            )
            .child(
                Button::new("import")
                    .label("Import file…")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.confirm_discard(window, cx, Self::import);
                    })),
            )
            .children(self.build.as_ref().map(|_| {
                Button::new("show-build")
                    .outline()
                    .selected(matches!(self.page, Page::Build))
                    .label(if self.building(cx) {
                        "Build running…"
                    } else {
                        "Last build"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page = match this.page {
                            Page::Build => Page::Editor,
                            _ => Page::Build,
                        };
                        cx.notify();
                    }))
            }))
            .child(
                div()
                    .id("images")
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(rows),
            )
            // Each page is made anew when opened, so it shows the present state.
            .child(
                Button::new("history")
                    .ghost()
                    .selected(matches!(self.page, Page::History(_)))
                    .label("History")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page = match this.page {
                            Page::History(_) => Page::Editor,
                            _ => Page::History(cx.new(|_| HistoryView::new())),
                        };
                        cx.notify();
                    })),
            )
            .child(
                Button::new("setup")
                    .ghost()
                    .selected(matches!(self.page, Page::Setup(_)))
                    .label("Setup check")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page = match this.page {
                            Page::Setup(_) => Page::Editor,
                            _ => Page::Setup(cx.new(SetupView::new)),
                        };
                        cx.notify();
                    })),
            )
    }

    fn form(&self, cfg: Config, cx: &mut Context<Self>) -> impl IntoElement {
        let dirty = self.dirty(cx);
        let invalid = cfg.validate().err().map(|e| e.to_string());
        let unbuildable = sprue_core::check_buildable(&cfg)
            .err()
            .map(|e| e.to_string());
        let can_build = !dirty && invalid.is_none() && unbuildable.is_none() && !self.building(cx);
        let (status, color) = match (&invalid, unbuildable) {
            (Some(e), _) => (e.clone(), cx.theme().danger),
            (None, Some(e)) => (format!("Can be saved, not built: {e}"), cx.theme().warning),
            (None, None) => ("Config is valid".to_string(), cx.theme().success),
        };

        let field = |label: &'static str, input: &Entity<InputState>| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(Label::new(label))
                .child(Input::new(input))
        };
        let distro = |label: &'static str, value: Distro| {
            Button::new(label)
                .outline()
                .selected(cfg.distro == value)
                .label(label)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let Some(mut draft) = this.current(cx) else {
                        return;
                    };
                    draft.distro = value;
                    // Each distro keeps its own package list.
                    let text = packages_of(&draft);
                    this.packages
                        .update(cx, |i, cx| i.set_value(text, window, cx));
                    if let Some(open) = &mut this.open {
                        open.draft = draft;
                    }
                    cx.notify();
                }))
        };

        div()
            .id("form")
            .flex_1()
            .h_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .child(field("Name", &self.name))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(Label::new("Distro"))
                    .child(distro("NixOS", Distro::Nixos))
                    .child(distro("Arch", Distro::Arch)),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(Label::new("Desktop"))
                    .child(
                        Button::new("hyprland")
                            .outline()
                            .selected(cfg.desktop == "hyprland")
                            .label("Hyprland")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(open) = &mut this.open {
                                    open.draft.desktop = "hyprland".into();
                                    cx.notify();
                                }
                            })),
                    ),
            )
            .child(field("Hostname", &self.hostname))
            .child(field("Locale", &self.locale))
            .child(field("Time zone", &self.timezone))
            .child(field("Keyboard layout", &self.keyboard))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(Label::new("Packages (one per line)"))
                    .child(Textarea::new(&self.packages)),
            )
            .child(div().text_color(color).child(status))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .disabled(!dirty || invalid.is_some())
                            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
                    )
                    .child(
                        Button::new("build")
                            .label("Build ISO")
                            .disabled(!can_build)
                            .on_click(cx.listener(|this, _, _, cx| this.start_build(cx))),
                    )
                    .child(
                        Button::new("duplicate")
                            .label("Duplicate")
                            .disabled(dirty)
                            .on_click(cx.listener(|this, _, window, cx| {
                                let Some(open) = &this.open else { return };
                                let name = open.saved.name.clone();
                                this.act(window, cx, |store| store.duplicate(&name));
                            })),
                    )
                    .child(
                        Button::new("delete")
                            .danger()
                            .label("Delete")
                            .on_click(cx.listener(|this, _, window, cx| this.delete(window, cx))),
                    ),
            )
    }
}

impl Render for ImageEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = match &self.page {
            Page::Editor => None,
            Page::Build => self
                .build
                .as_ref()
                .map(|(view, _)| view.clone().into_any_element()),
            Page::History(view) => Some(view.clone().into_any_element()),
            Page::Setup(view) => Some(view.clone().into_any_element()),
        };
        let main = match (page, self.current(cx)) {
            (Some(page), _) => div()
                .flex_1()
                .min_w_0()
                .h_full()
                .child(page)
                .into_any_element(),
            (None, Some(cfg)) => self.form(cfg, cx).into_any_element(),
            (None, None) => div()
                .flex_1()
                .p_4()
                .child(Label::new(
                    "Select an image, or create one from the embedded template.",
                ))
                .into_any_element(),
        };
        let message = self
            .message
            .clone()
            .map(|m| div().p_2().text_color(cx.theme().danger).child(m));
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.sidebar(cx))
                    .child(main),
            )
            .children(message)
    }
}
