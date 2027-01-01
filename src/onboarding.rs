//! First-run onboarding: a welcome step, four preference steps
//! (language, theme, accent, calendar) and a finishing step with the
//! GitHub star call-to-action.
//!
//! The flow replaces the main pane in `Nimbus::render` while setup is
//! owed for this major version (`onboarded_major` behind the running
//! app's major — see `model::Settings`), so it shows once per major
//! release and never on point releases. Every choice is applied live
//! through the same
//! setters the settings panel uses — the whole window, this card
//! included, re-themes as you pick — and persisted immediately, so
//! closing the app mid-flow keeps the choices made so far and the flow
//! simply resumes next launch.
//!
//! Navigation: Enter advances (the root `SubmitTask` handler routes
//! here while onboarding is active), Esc steps back, and every step
//! also has on-screen Back/Continue and a Skip link. The card, step
//! transitions, option checks and progress dots all ride the app's
//! usual springs (`SPRING_SMOOTH`/`SPRING_SNAPPY`), so the motion
//! language matches the rest of the window.

use gpui::{
    AnimationExt as _, AnimationPhase, ClickEvent, Context, Focusable, FontWeight,
    SpringAnimation, Window, div, prelude::*, px,
};

use crate::{
    icons,
    model::{DateFormat, Language, app_major_version},
    strings::Strings,
    theme::{self, AccentPreset, Theme, ThemeMode},
    ui::Nimbus,
};

/// Project page the finishing step links to (star button).
const GITHUB_URL: &str = "https://github.com/Suushian/Nimbus";

const STEP_WELCOME: usize = 0;
const STEP_LANGUAGE: usize = 1;
const STEP_THEME: usize = 2;
const STEP_ACCENT: usize = 3;
const STEP_CALENDAR: usize = 4;
const STEP_DONE: usize = 5;
/// Number of preference steps (language … calendar), for the dots.
const PREF_STEPS: usize = 4;

impl Nimbus {
    /// Enter pressed during onboarding: advance, or finish on the last
    /// step (where Enter is the primary button's job).
    pub(crate) fn onboarding_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.onboarding_step >= STEP_DONE {
            self.onboarding_finish(window, cx);
            return;
        }
        self.onboarding_dir = 1.0;
        self.onboarding_step += 1;
        cx.notify();
    }

    /// Esc pressed during onboarding: one step back (a no-op on the
    /// welcome step, which is also where a keyboard-only user starts).
    pub(crate) fn onboarding_back(&mut self, cx: &mut Context<Self>) {
        if self.onboarding_step == 0 {
            return;
        }
        self.onboarding_dir = -1.0;
        self.onboarding_step -= 1;
        cx.notify();
    }

    /// Marks the flow complete (also the Skip action), persists, and
    /// hands the keyboard to the composer it will focus on entry.
    pub(crate) fn onboarding_finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut settings = self.store.settings();
        settings.onboarded_major = app_major_version();
        self.store.set_settings(settings);
        let composer = self.input.focus_handle(cx);
        window.focus(&composer, cx);
        self.persist(cx);
    }

    /// Re-runs the flow from the settings panel ("Welcome setup").
    /// Closes the panel instantly (its close spring would otherwise
    /// fight the flow for a few hundred ms) and re-arms the flag.
    pub(crate) fn restart_onboarding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut settings = self.store.settings();
        settings.onboarded_major = 0;
        self.store.set_settings(settings);
        self.onboarding_step = STEP_WELCOME;
        self.onboarding_dir = 1.0;
        self.settings_open = false;
        self.settings_closing = false;
        self.settings_seq += 1;
        let handle = self.onboarding_focus.clone();
        window.focus(&handle, cx);
        self.persist(cx);
    }
}

