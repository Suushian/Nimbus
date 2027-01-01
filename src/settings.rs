//! The settings panel: theme, accent and behaviour preferences in a
//! centred card over a dimmed backdrop.
//!
//! The panel is part of the root view's render while `settings_open`;
//! opening and closing are spring-driven (backdrop fade + card rise/fade)
//! so the motion reverses cleanly mid-flight — closing flips the springs'
//! target to 0 and a timer in `Nimbus::close_settings` unmounts the panel
//! once they settle. All controls are live: every change is written to
//! the store (and disk) immediately, no Apply button.
//!
//! The controls themselves are spring-built to match: the segmented
//! controls slide an accent pill between options, the switches spring
//! their knob and track colour, and the accent swatches pop a check in
//! with a snappy spring.

use std::rc::Rc;

use gpui::{
    AnimationExt as _, AnimationPhase, ClickEvent, Context, FontWeight, SpringAnimation, Window,
    div, prelude::*, px, relative, rgb,
};

use crate::{
    components::section_label,
    icons,
    model::DateFormat,
    theme::{self, AccentPreset, Theme, ThemeMode},
    ui::Nimbus,
};

/// The whole overlay: dimmed backdrop + centred card. Rendered whenever
/// the panel is open or still animating closed.
pub(crate) fn settings_panel(nimbus: &Nimbus, cx: &mut Context<Nimbus>) -> gpui::AnyElement {
    let theme = nimbus.theme;
    let phase = if nimbus.settings_closing { 0.0 } else { 1.0 };

    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            // The backdrop dismisses the panel; it fades with the same
            // spring family as the card so the two move as one gesture.
            div()
                .id("settings-backdrop")
                .absolute()
                .inset_0()
                .on_click(cx.listener(|this, _: &ClickEvent, _: &mut Window, cx| {
                    this.close_settings(cx);
                }))
                .with_spring(
                    "settings-backdrop",
                    SpringAnimation::new(theme::SPRING_SMOOTH)
                        .with_epsilon(theme::SPRING_EPSILON)
                        .to(AnimationPhase(phase)),
                    move |el, phase| {
                        el.bg(rgb(0x05070A).opacity(0.45 * phase.0.clamp(0.0, 1.0)))
                    },
                ),
        )
        .child(settings_card(nimbus, theme, phase, cx))
        .into_any_element()
}

