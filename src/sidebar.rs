//! The navigation chrome: the icon ribbon and the sidebar.
//!
//! The ribbon is a narrow strip of view icons in the style of Obsidian's left
//! rail; the sidebar holds search, projects and a small daily summary, closer
//! to Notion's navigation panel. Both are pure functions of [`Nimbus`]' state —
//! every interactive element reports back through `cx.listener` and the view
//! re-renders.

use gpui::{
    AnimationExt as _, AnimationPhase, ClickEvent, Context, SpringAnimation, Window, div, prelude::*,
    px, relative, rgb,
};

use crate::{
    components::{count_pill, glass_pane, project_dot, section_label},
    icons,
    model::{Project, Scope, Sort, View},
    theme::{self, Theme},
    ui::{HoverId, Nimbus},
};

/// Pitch of a ribbon item: its height plus the gap below it.
const RIBBON_PITCH: f32 = 40.0;
/// Height of a single ribbon button.
const RIBBON_BUTTON: f32 = 36.0;

// -- ribbon ---------------------------------------------------------------

/// The icon rail on the far left: a floating glass capsule, its radius
/// matching the other panes (`radius` is 0 when the window is maximised).
pub(crate) fn render_ribbon(nimbus: &Nimbus, radius: f32, cx: &mut Context<Nimbus>) -> impl IntoElement {
    let theme = nimbus.theme;

    glass_pane(theme, theme.ribbon)
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .w(px(theme::RIBBON_WIDTH))
        .h_full()
        .py_2()
        .rounded(px(radius))
        .overflow_hidden()
        .child(brand_mark(theme))
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .w(px(40.0))
                .child(ribbon_indicator(nimbus))
                .children(
                    View::ALL
                        .iter()
                        .map(|view| view_button(nimbus, *view, cx).into_any_element())
                        .collect::<Vec<_>>(),
                ),
        )
        .child(div().flex_1())
        .child(ribbon_button(
            "sort",
            sort_icon(nimbus.sort, theme),
            cx.listener(|this, _: &ClickEvent, _: &mut Window, cx: &mut Context<Nimbus>| {
                this.sort = this.sort.next();
                cx.notify();
            }),
            theme,
        ))
        .child(ribbon_button(
            "sidebar",
            icons::sidebar(
                if nimbus.sidebar_open {
                    theme.text_muted
                } else {
                    theme.accent
                },
                20.0,
            ),
            cx.listener(|this, _: &ClickEvent, _: &mut Window, cx: &mut Context<Nimbus>| {
                this.sidebar_open = !this.sidebar_open;
                cx.notify();
            }),
            theme,
        ))
}

fn brand_mark(theme: Theme) -> impl IntoElement {
    div()
        .mb_2()
        .flex()
        .items_center()
        .justify_center()
        .size(px(28.0))
        .rounded_md()
        .bg(theme.accent)
        .shadow(vec![gpui::BoxShadow::new(
            px(0.0),
            px(2.0),
            theme.accent.opacity(0.35),
        )
        .blur_radius(px(10.0))])
        .child(icons::check(rgb(0x0A0C10), 16.0))
}

/// The sliding highlight behind the active view icon.
fn ribbon_indicator(nimbus: &Nimbus) -> impl IntoElement {
    let theme = nimbus.theme;
    let (target, visible) = match nimbus.scope {
        Scope::View(view) => (view.index(), 1.0),
        Scope::Project(_) => (0.0, 0.0),
    };

    // Two springs on one element: the outer one carries the slide, the inner
    // one the fade. Nesting keeps each animator working on a plain `Div`, which
    // is what `Styled` is implemented for.
    div()
        .absolute()
        .left_0()
        .right_0()
        .h(px(RIBBON_BUTTON))
        .child(
            div()
                .size_full()
                .rounded_xl()
                .bg(theme.raised)
                .with_spring(
                    "ribbon-visibility",
                    SpringAnimation::new(theme::SPRING_SMOOTH)
                        .to(AnimationPhase(visible)),
                    move |el, phase| el.opacity(phase.0.clamp(0.0, 1.0)),
                ),
        )
        .with_spring(
            "ribbon-position",
            SpringAnimation::new(theme::SPRING_SMOOTH).to(AnimationPhase(target)),
            move |el, phase| el.top(px(phase.0.clamp(0.0, 3.0) * RIBBON_PITCH)),
        )
}