/// The whole onboarding screen: a centred card on the window canvas.
/// Rendered in place of the sidebar + list while onboarding is active;
/// the title bar above it stays live so the window can always be moved
/// or closed.
pub(crate) fn onboarding(nimbus: &Nimbus, cx: &mut Context<Nimbus>) -> gpui::AnyElement {
    let theme = nimbus.theme;
    let strings = nimbus.strings();
    let step = nimbus.onboarding_step;

    div()
        .flex_1()
        .min_h_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .id("onboarding-card")
                .relative()
                .w(px(580.0))
                .rounded(px(20.0))
                .bg(theme.panel)
                .border_1()
                .border_color(theme.border_strong)
                .shadow(vec![
                    gpui::BoxShadow::new(px(0.0), px(24.0), theme.shade.opacity(0.55))
                        .blur_radius(px(48.0))
                        .spread_radius(px(-12.0)),
                    gpui::BoxShadow::new(px(0.0), px(1.0), theme.glass_edge_low)
                        .blur_radius(px(2.0))
                        .inset(),
                ])
                .p(px(28.0))
                // Clicks inside the card must not fall through to the
                // (non-interactive) backdrop around it.
                .on_click(cx.listener(|_, _: &ClickEvent, _: &mut Window, cx| {
                    cx.stop_propagation();
                }))
                .with_spring(
                    "onboarding-card",
                    SpringAnimation::new(theme::SPRING_SMOOTH)
                        .with_epsilon(theme::SPRING_EPSILON)
                        .to(AnimationPhase(1.0))
                        .from(AnimationPhase(0.0)),
                    move |el, phase| {
                        let p = phase.0.clamp(0.0, 1.0);
                        el.opacity(p).mt(px(16.0 * (1.0 - p)))
                    },
                )
                .when((STEP_LANGUAGE..=STEP_CALENDAR).contains(&step), |el| {
                    let current = step - STEP_LANGUAGE;
                    el.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.text_faint)
                                    .child(strings.step_of(current + 1, PREF_STEPS)),
                            )
                            .child(
                                div()
                                    .id("onboarding-skip")
                                    .text_sm()
                                    .text_color(theme.text_faint)
                                    .cursor_pointer()
                                    .hover(|style| style.text_color(theme.text_muted))
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, window: &mut Window, cx| {
                                            this.onboarding_finish(window, cx);
                                        },
                                    ))
                                    .child(strings.ob_skip),
                            ),
                    )
                })
                .child(step_body(nimbus, step, theme, strings, cx))
                .child(footer(step, theme, strings, cx)),
        )
        .into_any_element()
}

/// The current step's content, springing in from the direction the
/// user travelled (forward steps slide in from the right, back steps
/// from the left; both fade and settle upward).
fn step_body(
    nimbus: &Nimbus,
    step: usize,
    theme: Theme,
    strings: &'static Strings,
    cx: &mut Context<Nimbus>,
) -> gpui::AnyElement {
    let dir = nimbus.onboarding_dir;
    let body: gpui::AnyElement = match step {
        STEP_WELCOME => welcome_step(theme, strings),
        STEP_LANGUAGE => language_step(nimbus, theme, strings, cx),
        STEP_THEME => theme_step(nimbus, theme, strings, cx),
        STEP_ACCENT => accent_step(nimbus, theme, strings, cx),
        STEP_CALENDAR => calendar_step(nimbus, theme, strings, cx),
        _ => done_step(nimbus, theme, strings, cx),
    };

    div()
        .min_h(px(300.0))
        .with_spring(
            ("onboarding-step", step),
            SpringAnimation::new(theme::SPRING_SMOOTH)
                .with_epsilon(theme::SPRING_EPSILON)
                .to(AnimationPhase(1.0))
                .from(AnimationPhase(0.0)),
            move |el, phase| {
                let p = phase.0.clamp(0.0, 1.0);
                el.opacity(p)
                    .ml(px(18.0 * (1.0 - p) * dir))
                    .mt(px(6.0 * (1.0 - p)))
            },
        )
        .child(body)
        .into_any_element()
}