fn settings_card(
    nimbus: &Nimbus,
    theme: Theme,
    phase: f32,
    cx: &mut Context<Nimbus>,
) -> gpui::AnyElement {
    let settings = nimbus.store.settings();
    let theme_index = match settings.theme_mode {
        ThemeMode::Dark => 0,
        ThemeMode::Light => 1,
    };
    let calendar_index = match nimbus.store.date_format() {
        DateFormat::Jalali => 0,
        DateFormat::Gregorian => 1,
    };
    let focus_index = match settings.focus_minutes {
        15 => 0,
        50 => 2,
        _ => 1,
    };

    div()
        .id("settings-card")
        .relative()
        .w(px(540.0))
        .rounded(px(16.0))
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
        .p(px(24.0))
        // Clicks inside the card must not fall through to the backdrop.
        .on_click(cx.listener(|_, _: &ClickEvent, _: &mut Window, cx| {
            cx.stop_propagation();
        }))
        .with_spring(
            "settings-card",
            SpringAnimation::new(theme::SPRING_SMOOTH)
                .with_epsilon(theme::SPRING_EPSILON)
                .to(AnimationPhase(phase)),
            move |el, phase| {
                let p = phase.0.clamp(0.0, 1.0);
                el.opacity(p).mt(px(14.0 * (1.0 - p)))
            },
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child("Settings"),
                )
                .child(
                    div()
                        .id("settings-close")
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(28.0))
                        .rounded(px(8.0))
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.raised))
                        .active(|style| style.opacity(0.7))
                        .on_click(cx.listener(|this, _: &ClickEvent, _: &mut Window, cx| {
                            this.close_settings(cx);
                        }))
                        .child(icons::close(theme.text_muted, 14.0)),
                ),
        )
        .child(div().mt(px(20.0)).child(section_label("APPEARANCE", theme)))
        .child(
            div()
                .mt(px(10.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(setting_row(
                    "Theme",
                    "",
                    theme,
                    segmented_control(
                        "theme-mode",
                        theme,
                        &["Dark", "Light"],
                        theme_index,
                        176.0,
                        cx,
                        |this, idx, cx| {
                            this.set_theme_mode(
                                if idx == 1 {
                                    ThemeMode::Light
                                } else {
                                    ThemeMode::Dark
                                },
                                cx,
                            );
                        },
                    ),
                ))
                .child(setting_row(
                    "Accent",
                    "",
                    theme,
                    accent_swatches(settings.accent, theme, cx),
                )),
        )
        .child(div().my(px(20.0)).h(px(1.0)).bg(theme.border))
        .child(div().child(section_label("GENERAL", theme)))
        .child(
            div()
                .mt(px(10.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(setting_row(
                    "Default calendar",
                    "",
                    theme,
                    segmented_control(
                        "default-calendar",
                        theme,
                        &["Shamsi", "Gregorian"],
                        calendar_index,
                        196.0,
                        cx,
                        |this, idx, cx| {
                            this.set_default_calendar(
                                if idx == 1 {
                                    DateFormat::Gregorian
                                } else {
                                    DateFormat::Jalali
                                },
                                cx,
                            );
                        },
                    ),
                ))
                .child(setting_row(
                    "Focus session",
                    "Applies to the next session you start",
                    theme,
                    segmented_control(
                        "focus-length",
                        theme,
                        &["15 min", "25 min", "50 min"],
                        focus_index,
                        216.0,
                        cx,
                        |this, idx, cx| {
                            this.set_focus_minutes([15, 25, 50][idx], cx);
                        },
                    ),
                ))
                .child(setting_row(
                    "Film grain",
                    "Analog noise laid over the whole window",
                    theme,
                    switch("grain", theme, settings.grain, cx, |this, _, cx| {
                        let on = !this.store.settings().grain;
                        this.set_grain(on, cx);
                    }),
                ))
                .child(setting_row(
                    "Start with Windows",
                    "Launch Nimbus when you sign in",
                    theme,
                    switch(
                        "autostart",
                        theme,
                        settings.autostart,
                        cx,
                        |this, _, cx| this.toggle_autostart(cx),
                    ),
                )),
        )
        .child(
            div()
                .mt(px(20.0))
                .text_xs()
                .text_color(theme.text_faint)
                .child("Changes save immediately · Esc closes this panel"),
        )
        .into_any_element()
}

/// One preference row: a label (with an optional caption) on the left and
/// its control on the right.
fn setting_row(
    label: &str,
    caption: &str,
    theme: Theme,
    control: gpui::AnyElement,
) -> gpui::AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.text)
                        .child(label.to_string()),
                )
                .when(!caption.is_empty(), |el| {
                    el.child(
                        div()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child(caption.to_string()),
                    )
                }),
        )
        .child(control)
        .into_any_element()
}

/// An equal-segment control with an accent pill that springs between
/// options. The pill's `left` is a relative offset driven by the spring's
/// 0..=n-1 phase, so it tracks the selected segment's fraction — including
/// the slight overshoot when the spring settles.
fn segmented_control(
    id: &'static str,
    theme: Theme,
    labels: &[&str],
    selected: usize,
    width: f32,
    cx: &mut Context<Nimbus>,
    on_select: impl Fn(&mut Nimbus, usize, &mut Context<Nimbus>) + 'static,
) -> gpui::AnyElement {
    let count = labels.len() as f32;
    let on_select = Rc::new(on_select);

    div()
        .id(id)
        .relative()
        .flex()
        .w(px(width))
        .h(px(34.0))
        .rounded(px(9.0))
        .bg(theme.raised)
        .border_1()
        .border_color(theme.border)
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .w(relative(1.0 / count))
                .with_spring(
                    (id, "pill"),
                    SpringAnimation::new(theme::SPRING_SNAPPY)
                        .with_epsilon(theme::SPRING_EPSILON)
                        .to(AnimationPhase(selected as f32)),
                    move |el, phase| {
                        el.left(relative(phase.0 / count)).child(
                            div()
                                .absolute()
                                .inset_0()
                                .m(px(3.0))
                                .rounded(px(6.0))
                                .bg(theme.accent),
                        )
                    },
                ),
        )
        .children(
            labels
                .iter()
                .enumerate()
                .map(|(idx, label)| {
                    let is_selected = idx == selected;
                    let on_select = on_select.clone();
                    div()
                        .id((id, idx))
                        .flex_1()
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .text_sm()
                        .font_weight(if is_selected {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if is_selected {
                            theme.on_accent
                        } else {
                            theme.text_muted
                        })
                        .when(!is_selected, |el| {
                            el.hover(|style| style.text_color(theme.text))
                        })
                        .on_click(cx.listener(move |this, _: &ClickEvent, _: &mut Window, cx| {
                            on_select(this, idx, cx);
                        }))
                        .child(label.to_string())
                })
                .collect::<Vec<_>>(),
        )
        .into_any_element()
}