fn view_button(nimbus: &Nimbus, view: View, cx: &mut Context<Nimbus>) -> impl IntoElement {
    let theme = nimbus.theme;
    let active = nimbus.scope == Scope::View(view);
    let color = if active { theme.accent } else { theme.text_muted };

    div()
        .id(("view", view.index() as usize))
        .flex()
        .items_center()
        .justify_center()
        .w(px(40.0)).h(px(RIBBON_BUTTON))
        .rounded_xl()
        .cursor_pointer()
        .when(!active, |el| el.hover(|style| style.bg(theme.panel_hi)))
        .on_click(cx.listener(move |this, _: &ClickEvent, window: &mut Window, cx: &mut Context<Nimbus>| {
            this.set_scope(Scope::View(view), window, cx);
        }))
        .child(match view {
            View::Inbox => icons::inbox(color, 20.0),
            View::Today => icons::sun(color, 20.0),
            View::Upcoming => icons::calendar(color, 20.0),
            View::Done => icons::check_circle(color, 20.0),
        })
}

fn sort_icon(sort: Sort, theme: Theme) -> gpui::Svg {
    match sort {
        Sort::Manual => icons::sort(theme.text_muted, 20.0),
        Sort::Priority => icons::flag(theme.accent, 20.0),
        Sort::Due => icons::clock(theme.accent, 20.0),
    }
}

fn ribbon_button(
    id: &'static str,
    icon: gpui::Svg,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    theme: Theme,
) -> impl IntoElement {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .w(px(40.0)).h(px(RIBBON_BUTTON))
        .rounded_xl()
        .cursor_pointer()
        .hover(|style| style.bg(theme.panel_hi))
        .active(|style| style.opacity(0.7))
        .on_click(on_click)
        .child(icon)
}

// -- sidebar --------------------------------------------------------------

/// The navigation panel. Its width is spring-driven, so collapsing it is a
/// single continuous motion rather than a jump.
pub(crate) fn render_sidebar(
    nimbus: &Nimbus,
    window: &mut Window,
    cx: &mut Context<Nimbus>,
    radius: f32,
) -> impl IntoElement {
    let theme = nimbus.theme;
    let open = nimbus.sidebar_open;

    // A floating glass pane like the ribbon: no divider border on its right
    // edge any more, because the gap between panes is what separates them now.
    glass_pane(theme, theme.sidebar)
        .flex()
        .flex_col()
        .h_full()
        .rounded(px(radius))
        .child(
            div()
                .flex()
                .flex_col()
                .w(px(theme::SIDEBAR_WIDTH))
                .h_full()
                .child(search_field(nimbus, window, cx))
                .child(projects_section(nimbus, cx))
                .child(div().flex_1())
                .child(daily_summary(nimbus)),
        )
        .with_spring(
            "sidebar-width",
            SpringAnimation::new(theme::SPRING_SMOOTH).to(AnimationPhase(if open { 1.0 } else { 0.0 })),
            move |el, phase| {
                let value = phase.0.clamp(0.0, 1.0);
                el.w(px(theme::SIDEBAR_WIDTH * value)).overflow_hidden()
            },
        )
}

fn search_field(
    nimbus: &Nimbus,
    window: &mut Window,
    cx: &mut Context<Nimbus>,
) -> impl IntoElement {
    let theme = nimbus.theme;
    let focused = nimbus.search.read(cx).is_focused(window);

    div()
        .flex()
        .items_center()
        .gap_1p5()
        .mx_2()
        .mt_2()
        .mb_1()
        .px_2()
        .h(px(30.0))
        .rounded_xl()
        .bg(theme.panel)
        .border_1()
        .child(icons::search(theme.text_faint, 14.0))
        .child(nimbus.search.clone())
        .with_spring(
            "search-border",
            SpringAnimation::new(theme::SPRING_SMOOTH)
                .to(AnimationPhase(if focused { 1.0 } else { 0.0 })),
            move |el, phase| {
                el.border_color(
                    phase.interpolate_between_clamped(0.0..=1.0, theme.border, theme.accent),
                )
            },
        )
}

fn projects_section(nimbus: &Nimbus, cx: &mut Context<Nimbus>) -> impl IntoElement {
    let theme = nimbus.theme;

    div()
        .flex()
        .flex_col()
        .gap_0p5()
        .px_2()
        .pt_3()
        .child(section_label("PROJECTS", theme))
        .children(
            nimbus.store
                .projects()
                .iter()
                .map(|project| project_row(nimbus, project, cx).into_any_element())
                .collect::<Vec<_>>(),
        )
        .child(new_project_row(nimbus, cx))
}