/// Back (steps 2–4) · progress dots (steps 1–4) · primary action.
fn footer(
    step: usize,
    theme: Theme,
    strings: &'static Strings,
    cx: &mut Context<Nimbus>,
) -> gpui::AnyElement {
    let primary_label = match step {
        STEP_WELCOME => strings.ob_get_started,
        STEP_DONE => strings.ob_start_button,
        _ => strings.ob_continue,
    };
    let on_preference_step = (STEP_LANGUAGE..=STEP_CALENDAR).contains(&step);

    div()
        .flex()
        .items_center()
        .mt(px(24.0))
        .child(
            div()
                .flex_1()
                .flex()
                .justify_start()
                .when((STEP_THEME..=STEP_CALENDAR).contains(&step), |el| {
                    el.child(ghost_button(
                        "onboarding-back",
                        strings.ob_back,
                        theme,
                        cx,
                        |this, _, cx| this.onboarding_back(cx),
                    ))
                }),
        )
        .when(on_preference_step, |el| {
            el.child(step_dots(step - STEP_LANGUAGE, theme))
        })
        .child(
            div()
                .flex_1()
                .flex()
                .justify_end()
                .child(primary_button(
                    "onboarding-next",
                    primary_label,
                    theme,
                    cx,
                    move |this, window, cx| {
                        if step >= STEP_DONE {
                            this.onboarding_finish(window, cx);
                        } else {
                            this.onboarding_next(window, cx);
                        }
                    },
                )),
        )
        .into_any_element()
}

/// The accent pill that slides/fills to the current preference step.
fn step_dots(current: usize, theme: Theme) -> gpui::AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .children((0..PREF_STEPS).map(move |index| {
            let active = index == current;
            div()
                .h(px(8.0))
                .rounded_full()
                .with_spring(
                    ("onboarding-dot", index),
                    SpringAnimation::new(theme::SPRING_SMOOTH)
                        .with_epsilon(theme::SPRING_EPSILON)
                        .to(AnimationPhase(if active { 1.0 } else { 0.0 })),
                    move |el, phase| {
                        let p = phase.0.clamp(0.0, 1.0);
                        el.w(px(8.0 + 14.0 * p)).bg(
                            phase.interpolate_between_clamped(
                                0.0..=1.0,
                                theme.border,
                                theme.accent,
                            ),
                        )
                    },
                )
                .into_any_element()
        }))
        .into_any_element()
}

// -- steps ------------------------------------------------------------------

fn welcome_step(theme: Theme, strings: &'static Strings) -> gpui::AnyElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .pt(px(10.0))
        .child(
            // The brand mark, scaled up from the sidebar's 28px version
            // with the same accent glow.
            div()
                .size(px(56.0))
                .rounded(px(16.0))
                .bg(theme.accent)
                .shadow(vec![gpui::BoxShadow::new(
                    px(0.0),
                    px(6.0),
                    theme.accent.opacity(0.35),
                )
                .blur_radius(px(18.0))])
                .flex()
                .items_center()
                .justify_center()
                .child(icons::check(theme.on_accent, 30.0)),
        )
        .child(
            div()
                .mt(px(20.0))
                .text_2xl()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(strings.ob_welcome_title),
        )
        .child(
            div()
                .mt(px(8.0))
                .w(px(420.0))
                .text_sm()
                .text_color(theme.text_muted)
                .child(strings.ob_welcome_sub),
        )
        .child(
            div()
                .mt(px(26.0))
                .flex()
                .flex_col()
                .items_start()
                .gap(px(12.0))
                .child(feature_row(icons::check(theme.accent_text, 15.0), strings.ob_feat_tasks, theme))
                .child(feature_row(
                    icons::calendar(theme.accent_text, 15.0),
                    strings.ob_feat_calendar,
                    theme,
                ))
                .child(feature_row(
                    icons::crosshair(theme.accent_text, 15.0),
                    strings.ob_feat_focus,
                    theme,
                )),
        )
        .child(
            div()
                .mt(px(26.0))
                .text_xs()
                .text_color(theme.text_faint)
                .child(format!("Nimbus {}", env!("CARGO_PKG_VERSION"))),
        )
        .into_any_element()
}

