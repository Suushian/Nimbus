//! The main pane: header, composer, task list and status bar.
//!
//! This is the "page" half of the interface — the part that reads like a Notion
//! document rather than a control panel. Every row reports its own hover state
//! back to [`Nimbus`], which lets a single spring drive all of the highlights.

use gpui::{
    Animation, AnimationExt as _, AnimationPhase, ClickEvent, Context, SpringAnimation, Window,
    div, ease_out_quint, prelude::*, px,
};

use crate::{
    components::{checkbox, due_badge, empty_state, keycap, priority_dot, progress_ring},
    icons,
    model::{self, Scope, Task, TaskId, View},
    theme::{self, Theme},
    ui::{HoverId, Nimbus},
};

/// Compose the whole main pane.
pub(crate) fn render(
    nimbus: &Nimbus,
    window: &mut Window,
    cx: &mut Context<Nimbus>,
) -> impl IntoElement {
    // No background of its own: the main pane is a floating glass card built
    // by the caller in `ui.rs`, and painting the canvas colour here would
    // cover that glass with a flat translucent layer.
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .child(header(nimbus))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .px(px(theme::CONTENT_PADDING))
                .child(composer(nimbus, window, cx))
                .child(list(nimbus, cx)),
        )
        .child(status_bar(nimbus, cx))
}

// -- header ---------------------------------------------------------------

fn header(nimbus: &Nimbus) -> impl IntoElement {
    let theme = nimbus.theme;
    let tasks = nimbus
        .store
        .visible(nimbus.scope, nimbus.sort, &nimbus.query);
    let total = tasks.len();
    let done = tasks.iter().filter(|task| task.done).count();
    let fraction = if total == 0 {
        0.0
    } else {
        done as f32 / total as f32
    };
    let all_clear = total > 0 && done == total;

    div()
        .flex()
        .items_center()
        .justify_between()
        .px(px(theme::CONTENT_PADDING))
        .pt_6()
        .pb_4()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_2xl()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(nimbus.scope_title()),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(if all_clear {
                            theme.success
                        } else {
                            theme.text_muted
                        })
                        .child(if all_clear {
                            format!("All clear — {done} of {total} done")
                        } else {
                            format!("{} · {done} of {total} done", model::date_label())
                        }),
                ),
        )
        .child(progress_ring(fraction, 56.0, theme))
}

// -- composer -------------------------------------------------------------

fn composer(nimbus: &Nimbus, window: &mut Window, cx: &mut Context<Nimbus>) -> impl IntoElement {
    let theme = nimbus.theme;
    let focused = nimbus.input.read(cx).is_focused(window);
    let has_text = !nimbus.input.read(cx).is_empty();
    let due = match nimbus.scope {
        Scope::View(view) => view.default_due(),
        Scope::Project(_) => None,
    };

    div()
        .flex()
        .items_center()
        .gap_2()
        .px_3()
        .h(px(46.0))
        .rounded(px(theme::RADIUS_CONTROL))
        .bg(theme.panel)
        .border_1()
        .hover(|style| style.bg(theme.panel_hi))
        .child(icons::plus(theme.text_muted, 17.0))
        .child(nimbus.input.clone())
        .when_some(due, |el, due| {
            el.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_1p5()
                    .h(px(20.0))
                    .rounded_full()
                    .bg(theme.accent_faint)
                    .text_xs()
                    .text_color(theme.accent)
                    .child(icons::clock(theme.accent, 11.0))
                    .child(due.label()),
            )
        })
        .child(add_button(nimbus, has_text, cx))
        .with_spring(
            "composer-border",
            SpringAnimation::new(theme::SPRING_SMOOTH)
                .to(AnimationPhase(if focused { 1.0 } else { 0.0 })),
            move |el, phase| {
                el.border_color(
                    phase.interpolate_between_clamped(0.0..=1.0, theme.border, theme.accent),
                )
            },
        )
}

fn add_button(nimbus: &Nimbus, ready: bool, cx: &mut Context<Nimbus>) -> impl IntoElement {
    let theme = nimbus.theme;

    div()
        .id("add-task")
        .flex()
        .items_center()
        .justify_center()
        .size(px(28.0))
        .rounded_md()
        .cursor_pointer()
        .hover(|style| style.opacity(0.85))
        .active(|style| style.opacity(0.65))
        .on_click(cx.listener(
            |this, _: &ClickEvent, window: &mut Window, cx: &mut Context<Nimbus>| {
                this.submit(window, cx);
            },
        ))
        .with_spring(
            "add-button",
            SpringAnimation::new(theme::SPRING_SNAPPY)
                .to(AnimationPhase(if ready { 1.0 } else { 0.0 })),
            move |el, phase| {
                el.bg(phase.interpolate_between_clamped(
                    0.0..=1.0,
                    theme.raised,
                    theme.accent,
                ))
                .opacity(0.55 + 0.45 * phase.0.clamp(0.0, 1.0))
                .child(icons::plus(
                    phase.interpolate_between_clamped(
                        0.0..=1.0,
                        theme.text_faint,
                        theme.ribbon,
                    ),
                    15.0,
                ))
            },
        )
}

