//! Image list and editor. All build, file and validation logic is in `sprue-core`.
use crate::build::BuildView;
use crate::history::HistoryView;
use crate::setup::SetupView;
use crate::ui;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, Selectable as _};
use gpui_kit::*;
use sprue_core::arch::aur_packages;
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
    // AUR packages have their own buttons, which change the draft directly.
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

/// The AUR packages to offer: the ones Sprue can build, then any others the
/// file has, so that they can be removed.
fn aur_choices(cfg: &Config) -> Vec<String> {
    let mut names: Vec<String> = aur_packages().map(String::from).collect();
    for name in cfg.arch.iter().flat_map(|a| &a.aur) {
        if !names.contains(name) {
            names.push(name.clone());
        }
    }
    names
}

/// Add or remove an AUR package. The list stays in the order of the choices.
fn toggle_aur(cfg: &mut Config, name: &str) {
    let choices = aur_choices(cfg);
    let aur = &mut cfg.arch.get_or_insert_default().aur;
    let add = !aur.iter().any(|a| a == name);
    *aur = choices
        .into_iter()
        .filter(|c| if c == name { add } else { aur.contains(c) })
        .collect();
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

    /// Closing while building: stop the build first, so its tools are not left running.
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

    fn nav(&self, id: &'static str, icon: IconName, label: &'static str, selected: bool) -> Button {
        Button::new(id)
            .ghost()
            .w_full()
            .icon(icon)
            .label(label)
            .child(div().flex_1())
            .selected(selected)
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let editing = matches!(self.page, Page::Editor);
        let selected = self.open.as_ref().map(|o| o.saved.name.as_str());
        let rows = self.entries.iter().map(|entry| {
            let name = entry.name.clone();
            let (icon, label) = match entry.config {
                Ok(_) => (IconName::HardDrive, entry.name.clone()),
                Err(_) => (IconName::TriangleAlert, format!("{} (broken)", entry.name)),
            };
            Button::new(SharedString::from(format!("image-{name}")))
                .ghost()
                .w_full()
                .flex_none()
                .selected(editing && selected == Some(name.as_str()))
                .icon(icon)
                .label(label)
                .child(div().flex_1())
                .on_click(cx.listener(move |this, _, window, cx| {
                    let name = name.clone();
                    this.confirm_discard(window, cx, move |this, window, cx| {
                        this.act(window, cx, |store| store.load(&name))
                    });
                }))
        });
        let brand = div()
            .flex()
            .items_center()
            .gap_3()
            .px_1()
            .pb_2()
            .child(ui::logo(36.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_lg().font_weight(FontWeight::BOLD).child("Sprue"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child("OS image builder"),
                    ),
            );
        div()
            .w(px(232.))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .border_r_1()
            .border_color(cx.theme().sidebar_border)
            .bg(cx.theme().sidebar)
            .child(brand)
            .child(
                Button::new("new")
                    .primary()
                    .icon(IconName::Plus)
                    .label("New image")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.confirm_discard(window, cx, |this, window, cx| {
                            this.act(window, cx, ImageStore::create)
                        });
                    })),
            )
            .child(
                Button::new("import")
                    .outline()
                    .icon(IconName::FolderOpen)
                    .label("Import file…")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.confirm_discard(window, cx, Self::import);
                    })),
            )
            .child(
                div()
                    .pt_3()
                    .px_2()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().muted_foreground)
                    .child("IMAGES"),
            )
            .child(
                div()
                    .id("images")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(rows),
            )
            .children(self.build.as_ref().map(|_| {
                let (icon, label) = if self.building(cx) {
                    (IconName::LoaderCircle, "Build running…")
                } else {
                    (IconName::SquareTerminal, "Last build")
                };
                self.nav("show-build", icon, label, matches!(self.page, Page::Build))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page = match this.page {
                            Page::Build => Page::Editor,
                            _ => Page::Build,
                        };
                        cx.notify();
                    }))
            }))
            // Each page is made anew when opened, so it shows the present state.
            .child(
                self.nav(
                    "history",
                    IconName::Inbox,
                    "History",
                    matches!(self.page, Page::History(_)),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.page = match this.page {
                        Page::History(_) => Page::Editor,
                        _ => Page::History(cx.new(|_| HistoryView::new())),
                    };
                    cx.notify();
                })),
            )
            .child(
                self.nav(
                    "setup",
                    IconName::Settings,
                    "Setup check",
                    matches!(self.page, Page::Setup(_)),
                )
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
        let (icon, status, color) = match (&invalid, unbuildable) {
            (Some(e), _) => (IconName::CircleX, e.clone(), cx.theme().danger),
            (None, Some(e)) => (
                IconName::TriangleAlert,
                format!("Can be saved, not built: {e}"),
                cx.theme().warning,
            ),
            (None, None) => (
                IconName::CircleCheck,
                "Config is valid".to_string(),
                cx.theme().success,
            ),
        };

        let distro = |value: Distro| {
            let label = ui::distro_name(value);
            let button = Button::new(label);
            let button = if cfg.distro == value {
                button.primary()
            } else {
                button.outline()
            };
            button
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
        let hyprland = Button::new("hyprland");
        let hyprland = if cfg.desktop == "hyprland" {
            hyprland.primary()
        } else {
            hyprland.outline()
        };
        let hyprland = hyprland
            .selected(cfg.desktop == "hyprland")
            .label("Hyprland")
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(open) = &mut this.open {
                    open.draft.desktop = "hyprland".into();
                    cx.notify();
                }
            }));

        let title = match cfg.name.as_str() {
            "" => "Unnamed image".to_string(),
            name => name.to_string(),
        };
        let subtitle = if dirty { "Unsaved changes" } else { "Saved" };
        let actions = [
            Button::new("duplicate")
                .ghost()
                .icon(IconName::Copy)
                .label("Duplicate")
                .disabled(dirty)
                .on_click(cx.listener(|this, _, window, cx| {
                    let Some(open) = &this.open else { return };
                    let name = open.saved.name.clone();
                    this.act(window, cx, |store| store.duplicate(&name));
                }))
                .into_any_element(),
            Button::new("delete")
                .ghost()
                .icon(IconName::Delete)
                .label("Delete")
                .on_click(cx.listener(|this, _, window, cx| this.delete(window, cx)))
                .into_any_element(),
            Button::new("save")
                .outline()
                .icon(IconName::Check)
                .label("Save")
                .disabled(!dirty || invalid.is_some())
                .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                .into_any_element(),
            Button::new("build")
                .primary()
                .icon(IconName::Play)
                .label("Build ISO")
                .disabled(!can_build)
                .on_click(cx.listener(|this, _, _, cx| this.start_build(cx)))
                .into_any_element(),
        ];

        let choices = |label: &'static str, buttons: Vec<Button>, cx: &App| {
            ui::field(label, div().flex().gap_2().children(buttons), cx)
        };
        let cell = |label: &'static str, input: &Entity<InputState>, cx: &App| {
            ui::field(label, Input::new(input), cx)
                .flex_1()
                .min_w(px(220.))
        };
        let image = ui::card(cx)
            .child(ui::card_title("Image"))
            .child(ui::field("Name", Input::new(&self.name), cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_6()
                    .child(choices(
                        "Distro",
                        vec![distro(Distro::Nixos), distro(Distro::Arch)],
                        cx,
                    ))
                    .child(choices("Desktop", vec![hyprland], cx)),
            );
        let system = ui::card(cx).child(ui::card_title("System")).child(
            div()
                .flex()
                .flex_wrap()
                .gap_3()
                .child(cell("Hostname", &self.hostname, cx))
                .child(cell("Locale", &self.locale, cx))
                .child(cell("Time zone", &self.timezone, cx))
                .child(cell("Keyboard layout", &self.keyboard, cx)),
        );
        let count = self.packages.read(cx).value().split_whitespace().count();
        let packages = ui::card(cx)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(ui::card_title("Packages"))
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{count} listed, one per line")),
                    ),
            )
            .child(
                div()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(Textarea::new(&self.packages)),
            );

        let aur = (cfg.distro == Distro::Arch).then(|| {
            let buttons = aur_choices(&cfg).into_iter().map(|name| {
                let on = cfg.arch.as_ref().is_some_and(|a| a.aur.contains(&name));
                let button = Button::new(SharedString::from(format!("aur-{name}")));
                let button = if on {
                    button.primary()
                } else {
                    button.outline()
                };
                button
                    .selected(on)
                    .label(name.clone())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(open) = &mut this.open {
                            toggle_aur(&mut open.draft, &name);
                            cx.notify();
                        }
                    }))
            });
            let buttons: Vec<Button> = buttons.collect();
            ui::card(cx)
                .child(ui::card_title("AUR packages"))
                .child(div().flex().flex_wrap().gap_2().children(buttons))
        });

        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(ui::header(title, subtitle, actions, cx))
            .child(ui::body(
                "form",
                [ui::banner(icon, color, status, cx), image, system, packages]
                    .into_iter()
                    .chain(aur),
            ))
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
            (None, None) => ui::empty(
                "No image open",
                "Select an image, or create one from the embedded template.",
                cx,
            )
            .flex_1()
            .into_any_element(),
        };
        let message = self.message.clone().map(|m| {
            div()
                .p_2()
                .child(ui::banner(IconName::CircleX, cx.theme().danger, m, cx))
        });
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

#[cfg(test)]
mod tests {
    use super::*;
    // `gpui_kit::*` has a `test` macro of its own.
    use core::prelude::v1::test;

    #[test]
    fn aur_toggles_keep_order_and_survive_package_edits() {
        let text = include_str!("../../../images/embedded-arch.toml");
        let saved = Config::parse(text).unwrap();
        let mut cfg = saved.clone();
        toggle_aur(&mut cfg, "brave-bin");
        assert_eq!(cfg.arch.as_ref().unwrap().aur, ["visual-studio-code-bin"]);
        toggle_aur(&mut cfg, "brave-bin");
        let packages = packages_of(&cfg);
        set_packages(&mut cfg, &packages);
        assert_eq!(cfg, saved);
    }

    #[test]
    fn unknown_aur_package_can_be_removed() {
        let text = include_str!("../../../images/embedded.toml");
        let mut cfg = Config::parse(text).unwrap();
        cfg.arch = Some(PackageSet {
            packages: Vec::new(),
            aur: vec!["yay-bin".into()],
        });
        assert!(aur_choices(&cfg).contains(&"yay-bin".to_string()));
        toggle_aur(&mut cfg, "yay-bin");
        assert!(cfg.arch.unwrap().aur.is_empty());
    }
}