fn feature_row(icon: gpui::Svg, label: &'static str, theme: Theme) -> gpui::AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(
            div()
                .size(px(28.0))
                .rounded(px(8.0))
                .bg(theme.accent_soft)
                .flex()
                .items_center()
                .justify_center()
                .child(icon),
        )
        .child(
            div()
                .text_sm()
                .text_color(theme.text)
                .child(label),
        )
        .into_any_element()
}

fn step_header(title: &'static str, sub: &'static str, theme: Theme) -> gpui::AnyElement {
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .text_xl()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(title),
        )
        .child(
            div()
                .mt(px(4.0))
                .text_sm()
                .text_color(theme.text_muted)
                .child(sub),
        )
        .into_any_element()
}

/// Corner badge that pops in on the selected option card (the same
/// snappy check-in the settings accent swatches use).
fn selection_badge(key: &'static str, selected: bool, theme: Theme) -> gpui::AnyElement {
    div()
        .absolute()
        .top(px(10.0))
        .right(px(10.0))
        .with_spring(
            key,
            SpringAnimation::new(theme::SPRING_SNAPPY)
                .with_epsilon(theme::SPRING_EPSILON)
                .to(AnimationPhase(if selected { 1.0 } else { 0.0 })),
            move |el, phase| {
                el.opacity(phase.0.clamp(0.0, 1.0))
                    .size(px(20.0))
                    .rounded_full()
                    .bg(theme.accent)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icons::check(theme.on_accent, 11.0))
            },
        )
        .into_any_element()
}

/// Shared shell for the big selectable cards (language, theme, calendar).
fn option_card(
    id: &'static str,
    selected: bool,
    theme: Theme,
    cx: &mut Context<Nimbus>,
    on_click: impl Fn(&mut Nimbus, &mut Window, &mut Context<Nimbus>) + 'static,
    badge_key: &'static str,
    content: gpui::AnyElement,
) -> gpui::AnyElement {
    div()
        .id(id)
        .relative()
        .flex_1()
        .h(px(132.0))
        .rounded(px(14.0))
        .border_1()
        .when(selected, |el| el.border_2().border_color(theme.accent))
        .when(!selected, |el| el.border_color(theme.border))
        .bg(if selected { theme.accent_faint } else { theme.panel })
        .cursor_pointer()
        .when(!selected, |el| el.hover(|style| style.bg(theme.raised)))
        .on_click(cx.listener(move |this, _, window, cx| {
            on_click(this, window, cx);
        }))
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .px(px(16.0))
                .child(content),
        )
        .child(selection_badge(badge_key, selected, theme))
        .into_any_element()
}

fn language_step(
    nimbus: &Nimbus,
    theme: Theme,
    strings: &'static Strings,
    cx: &mut Context<Nimbus>,
) -> gpui::AnyElement {
    let current = nimbus.store.settings().language;

    div()
        .flex()
        .flex_col()
        .child(step_header(strings.ob_language_title, strings.ob_language_sub, theme))
        .child(
            div()
                .mt(px(20.0))
                .flex()
                .gap(px(12.0))
                .child(option_card(
                    "ob-language-en",
                    current == Language::English,
                    theme,
                    cx,
                    |this, _, cx| this.set_language(Language::English, cx),
                    "ob-lang-check-en",
                    div()
                        .text_xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(Language::English.own_name())
                        .into_any_element(),
                ))
                .child(option_card(
                    "ob-language-fa",
                    current == Language::Persian,
                    theme,
                    cx,
                    |this, _, cx| this.set_language(Language::Persian, cx),
                    "ob-lang-check-fa",
                    div()
                        .text_xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(Language::Persian.own_name())
                        .into_any_element(),
                )),
        )
        .child(
            div()
                .mt(px(12.0))
                .flex()
                .gap(px(12.0))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .justify_center()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child(strings.ob_to_english_caption),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .justify_center()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child(strings.ob_to_persian_caption),
                ),
        )
        .into_any_element()
}