fn project_row(nimbus: &Nimbus, project: &Project, cx: &mut Context<Nimbus>) -> impl IntoElement {
    let theme = nimbus.theme;
    let id = project.id;
    let active = nimbus.scope == Scope::Project(id);
    let hovered = nimbus.hover == Some(HoverId::Project(id));
    let count = nimbus.store.project_count(id);
    let color: gpui::Hsla = rgb(project.color).into();

    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .h(px(30.0))
        .px_2()
        .rounded_md()
        .cursor_pointer()
        .on_click(cx.listener(move |this, _: &ClickEvent, window: &mut Window, cx: &mut Context<Nimbus>| {
            this.set_scope(Scope::Project(id), window, cx);
        }))
        .on_hover(cx.listener(move |this, hovered: &bool, _: &mut Window, cx: &mut Context<Nimbus>| {
            this.set_hover(HoverId::Project(id), *hovered, cx);
        }))
        .child(project_dot(color))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_sm()
                .text_color(if active {
                    theme.text
                } else {
                    theme.text_muted
                })
                .child(project.name.clone()),
        )
        .child(
            div()
                .id(("project-delete", id))
                .flex()
                .items_center()
                .justify_center()
                .size(px(18.0))
                .rounded_sm()
                .cursor_pointer()
                .opacity(if hovered && !active { 1.0 } else { 0.0 })
                .hover(|style| style.bg(theme.danger_soft))
                .on_click(cx.listener(move |this, _: &ClickEvent, window: &mut Window, cx: &mut Context<Nimbus>| {
                    cx.stop_propagation();
                    if this.hover == Some(HoverId::Project(id)) {
                        this.remove_project(id, window, cx);
                    }
                }))
                .child(icons::close(theme.danger, 11.0)),
        )
        .child(count_pill(count, active, theme))
        .with_spring(
            format!("project-bg-{id}"),
            SpringAnimation::new(theme::SPRING_SMOOTH).to(AnimationPhase(if active {
                1.0
            } else if hovered {
                0.45
            } else {
                0.0
            })),
            move |el, phase| el.bg(theme.raised.opacity(phase.0.clamp(0.0, 1.0))),
        )
}

fn new_project_row(nimbus: &Nimbus, cx: &mut Context<Nimbus>) -> impl IntoElement {
    let theme = nimbus.theme;
    let hovered = nimbus.hover == Some(HoverId::NewProject);

    div()
        .id("new-project")
        .flex()
        .items_center()
        .gap_2()
        .h(px(30.0))
        .px_2()
        .rounded_md()
        .cursor_pointer()
        .on_click(cx.listener(|this, _: &ClickEvent, _: &mut Window, cx: &mut Context<Nimbus>| {
            let name = this.store.next_project_name();
            let id = this.store.add_project(&name);
            this.scope = Scope::Project(id);
            this.persist(cx);
        }))
        .on_hover(cx.listener(|this, hovered: &bool, _: &mut Window, cx: &mut Context<Nimbus>| {
            this.set_hover(HoverId::NewProject, *hovered, cx);
        }))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(8.0))
                .child(icons::plus(theme.text_faint, 10.0)),
        )
        .child(
            div()
                .text_sm()
                .text_color(theme.text_faint)
                .child("New project"),
        )
        .with_spring(
            "new-project-bg",
            SpringAnimation::new(theme::SPRING_SMOOTH)
                .to(AnimationPhase(if hovered { 0.45 } else { 0.0 })),
            move |el, phase| el.bg(theme.raised.opacity(phase.0.clamp(0.0, 1.0))),
        )
}

/// A small daily summary pinned to the bottom of the sidebar.
fn daily_summary(nimbus: &Nimbus) -> impl IntoElement {
    let theme = nimbus.theme;
    let (done, total) = nimbus.store.counts();
    let open = total - done;
    let completed_today = nimbus.store.completed_today();
    let fraction = if total == 0 {
        0.0
    } else {
        done as f32 / total as f32
    };

    div()
        .flex()
        .flex_col()
        .gap_2()
        .px_4()
        .py_3()
        .border_t_1()
        .border_color(theme.border)
        .child(section_label("TODAY", theme))
        .child(summary_row("Completed today", completed_today.to_string(), theme))
        .child(summary_row("Still open", open.to_string(), theme))
        .child(
            div()
                .mt_1()
                .h(px(4.0))
                .w_full()
                .rounded_full()
                .bg(theme.raised)
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .rounded_full()
                        .bg(theme.accent)
                        .with_spring(
                            "summary-bar",
                            SpringAnimation::new(theme::SPRING_SMOOTH)
                                .to(AnimationPhase(fraction.clamp(0.0, 1.0)))
                                .from(AnimationPhase(0.0)),
                            // A relative width, not a pixel count: the track is
                            // `w_full()` inside the padded summary, so its width
                            // is the sidebar width minus padding — a value that
                            // used to be duplicated here as a magic 220.0 and
                            // would silently desync the bar from its track the
                            // moment either constant changed.
                            move |el, phase| el.w(relative(phase.0.clamp(0.0, 1.0))),
                        ),
                ),
        )
}

fn summary_row(label: &'static str, value: String, theme: Theme) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_xs()
                .text_color(theme.text_muted)
                .child(label),
        )
        .child(
            div()
                .font_family(theme::mono_font())
                .text_xs()
                .text_color(theme.text)
                .child(value),
        )
}