// -- list -----------------------------------------------------------------

fn list(nimbus: &Nimbus, cx: &mut Context<Nimbus>) -> impl IntoElement {
    let tasks = nimbus
        .store
        .visible(nimbus.scope, nimbus.sort, &nimbus.query);

    let body = if tasks.is_empty() {
        empty_state_for(nimbus)
    } else {
        div()
            .flex()
            .flex_col()
            .gap_0p5()
            .pb_4()
            .children(
                tasks
                    .iter()
                    .map(|task| row(nimbus, task, cx).into_any_element())
                    .collect::<Vec<_>>(),
            )
            .into_any_element()
    };

    div()
        .id("task-list")
        .flex_1()
        .min_h_0()
        .mt_3()
        .overflow_y_scroll()
        .child(body)
}

fn row(nimbus: &Nimbus, task: &Task, cx: &mut Context<Nimbus>) -> impl IntoElement {
    let theme = nimbus.theme;
    let id = task.id;
    let hovered = nimbus.hover == Some(HoverId::Row(id));
    let project = task.project.and_then(|pid| nimbus.store.project(pid));

    div()
        .with_animation(
            format!("row-enter-{id}"),
            // Capped at the app's frame budget: on a high-refresh display this
            // schedules a fresh sample every 1/60 s instead of re-rendering
            // the whole window at 144 Hz for a 420 ms fade. On a 60 Hz panel
            // the cap and the compositor vsync are the same cadence.
            Animation::new(theme::DURATION_ENTER)
                .with_easing(ease_out_quint())
                .with_max_fps(theme::ANIMATION_FPS),
            move |el, delta| el.opacity(delta).mt(px(6.0 * (1.0 - delta))),
        )
        .child(
            div()
                .id(id)
                .flex()
                .items_center()
                .gap_3()
                .h(px(theme::ROW_HEIGHT))
                .px_2p5()
                .rounded_xl()
                .cursor_pointer()
                .on_click(cx.listener(
                    move |this, _: &ClickEvent, window: &mut Window, cx: &mut Context<Nimbus>| {
                        this.toggle(id, window, cx);
                    },
                ))
                .on_hover(cx.listener(
                    move |this, hovered: &bool, _: &mut Window, cx: &mut Context<Nimbus>| {
                        this.set_hover(HoverId::Row(id), *hovered, cx);
                    },
                ))
                .child(checkbox(id, task.done, theme))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .truncate()
                                .text_sm()
                                .text_color(if task.done {
                                    theme.text_faint
                                } else {
                                    theme.text
                                })
                                .when(task.done, |el| el.line_through())
                                .child(task.title.clone()),
                        )
                        .when_some(project, |el, project| {
                            el.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .text_xs()
                                    .text_color(theme.text_faint)
                                    .child(icons::folder(theme.text_faint, 11.0))
                                    .child(project.name.clone()),
                            )
                        }),
                )
                .when_some(task.due, |el, due| el.child(due_badge(due, theme)))
                .child(priority_button(id, task.priority, theme, cx))
                .child(delete_button(id, hovered, theme, cx))
                .with_spring(
                    format!("row-bg-{id}"),
                    SpringAnimation::new(theme::SPRING_SMOOTH)
                        .to(AnimationPhase(if hovered { 1.0 } else { 0.0 })),
                    move |el, phase| el.bg(theme.panel_hi.opacity(phase.0.clamp(0.0, 1.0))),
                ),
        )
}

fn priority_button(
    id: TaskId,
    priority: model::Priority,
    theme: Theme,
    cx: &mut Context<Nimbus>,
) -> impl IntoElement {
    div()
        .id(("priority", id))
        .flex()
        .items_center()
        .justify_center()
        .size(px(26.0))
        .rounded_md()
        .cursor_pointer()
        .hover(|style| style.bg(theme.raised))
        .on_click(cx.listener(move |this, _: &ClickEvent, window: &mut Window, cx: &mut Context<Nimbus>| {
            cx.stop_propagation();
            this.cycle_priority(id, window, cx);
        }))
        .child(priority_dot(priority, theme))
}