fn theme_step(
    nimbus: &Nimbus,
    theme: Theme,
    strings: &'static Strings,
    cx: &mut Context<Nimbus>,
) -> gpui::AnyElement {
    let settings = nimbus.store.settings();
    let accent = settings.accent;

    div()
        .flex()
        .flex_col()
        .child(step_header(strings.ob_theme_title, strings.ob_theme_sub, theme))
        .child(
            div()
                .mt(px(20.0))
                .flex()
                .gap(px(12.0))
                .child(option_card(
                    "ob-theme-dark",
                    settings.theme_mode == ThemeMode::Dark,
                    theme,
                    cx,
                    |this, _, cx| this.set_theme_mode(ThemeMode::Dark, cx),
                    "ob-theme-check-dark",
                    theme_card_content(
                        ThemeMode::Dark,
                        accent,
                        strings.theme_mode_name(ThemeMode::Dark),
                        strings.ob_dark_caption,
                        theme,
                    ),
                ))
                .child(option_card(
                    "ob-theme-light",
                    settings.theme_mode == ThemeMode::Light,
                    theme,
                    cx,
                    |this, _, cx| this.set_theme_mode(ThemeMode::Light, cx),
                    "ob-theme-check-light",
                    theme_card_content(
                        ThemeMode::Light,
                        accent,
                        strings.theme_mode_name(ThemeMode::Light),
                        strings.ob_light_caption,
                        theme,
                    ),
                )),
        )
        .into_any_element()
}

fn theme_card_content(
    mode: ThemeMode,
    accent: AccentPreset,
    name: &'static str,
    caption: &'static str,
    theme: Theme,
) -> gpui::AnyElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .child(theme_preview(mode, accent))
        .child(
            div()
                .mt(px(10.0))
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(name),
        )
        .child(
            div()
                .mt(px(2.0))
                .text_xs()
                .text_color(theme.text_faint)
                .child(caption),
        )
        .into_any_element()
}

/// A tiny mock window painted in the candidate theme: sidebar strip,
/// task rows and one filled checkbox. The fastest way to *show* a
/// theme instead of naming it.
fn theme_preview(mode: ThemeMode, accent: AccentPreset) -> gpui::AnyElement {
    let preview = Theme::new(mode, accent);
    let bar = |width: f32| {
        div()
            .h(px(7.0))
            .w(px(width))
            .rounded_full()
            .bg(preview.border)
            .into_any_element()
    };

    div()
        .w(px(170.0))
        .h(px(72.0))
        .rounded(px(10.0))
        .bg(preview.canvas)
        .border_1()
        .border_color(preview.border)
        .relative()
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .bottom_0()
                .w(px(52.0))
                .bg(preview.sidebar)
                .border_r_1()
                .border_color(preview.border),
        )
        .child(
            div()
                .absolute()
                .left(px(66.0))
                .top(px(13.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .child(
                            div()
                                .size(px(12.0))
                                .rounded_full()
                                .bg(preview.accent)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icons::check(preview.on_accent, 8.0)),
                        )
                        .child(bar(74.0)),
                )
                .child(bar(88.0))
                .child(bar(62.0)),
        )
        .into_any_element()
}

fn accent_step(
    nimbus: &Nimbus,
    theme: Theme,
    strings: &'static Strings,
    cx: &mut Context<Nimbus>,
) -> gpui::AnyElement {
    let selected = nimbus.store.settings().accent;

    div()
        .flex()
        .flex_col()
        .child(step_header(strings.ob_accent_title, strings.ob_accent_sub, theme))
        .child(
            div()
                .mt(px(30.0))
                .flex()
                .justify_center()
                .gap(px(16.0))
                .children(AccentPreset::ALL.iter().map(|preset| {
                    let preset = *preset;
                    let is_selected = preset == selected;
                    div()
                        .id(("ob-accent", preset.index()))
                        .size(px(44.0))
                        .rounded_full()
                        .bg(preset.base())
                        .border_1()
                        .border_color(theme.border_strong)
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .hover(|style| style.opacity(0.85))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _: &mut Window, cx| {
                            this.set_accent(preset, cx);
                        }))
                        .child(
                            div().with_spring(
                                ("ob-accent-check", preset.index()),
                                SpringAnimation::new(theme::SPRING_SNAPPY)
                                    .with_epsilon(theme::SPRING_EPSILON)
                                    .to(AnimationPhase(if is_selected { 1.0 } else { 0.0 })),
                                move |el, phase| {
                                    el.opacity(phase.0.clamp(0.0, 1.0)).child(icons::check(
                                        preset.on_accent(),
                                        20.0,
                                    ))
                                },
                            ),
                        )
                        .into_any_element()
                })),
        )
        .child(
            div()
                .mt(px(18.0))
                .h(px(22.0))
                .flex()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(strings.accent_name(selected)),
                ),
        )
        .into_any_element()
}

