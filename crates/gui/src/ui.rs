//! Look and layout shared by the pages. No logic here.
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Theme, ThemeMode, ThemeRegistry};
use gpui_kit::*;
use sprue_core::config::Distro;
use std::sync::{Arc, LazyLock};

const THEME: &str = include_str!("theme.json");
const THEME_NAME: &str = "Sprue Dark";

static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
    let svg = include_bytes!("../../../assets/sprue.svg");
    Arc::new(Image::from_bytes(ImageFormat::Svg, svg.to_vec()))
});

/// Switch to the Sprue theme. Call after `gpui_kit::init`.
pub fn apply_theme(cx: &mut App) {
    confirm_prompts(cx);
    if let Err(e) = ThemeRegistry::global_mut(cx).load_themes_from_str(THEME) {
        eprintln!("sprue: cannot load the theme: {e:#}");
        return;
    }
    let Some(theme) = ThemeRegistry::global(cx).themes().get(THEME_NAME).cloned() else {
        return;
    };
    Theme::global_mut(cx).dark_theme = theme;
    Theme::change(ThemeMode::Dark, None, cx);
}

pub fn distro_name(distro: Distro) -> &'static str {
    match distro {
        Distro::Nixos => "NixOS",
        Distro::Arch => "Arch",
        Distro::Ubuntu => "Ubuntu",
        Distro::Fedora => "Fedora",
        Distro::Windows => "Windows",
    }
}

pub fn logo(size: f32) -> impl IntoElement {
    img(LOGO.clone()).size(px(size)).flex_none()
}

/// The bar at the top of a page: title, one line about it, then the actions.
pub fn header(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    actions: impl IntoIterator<Item = AnyElement>,
    cx: &App,
) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_3()
        .px_6()
        .py_4()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .flex_1()
                .min_w(px(180.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate()
                        .child(title.into()),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(subtitle.into()),
                ),
        )
        .child(div().flex().flex_wrap().gap_2().children(actions))
}

pub fn card(cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap_3()
        .p_4()
        .rounded(cx.theme().radius_lg)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().group_box)
}

pub fn card_title(title: impl Into<SharedString>) -> Div {
    div().font_weight(FontWeight::SEMIBOLD).child(title.into())
}

/// A small label above a control.
pub fn field(label: &'static str, control: impl IntoElement, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(control)
}

/// A tinted line with an icon, for the state of a config or job.
pub fn banner(icon: IconName, color: Hsla, text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .flex()
        .flex_none()
        .items_start()
        .gap_2()
        .px_3()
        .py_2()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(color.opacity(0.35))
        .bg(color.opacity(0.10))
        .text_color(color)
        .child(Icon::new(icon).flex_none().mt_1())
        .child(div().flex_1().min_w_0().child(text.into()))
}

/// What a page shows when there is nothing in it yet.
pub fn empty(title: &'static str, text: &'static str, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .p_8()
        .child(logo(72.))
        .child(
            div()
                .text_lg()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(div().text_color(cx.theme().muted_foreground).child(text))
}

/// The scrolling part under a header, with a readable column width.
pub fn body(id: &'static str, children: impl IntoIterator<Item = Div>) -> impl IntoElement {
    div()
        .id(id)
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .items_center()
        .p_6()
        .child(
            div()
                .w_full()
                .max_w(px(760.))
                .flex()
                .flex_col()
                .gap_4()
                .children(children),
        )
}

/// GPUI draws confirmation dialogs itself on Linux; this one follows the theme.
struct Confirm {
    message: String,
    detail: Option<String>,
    /// The first is the safe answer, the others do something.
    answers: Vec<SharedString>,
    focus: FocusHandle,
}

impl EventEmitter<PromptResponse> for Confirm {}

impl Focusable for Confirm {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Confirm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let answers = self.answers.iter().enumerate().map(|(i, label)| {
            let button = Button::new(("answer", i)).label(label.clone());
            let button = if i == 0 {
                button.outline()
            } else {
                button.danger()
            };
            button.on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(PromptResponse(i));
                cx.stop_propagation();
            }))
        });
        let dialog = card(cx)
            .w(px(380.))
            .p_5()
            .track_focus(&self.focus)
            .text_color(cx.theme().foreground)
            .child(card_title(self.message.clone()))
            .children(self.detail.clone().map(|detail| {
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(detail)
            }))
            .child(div().flex().justify_end().gap_2().children(answers));
        div()
            .size_full()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(black().opacity(0.6))
            .child(dialog)
    }
}

fn confirm_prompts(cx: &mut App) {
    cx.set_prompt_builder(|_, message, detail, answers, handle, window, cx| {
        let view = cx.new(|cx| Confirm {
            message: message.to_string(),
            detail: detail.map(String::from),
            answers: answers.iter().map(|a| a.label().clone()).collect(),
            focus: cx.focus_handle(),
        });
        handle.with_view(view, window, cx)
    });
}