fn delete_button(
    id: TaskId,
    hovered: bool,
    theme: Theme,
    cx: &mut Context<Nimbus>,
) -> impl IntoElement {
    div()
        .id(("delete", id))
        .flex()
        .items_center()
        .justify_center()
        .size(px(26.0))
        .rounded_md()
        .cursor_pointer()
        .hover(|style| style.bg(theme.danger_soft))
        .on_click(cx.listener(move |this, _: &ClickEvent, window: &mut Window, cx: &mut Context<Nimbus>| {
            cx.stop_propagation();
            // The button fades out when the row is not hovered, so make sure a
            // stray click on an invisible target cannot delete anything.
            if this.hover == Some(HoverId::Row(id)) {
                this.delete(id, window, cx);
            }
        }))
        .with_spring(
            format!("row-delete-{id}"),
            SpringAnimation::new(theme::SPRING_SNAPPY)
                .to(AnimationPhase(if hovered { 1.0 } else { 0.0 })),
            move |el, phase| el.opacity(phase.0.clamp(0.0, 1.0)),
        )
        .child(icons::trash(theme.danger, 14.0))
}

// -- empty states ---------------------------------------------------------

fn empty_state_for(nimbus: &Nimbus) -> gpui::AnyElement {
    let theme = nimbus.theme;

    if !nimbus.query.trim().is_empty() {
        return empty_state(
            theme,
            icons::search(theme.text_faint, 44.0),
            "No matches",
            "Try a different search term.",
        )
        .into_any_element();
    }

    match nimbus.scope {
        Scope::View(View::Inbox) => empty_state(
            theme,
            icons::inbox(theme.text_faint, 44.0),
            "Inbox zero",
            "Add your first task above.",
        )
        .into_any_element(),
        Scope::View(View::Today) => empty_state(
            theme,
            icons::sun(theme.text_faint, 44.0),
            "Nothing due today",
            "Add a task and it lands right here.",
        )
        .into_any_element(),
        Scope::View(View::Upcoming) => empty_state(
            theme,
            icons::calendar(theme.text_faint, 44.0),
            "Nothing upcoming",
            "Schedule something for later.",
        )
        .into_any_element(),
        Scope::View(View::Done) => empty_state(
            theme,
            icons::check_circle(theme.text_faint, 44.0),
            "Nothing completed yet",
            "Tick a task off to see it here.",
        )
        .into_any_element(),
        Scope::Project(_) => empty_state(
            theme,
            icons::folder(theme.text_faint, 44.0),
            "This project is empty",
            "Add a task to get started.",
        )
        .into_any_element(),
    }
}

// -- status bar -----------------------------------------------------------

fn status_bar(nimbus: &Nimbus, cx: &mut Context<Nimbus>) -> impl IntoElement {
    let theme = nimbus.theme;
    let (done, total) = nimbus.store.counts();
    let open = total - done;

    // The status bar sits *inside* the main glass pane now, pinned to its
    // bottom edge, so it is a tinted strip with a hairline on top rather than
    // a pane of its own — the outer pane already carries the rim light and
    // the shadow for both of them.
    div()
        .flex()
        .items_center()
        .justify_between()
        .h(px(34.0))
        .px(px(theme::CONTENT_PADDING))
        .bg(theme.ribbon)
        .border_t_1()
        .border_color(theme.border)
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child(div().size(px(6.0)).rounded_full().bg(theme.success))
                        .child("Saved"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child(format!("{open} open · {done} done")),
                )
                .when(nimbus.undo.is_some(), |el| {
                    el.child(
                        div()
                            .id("undo")
                            .flex()
                            .items_center()
                            .gap_1()
                            .px_1p5()
                            .h(px(20.0))
                            .rounded_sm()
                            .cursor_pointer()
                            .text_xs()
                            .text_color(theme.accent)
                            .hover(|style| style.bg(theme.accent_faint))
                            .on_click(cx.listener(|this, _: &ClickEvent, window: &mut Window, cx: &mut Context<Nimbus>| {
                                this.undo_last(window, cx);
                            }))
                            .child(icons::undo(theme.accent, 11.0))
                            .child("Undo"),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .id("sort")
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .px_1p5()
                        .h(px(20.0))
                        .rounded_sm()
                        .cursor_pointer()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .hover(|style| style.bg(theme.raised))
                        .on_click(cx.listener(|this, _: &ClickEvent, _: &mut Window, cx: &mut Context<Nimbus>| {
                            this.sort = this.sort.next();
                            cx.notify();
                        }))
                        .child(icons::sort(theme.text_faint, 12.0))
                        .child(nimbus.sort.label()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(keycap("Ctrl N", theme))
                        .child(keycap("Ctrl K", theme))
                        .child(keycap("Ctrl B", theme)),
                ),
        )
}