fn calendar_step(
    nimbus: &Nimbus,
    theme: Theme,
    strings: &'static Strings,
    cx: &mut Context<Nimbus>,
) -> gpui::AnyElement {
    let current = nimbus.store.date_format();
    let lang = strings.lang;

    div()
        .flex()
        .flex_col()
        .child(step_header(strings.ob_calendar_title, strings.ob_calendar_sub, theme))
        .child(
            div()
                .mt(px(20.0))
                .flex()
                .gap(px(12.0))
                .child(option_card(
                    "ob-calendar-gregorian",
                    current == DateFormat::Gregorian,
                    theme,
                    cx,
                    |this, _, cx| this.set_default_calendar(DateFormat::Gregorian, cx),
                    "ob-cal-check-gregorian",
                    calendar_card_content(
                        DateFormat::Gregorian,
                        strings.date_format_label(DateFormat::Gregorian),
                        crate::model::date_label_fmt_lang(DateFormat::Gregorian, lang),
                        strings.ob_gregorian_caption,
                        theme,
                    ),
                ))
                .child(option_card(
                    "ob-calendar-jalali",
                    current == DateFormat::Jalali,
                    theme,
                    cx,
                    |this, _, cx| this.set_default_calendar(DateFormat::Jalali, cx),
                    "ob-cal-check-jalali",
                    calendar_card_content(
                        DateFormat::Jalali,
                        strings.date_format_label(DateFormat::Jalali),
                        crate::model::date_label_fmt_lang(DateFormat::Jalali, lang),
                        strings.ob_shamsi_caption,
                        theme,
                    ),
                )),
        )
        .into_any_element()
}

fn calendar_card_content(
    _format: DateFormat,
    name: &'static str,
    sample: String,
    caption: &'static str,
    theme: Theme,
) -> gpui::AnyElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .child(icons::calendar(theme.accent_text, 24.0))
        .child(
            div()
                .mt(px(8.0))
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(name),
        )
        .child(
            div()
                .mt(px(2.0))
                .text_sm()
                .text_color(theme.text_muted)
                .child(sample),
        )
        .child(
            div()
                .mt(px(2.0))
                .text_xs()
                .text_color(theme.text_faint)
                .child(caption),
        )
        .into_any_element()
}