/// A switch: the knob springs along the track while the track colour
/// interpolates from `raised` to the accent.
fn switch(
    id: &'static str,
    theme: Theme,
    on: bool,
    cx: &mut Context<Nimbus>,
    on_click: impl Fn(&mut Nimbus, &mut Window, &mut Context<Nimbus>) + 'static,
) -> gpui::AnyElement {
    div()
        .id(id)
        .relative()
        .flex_none()
        .w(px(42.0))
        .h(px(24.0))
        .rounded_full()
        .cursor_pointer()
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            on_click(this, window, cx);
        }))
        .with_spring(
            (id, "track"),
            SpringAnimation::new(theme::SPRING_SNAPPY)
                .with_epsilon(theme::SPRING_EPSILON)
                .to(AnimationPhase(if on { 1.0 } else { 0.0 })),
            move |el, phase| {
                el.bg(
                    phase.interpolate_between_clamped(0.0..=1.0, theme.raised, theme.accent),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(3.0))
                        .left(px(3.0 + 18.0 * phase.0))
                        .size(px(18.0))
                        .rounded_full()
                        .bg(phase.interpolate_between_clamped(
                            0.0..=1.0,
                            theme.text_muted,
                            theme.on_accent,
                        ))
                        .shadow(vec![gpui::BoxShadow::new(
                            px(0.0),
                            px(1.0),
                            theme.shade.opacity(0.35),
                        )
                        .blur_radius(px(2.0))]),
                )
            },
        )
        .into_any_element()
}

/// The six accent presets as colour swatches. The selected one grows a
/// ring and pops a check in — both spring-driven.
fn accent_swatches(
    selected_accent: AccentPreset,
    theme: Theme,
    cx: &mut Context<Nimbus>,
) -> gpui::AnyElement {
    div()
        .flex()
        .items_center()
        .gap_2p5()
        .children(
            AccentPreset::ALL
                .iter()
                .map(|preset| {
                    let preset = *preset;
                    let selected = selected_accent == preset;
                    div()
                        .id(("accent", preset.label()))
                        .relative()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(30.0))
                        .rounded_full()
                        .bg(preset.base())
                        .border_2()
                        .cursor_pointer()
                        .hover(|style| style.opacity(0.85))
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _: &mut Window, cx| {
                                this.set_accent(preset, cx);
                            },
                        ))
                        .with_spring(
                            ("accent-ring", preset.label()),
                            SpringAnimation::new(theme::SPRING_SNAPPY)
                                .with_epsilon(theme::SPRING_EPSILON)
                                .to(AnimationPhase(if selected { 1.0 } else { 0.0 })),
                            move |el, phase| {
                                el.border_color(theme.text.opacity(phase.0.clamp(0.0, 1.0)))
                            },
                        )
                        .child(
                            div().with_spring(
                                ("accent-check", preset.label()),
                                SpringAnimation::new(theme::SPRING_SNAPPY)
                                    .with_epsilon(theme::SPRING_EPSILON)
                                    .to(AnimationPhase(if selected { 1.0 } else { 0.0 })),
                                move |el, phase| {
                                    el.opacity(phase.0.clamp(0.0, 1.0))
                                        .child(icons::check(preset.on_accent(), 15.0))
                                },
                            ),
                        )
                })
                .collect::<Vec<_>>(),
        )
        .into_any_element()
}