fn done_step(
    nimbus: &Nimbus,
    theme: Theme,
    strings: &'static Strings,
    cx: &mut Context<Nimbus>,
) -> gpui::AnyElement {
    let settings = nimbus.store.settings();

    div()
        .flex()
        .flex_col()
        .items_center()
        .pt(px(6.0))
        .child(
            div()
                .size(px(64.0))
                .rounded_full()
                .bg(theme.accent)
                .shadow(vec![gpui::BoxShadow::new(
                    px(0.0),
                    px(6.0),
                    theme.accent.opacity(0.4),
                )
                .blur_radius(px(18.0))])
                .flex()
                .items_center()
                .justify_center()
                .with_spring(
                    "onboarding-done-pop",
                    SpringAnimation::new(theme::SPRING_SNAPPY)
                        .with_epsilon(theme::SPRING_EPSILON)
                        .to(AnimationPhase(1.0))
                        .from(AnimationPhase(0.0)),
                    move |el, phase| {
                        let p = phase.0.clamp(0.0, 1.0);
                        el.opacity(p)
                    },
                )
                .child(icons::check(theme.on_accent, 32.0)),
        )
        .child(
            div()
                .mt(px(18.0))
                .text_2xl()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(strings.ob_done_title),
        )
        .child(
            div()
                .mt(px(8.0))
                .w(px(440.0))
                .text_sm()
                .text_color(theme.text_muted)
                .child(strings.ob_done_sub),
        )
        .child(
            div()
                .mt(px(18.0))
                .flex()
                .flex_wrap()
                .justify_center()
                .gap(px(8.0))
                .child(recap_chip(strings.theme_mode_name(settings.theme_mode), None, theme))
                .child(recap_chip(
                    strings.accent_name(settings.accent),
                    Some(settings.accent.base()),
                    theme,
                ))
                .child(recap_chip(
                    strings.date_format_label(nimbus.store.date_format()),
                    None,
                    theme,
                ))
                .child(recap_chip(settings.language.own_name(), None, theme)),
        )
        .child(
            // The GitHub star call-to-action: opens the project page,
            // where the star button lives. Kept separate from finishing
            // so starring never traps the user in the flow. The card is
            // a column — header row, then the sub-line full-width below
            // it — because the earlier single-row layout (sub on the
            // right) overflowed the card: flex shrank the icon box and
            // pushed the sub text past the border.
            div()
                .id("onboarding-star")
                .mt(px(22.0))
                .w_full()
                .p(px(12.0))
                .rounded(px(12.0))
                .bg(theme.panel)
                .border_1()
                .border_color(theme.border)
                .cursor_pointer()
                .hover(|style| style.bg(theme.raised))
                .on_click(cx.listener(|_, _: &ClickEvent, _: &mut Window, cx| {
                    cx.open_url(GITHUB_URL);
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(
                            div()
                                .size(px(38.0))
                                .rounded(px(9.0))
                                .bg(theme.accent_soft)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icons::star(theme.accent_text, 18.0)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.text)
                                        .child(strings.ob_star_title),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.text_faint)
                                        .child("github.com/Suushian/Nimbus"),
                                ),
                        )
                        .child(div().flex_1())
                        .child(icons::chevron_right(theme.text_faint, 16.0)),
                )
                .child(
                    div()
                        .mt(px(8.0))
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child(strings.ob_star_sub),
                ),
        )
        .into_any_element()
}

fn recap_chip(label: &'static str, dot: Option<gpui::Hsla>, theme: Theme) -> gpui::AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .px(px(10.0))
        .h(px(26.0))
        .rounded_full()
        .bg(theme.raised)
        .border_1()
        .border_color(theme.border)
        .text_xs()
        .text_color(theme.text_muted)
        .when_some(dot, |el, color| {
            el.child(div().size(px(8.0)).rounded_full().bg(color))
        })
        .child(label)
        .into_any_element()
}

// -- buttons ------------------------------------------------------------------

fn primary_button(
    id: &'static str,
    label: &'static str,
    theme: Theme,
    cx: &mut Context<Nimbus>,
    on_click: impl Fn(&mut Nimbus, &mut Window, &mut Context<Nimbus>) + 'static,
) -> gpui::AnyElement {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .px(px(22.0))
        .h(px(38.0))
        .rounded(px(10.0))
        .bg(theme.accent)
        .text_color(theme.on_accent)
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(|style| style.bg(theme.accent_hi))
        .active(|style| style.opacity(0.85))
        .on_click(cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            on_click(this, window, cx);
        }))
        .child(label)
        .into_any_element()
}

fn ghost_button(
    id: &'static str,
    label: &'static str,
    theme: Theme,
    cx: &mut Context<Nimbus>,
    on_click: impl Fn(&mut Nimbus, &mut Window, &mut Context<Nimbus>) + 'static,
) -> gpui::AnyElement {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .px(px(18.0))
        .h(px(38.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(theme.border)
        .text_color(theme.text_muted)
        .text_sm()
        .cursor_pointer()
        .hover(|style| style.bg(theme.raised).text_color(theme.text))
        .active(|style| style.opacity(0.85))
        .on_click(cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            on_click(this, window, cx);
        }))
        .child(label)
        .into_any_element()
}
