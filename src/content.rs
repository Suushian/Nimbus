//! The main pane: header, composer, task list and status bar.
//!
//! This is the "page" half of the interface — the part that reads like a Notion
//! document rather than a control panel.
//!
//! The task list is its own view ([`ListView`], Phase 2 of the performance
//! work in `docs/PERFORMANCE.md`): it owns the row-hover state locally, so
//! moving the pointer across rows re-renders only the list — not the ribbon,
//! sidebar, header and status bar behind it. It holds no task data of its
//! own; each render takes an owned [`ListSnapshot`] of the parent [`Nimbus`]
//! (visible tasks, projects, query) and reports mutations back to the parent
//! through its entity handle. The header, composer and status bar stay in
//! the root view with the rest of the state.

use std::time::Instant;

use gpui::{
    Animation, AnimationExt as _, AnimationPhase, App, AppContext, ClickEvent, Context, Entity,
    Focusable, MouseDownEvent, Render, ScrollHandle, SharedString, SpringAnimation, Window, div,
    ease_out_quint, prelude::*, px,
};

use crate::{
    components::{
        checkbox, due_badge, empty_state, glass_pane, keycap, priority_dot, progress_ring,
        timer_ring,
    },
    icons,
    model::{self, Project, Scope, Task, TaskId, View},
    text_field::TextField,
    strings::Strings,
    theme::{self, Theme},
    ui::Nimbus,
};

/// Compose the whole main pane. The list itself is a child view (`list`)
/// owned by the root; everything around it stays root-rendered. While a
/// focus session runs, the pane is replaced by the focus timer instead.
pub(crate) fn render(
    nimbus: &Nimbus,
    list: &Entity<ListView>,
    window: &mut Window,
    cx: &mut Context<Nimbus>,
) -> gpui::AnyElement {
    let theme = nimbus.theme;

    if nimbus.focus.is_some() {
        return focus_view(nimbus, cx);
    }

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .bg(theme.canvas)
        .child(header(nimbus))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .px(px(theme::CONTENT_PADDING))
                .child(composer(nimbus, window, cx))
                .child(list.clone()),
        )
        .child(status_bar(nimbus, cx))
        .into_any_element()
}

// -- focus mode -----------------------------------------------------------

/// The main pane while a focus session runs: a large timer ring, the task,
/// and the session controls. Rebuilt on every 100 ms tick from the timer
/// loop in `Nimbus::start_focus` — cheap, because the sidebar and title bar
/// are separate views and are not re-rendered.
fn focus_view(nimbus: &Nimbus, cx: &mut Context<Nimbus>) -> gpui::AnyElement {
    let theme = nimbus.theme;
    let strings = nimbus.strings();
    let session = nimbus.focus.as_ref().expect("render checks focus first");
    let now = Instant::now();
    let remaining = session.remaining(now);
    let clock = {
        let secs = remaining.as_secs();
        format!("{:02}:{:02}", secs / 60, secs % 60)
    };
    let finished = session.is_finished();
    let status = if finished {
        strings.session_complete
    } else if session.is_paused() {
        strings.paused
    } else {
        strings.focusing
    };

    div()
        .flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .bg(theme.canvas)
        .items_center()
        .justify_center()
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_4()
                .child(timer_ring(session.fraction(now), 210.0, clock, theme))
                .child(
                    div()
                        .text_xl()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(session.title.clone()),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.text_muted)
                        .child(strings.session_line(
                            status,
                            nimbus.store.settings().focus_minutes,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .mt_2()
                        .when(!finished, |el| {
                            let (icon, label) = if session.is_paused() {
                                (icons::play(theme.text, 13.0), strings.resume)
                            } else {
                                (icons::pause(theme.text, 13.0), strings.pause_btn)
                            };
                            el.child(focus_button(
                                "focus-pause",
                                icon,
                                label,
                                theme,
                                cx,
                                |this, _, cx| this.toggle_focus_pause(cx),
                            ))
                        })
                        .when(finished, |el| {
                            el.child(focus_button(
                                "focus-again",
                                icons::play(theme.text, 13.0),
                                strings.again,
                                theme,
                                cx,
                                |this, _, cx| this.restart_focus(cx),
                            ))
                        })
                        .child(focus_button(
                            "focus-complete",
                            icons::check(theme.text, 13.0),
                            strings.complete_task,
                            theme,
                            cx,
                            |this, window, cx| this.complete_focused(window, cx),
                        ))
                        .child(focus_button(
                            "focus-stop",
                            icons::close(theme.text_muted, 12.0),
                            strings.stop_btn,
                            theme,
                            cx,
                            |this, _, cx| this.stop_focus(cx),
                        )),
                ),
        )
        .into_any_element()
}

/// A pill-shaped control in the focus view.
fn focus_button(
    id: &'static str,
    icon: gpui::Svg,
    label: &'static str,
    theme: Theme,
    cx: &mut Context<Nimbus>,
    on_click: impl Fn(&mut Nimbus, &mut Window, &mut Context<Nimbus>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_1p5()
        .px_3()
        .h(px(30.0))
        .rounded_md()
        .cursor_pointer()
        .bg(theme.panel)
        .border_1()
        .border_color(theme.border)
        .text_sm()
        .text_color(theme.text)
        .hover(|style| style.bg(theme.panel_hi))
        .on_click(cx.listener(
            move |this, _: &ClickEvent, window: &mut Window, cx: &mut Context<Nimbus>| {
                on_click(this, window, cx);
            },
        ))
        .child(icon)
        .child(label)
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
                            nimbus.strings().all_clear_line(done, total)
                        } else {
                            nimbus.strings().progress_line(
                                &model::date_label_fmt_lang(
                                    nimbus.store.date_format(),
                                    nimbus.strings().lang,
                                ),
                                done,
                                total,
                            )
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
        .rounded_lg()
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
                    .text_color(theme.accent_text)
                    .child(icons::clock(theme.accent_text, 11.0))
                    .child(due.label_fmt_lang(
                        nimbus.store.date_format(),
                        nimbus.strings().lang,
                    )),
            )
        })
        .child(add_button(nimbus, has_text, cx))
        .with_spring(
            "composer-border",
            SpringAnimation::new(theme::SPRING_SMOOTH).with_epsilon(theme::SPRING_EPSILON)
                .to(AnimationPhase(if focused { 1.0 } else { 0.0 })),
            move |el, phase| {
                el.border_color(
                    phase.interpolate_between_clamped(0.0..=1.0, theme.border, theme.accent_text),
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
            SpringAnimation::new(theme::SPRING_SNAPPY).with_epsilon(theme::SPRING_EPSILON)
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
                        theme.on_accent,
                    ),
                    15.0,
                ))
            },
        )
}

// -- list -----------------------------------------------------------------

/// Owned copy of exactly the parent state the list renders from.
///
/// Taken fresh on each list render (cloning the visible tasks and the short
/// project list). An owned snapshot is what lets a child view render without
/// holding a borrow on the parent entity across listener registration, and
/// cloning `String` titles here is still far cheaper than rebuilding every
/// row's element tree *and* the rest of the window on each hover frame.
struct ListSnapshot {
    theme: Theme,
    strings: &'static Strings,
    scope: Scope,
    query: String,
    date_format: model::DateFormat,
    tasks: Vec<Task>,
    projects: Vec<Project>,
}

impl ListSnapshot {
    fn from_parent(parent: &Nimbus) -> Self {
        Self {
            theme: parent.theme,
            strings: parent.strings(),
            scope: parent.scope,
            query: parent.query.clone(),
            date_format: parent.store.date_format(),
            tasks: parent.store.visible(parent.scope, parent.sort, &parent.query),
            projects: parent.store.projects().to_vec(),
        }
    }
}

/// The task list as an independent view.
///
/// Owns the row-hover state and the inline rename editor. Mutations
/// (toggle, priority, delete, rename) are forwarded to the parent
/// [`Nimbus`] entity, which remains the single owner of the store — this
/// view never touches task data directly.
pub struct ListView {
    parent: Entity<Nimbus>,
    hover: Option<TaskId>,
    /// Task under the keyboard cursor (↑/↓), highlighted like a hover.
    /// Hovering or clicking a row moves it too, so mouse and keyboard
    /// always agree on "the current task".
    cursor: Option<TaskId>,
    /// Scroll position of the list, so keyboard navigation can bring the
    /// cursor row back into view.
    scroll: ScrollHandle,
    /// Task currently being renamed inline, if any.
    editing: Option<TaskId>,
    /// The inline editor for `editing`, kept alive across renders while
    /// the user types.
    editor: Option<Entity<TextField>>,
}

impl ListView {
    pub fn new(parent: Entity<Nimbus>, _cx: &mut Context<Self>) -> Self {
        Self {
            parent,
            hover: None,
            cursor: None,
            scroll: ScrollHandle::new(),
            editing: None,
            editor: None,
        }
    }

    fn set_hover(&mut self, target: TaskId, hovered: bool, cx: &mut Context<Self>) {
        if hovered {
            self.cursor = Some(target);
        }
        let next = if hovered {
            Some(target)
        } else if self.hover == Some(target) {
            None
        } else {
            self.hover
        };
        if next != self.hover {
            self.hover = next;
            cx.notify();
        }
    }

    /// Whether the inline editor currently has keyboard focus. Enter/Esc
    /// routing in the root view keys off this, so a stale editor (focus
    /// stolen by a shortcut) never hijacks those keys.
    pub fn editor_is_focused(&self, window: &Window, cx: &App) -> bool {
        self.editor
            .as_ref()
            .is_some_and(|field| field.read(cx).is_focused(window))
    }

    /// The task under the keyboard cursor, if any.
    pub fn cursor_task(&self) -> Option<TaskId> {
        self.cursor
    }

    fn visible_tasks(&self, cx: &App) -> Vec<Task> {
        let parent = self.parent.read(cx);
        parent
            .store
            .visible(parent.scope, parent.sort, &parent.query)
    }

    /// Index of the cursor task within the currently visible list.
    pub fn cursor_index(&self, cx: &App) -> Option<usize> {
        let cursor = self.cursor?;
        self.visible_tasks(cx)
            .iter()
            .position(|task| task.id == cursor)
    }

    fn place_cursor(&mut self, tasks: &[Task], index: usize, cx: &mut Context<Self>) {
        if tasks.is_empty() {
            self.cursor = None;
        } else {
            let index = index.min(tasks.len() - 1);
            self.cursor = Some(tasks[index].id);
            self.scroll.scroll_to_item(index);
        }
        cx.notify();
    }

    /// Moves the keyboard cursor by `delta` rows within the visible list,
    /// starting at the first (or last, going up) row when unset.
    pub fn move_cursor(&mut self, delta: i32, cx: &mut Context<Self>) {
        let tasks = self.visible_tasks(cx);
        if tasks.is_empty() {
            self.cursor = None;
            cx.notify();
            return;
        }
        let current = self
            .cursor
            .and_then(|id| tasks.iter().position(|task| task.id == id));
        let next = match current {
            Some(index) => (index as i32 + delta).clamp(0, tasks.len() as i32 - 1) as usize,
            None => {
                if delta < 0 {
                    tasks.len() - 1
                } else {
                    0
                }
            }
        };
        self.place_cursor(&tasks, next, cx);
    }

    /// Puts the cursor on a specific visible index (clamped), scrolling it
    /// into view. Used after deleting the cursor row so the cursor lands on
    /// whatever took its place.
    pub fn set_cursor_index(&mut self, index: usize, cx: &mut Context<Self>) {
        let tasks = self.visible_tasks(cx);
        self.place_cursor(&tasks, index, cx);
    }

    /// Opens the inline editor on a task, seeded with its current title
    /// (fully selected). An edit already in progress is committed first.
    pub(crate) fn begin_edit(&mut self, id: TaskId, window: &mut Window, cx: &mut Context<ListView>) {
        if self.editing == Some(id) {
            return;
        }
        self.commit_edit(cx);
        let parent = self.parent.read(cx);
        let theme = parent.theme;
        let title = parent
            .store
            .task(id)
            .map(|task| task.title.clone())
            .unwrap_or_default();
        let (text_color, _placeholder, caret, selection) = theme.text_field_colors();
        let field = cx.new(|cx| {
            TextField::new(cx)
                .with_placeholder("")
                .with_font(px(14.0), px(20.0))
                .with_colors(text_color, caret, selection)
        });
        field.update(cx, |field, cx| field.set_text(&title, window, cx));
        window.focus(&field.focus_handle(cx), cx);
        self.editing = Some(id);
        self.editor = Some(field);
        cx.notify();
    }

    /// Applies the editor's text (trimmed; empty reverts) and closes it.
    pub fn commit_edit(&mut self, cx: &mut Context<ListView>) {
        let Some(id) = self.editing.take() else {
            return;
        };
        let title = self
            .editor
            .take()
            .map(|field| field.read(cx).content().to_string());
        if let Some(title) = title {
            let parent = self.parent.clone();
            parent.update(cx, |nimbus, cx| nimbus.rename_task(id, &title, cx));
        }
        cx.notify();
    }

    /// Closes the editor without applying anything.
    pub fn cancel_edit(&mut self, cx: &mut Context<ListView>) {
        if self.editing.take().is_some() {
            self.editor = None;
            cx.notify();
        }
    }

    /// Pushes the current theme's text-field colours into the open rename
    /// editor, if any. Called by the root view on startup and whenever
    /// the theme settings change.
    pub fn apply_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        let Some(editor) = &self.editor else {
            return;
        };
        let (text, placeholder, caret, selection) = theme.text_field_colors();
        editor.update(cx, |field, cx| {
            field.set_colors(text, placeholder, caret, selection, cx)
        });
    }
}

impl Render for ListView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Backstop blur-commit: mouse blur is handled at capture time by
        // the editor's `on_mouse_down_out`, but a keyboard shortcut can
        // steal focus without a click (e.g. Cmd+K opening search). An
        // editor that exists but is no longer focused finishes its edit.
        if self.editing.is_some() && !self.editor_is_focused(window, cx) {
            self.commit_edit(cx);
        }
        let snapshot = ListSnapshot::from_parent(self.parent.read(cx));
        list(self, &snapshot, cx)
    }
}

// Returns `AnyElement` rather than `impl IntoElement`: the snapshot is a
// local in `ListView::render`, so an `impl Trait` here would capture its
// lifetime and could not satisfy `Render`'s `'static` element bound.
fn list(view: &ListView, snapshot: &ListSnapshot, cx: &mut Context<ListView>) -> gpui::AnyElement {
    let tasks = &snapshot.tasks;

    // Rows are direct children of the scroll container (with a trailing
    // spacer for bottom padding) so the ScrollHandle can address them by
    // index for keyboard navigation.
    let mut container = div()
        .id("task-list")
        .track_scroll(&view.scroll)
        .flex_1()
        .min_h_0()
        .mt_3()
        .flex()
        .flex_col()
        .gap_0p5()
        .overflow_y_scroll();

    if tasks.is_empty() {
        container = container.child(empty_state_for(snapshot));
    } else {
        container = container
            .children(
                tasks
                    .iter()
                    .map(|task| row(view, snapshot, task, cx).into_any_element())
                    .collect::<Vec<_>>(),
            )
            .child(div().h(px(16.0)));
    }

    container.into_any_element()
}

fn row(view: &ListView, snapshot: &ListSnapshot, task: &Task, cx: &mut Context<ListView>) -> impl IntoElement {
    let theme = snapshot.theme;
    let id = task.id;
    let hovered = view.hover == Some(id);
    let keyboard_cursor = view.cursor == Some(id);
    let project = task
        .project
        .and_then(|pid| snapshot.projects.iter().find(|project| project.id == pid));
    // While this row is being renamed, the title slot holds the inline
    // editor instead of the title text.
    let title_slot: gpui::AnyElement = if view.editing == Some(id) {
        rename_editor(
            view.editor.as_ref().expect("editing implies an editor"),
            id,
            theme,
            cx,
        )
    } else {
        task_title(id, task, theme, snapshot.strings, cx)
    };

    div()
        .with_animation(
            ("row-enter", id),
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
                .rounded_md()
                .cursor_pointer()
                .on_click(cx.listener(
                    move |this, _: &ClickEvent, window: &mut Window, cx: &mut Context<ListView>| {
                        this.cursor = Some(id);
                        let parent = this.parent.clone();
                        parent.update(cx, |nimbus, cx| nimbus.toggle(id, window, cx));
                    },
                ))
                .on_hover(cx.listener(
                    move |this, hovered: &bool, _: &mut Window, cx: &mut Context<ListView>| {
                        this.set_hover(id, *hovered, cx);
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
                        .child(title_slot)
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
                .when_some(task.due, |el, due| {
                    el.child(due_badge(
                        due,
                        snapshot.date_format,
                        task.recurrence,
                        theme,
                        snapshot.strings.lang,
                    ))
                })
                .when(!task.done, |el| {
                    el.child(row_focus_button(id, hovered, theme, snapshot.strings, cx))
                })
                .child(repeat_button(
                    id,
                    task.recurrence,
                    hovered,
                    theme,
                    snapshot.strings,
                    cx,
                ))
                .child(priority_button(
                    id,
                    task.priority,
                    theme,
                    snapshot.strings,
                    cx,
                ))
                .child(delete_button(id, hovered, theme, snapshot.strings, cx))
                .with_spring(
                    ("row-bg", id),
                    SpringAnimation::new(theme::SPRING_SMOOTH).with_epsilon(theme::SPRING_EPSILON)
                        .to(AnimationPhase(if hovered || keyboard_cursor {
                        1.0
                    } else {
                        0.0
                    })),
                    move |el, phase| el.bg(theme.panel_hi.opacity(phase.0.clamp(0.0, 1.0))),
                ),
        )
}

/// The inline rename editor shown in place of a task's title while it is
/// being edited: an accent-tinted pill that fades in over `DURATION_FAST`.
/// Clicking anywhere outside it commits the rename (capture-phase
/// `on_mouse_down_out`), so the edit finishes exactly where the user
/// clicks next.
fn rename_editor(
    field: &Entity<TextField>,
    id: TaskId,
    theme: Theme,
    cx: &mut Context<ListView>,
) -> gpui::AnyElement {
    div()
        .flex_1()
        .min_w_0()
        .rounded_md()
        .bg(theme.accent_faint)
        .px_2()
        .on_mouse_down_out(cx.listener(
            |this, _: &MouseDownEvent, _window, cx| this.commit_edit(cx),
        ))
        .with_animation(
            ("rename-in", id),
            Animation::new(theme::DURATION_FAST)
                .with_easing(ease_out_quint())
                .with_max_fps(theme::ANIMATION_FPS),
            |el, delta| el.opacity(delta),
        )
        .child(field.clone())
        .into_any_element()
}

/// A task's title at rest. Single clicks are swallowed here (the row would
/// toggle the task) so a double-click can open the inline editor without
/// completing the task first — including not spawning a recurring
/// successor. The checkbox and the row padding around the title still
/// toggle.
fn task_title(
    id: TaskId,
    task: &Task,
    theme: Theme,
    strings: &'static Strings,
    cx: &mut Context<ListView>,
) -> gpui::AnyElement {
    div()
        .id(("task-title", id))
        .truncate()
        .text_sm()
        .cursor_text()
        .text_color(if task.done {
            theme.text_faint
        } else {
            theme.text
        })
        .when(task.done, |el| el.line_through())
        .on_click(cx.listener(
            move |this, click: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if click.click_count() == 2 {
                    this.begin_edit(id, window, cx);
                }
            },
        ))
        .tooltip(label_tooltip(strings.double_click_rename, theme))
        .child(task.title.clone())
        .into_any_element()
}

/// A one-line tooltip for icon-only controls: the same panel/border
/// tokens as the surfaces underneath, so it reads as part of the window.
struct LabelTooltip {
    text: SharedString,
    theme: Theme,
}

impl Render for LabelTooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_sm()
            .bg(self.theme.panel_hi)
            .border_1()
            .border_color(self.theme.border_strong)
            .shadow(vec![gpui::BoxShadow::new(
                px(0.0),
                px(4.0),
                self.theme.shade.opacity(0.5),
            )
            .blur_radius(px(12.0))])
            .child(div().text_xs().text_color(self.theme.text).child(self.text.clone()))
    }
}

pub(crate) fn label_tooltip(
    text: impl Into<SharedString>,
    theme: Theme,
) -> impl Fn(&mut Window, &mut App) -> gpui::AnyView + 'static {
    let text: SharedString = text.into();
    move |_, cx| {
        cx.new(|_| LabelTooltip {
            text: text.clone(),
            theme,
        })
        .into()
    }
}

fn priority_button(
    id: TaskId,
    priority: model::Priority,
    theme: Theme,
    strings: &'static Strings,
    cx: &mut Context<ListView>,
) -> impl IntoElement {
    let priority_name = strings.priority_name(priority);
    div()
        .id(("priority", id))
        .flex()
        .items_center()
        .justify_center()
        .size(px(26.0))
        .rounded_md()
        .cursor_pointer()
        .hover(|style| style.bg(theme.raised))
        .on_click(cx.listener(move |this, _: &ClickEvent, window: &mut Window, cx: &mut Context<ListView>| {
            cx.stop_propagation();
            let parent = this.parent.clone();
            parent.update(cx, |nimbus, cx| nimbus.cycle_priority(id, window, cx));
        }))
        .tooltip(label_tooltip(
            strings.priority_tooltip(priority_name),
            theme,
        ))
        .child(priority_dot(priority, theme))
}

/// Starts a focus session on this task. Only rendered for open tasks;
/// faded out until the row is hovered, with the same invisible-click guard
/// as the delete button.
fn row_focus_button(
    id: TaskId,
    hovered: bool,
    theme: Theme,
    strings: &'static Strings,
    cx: &mut Context<ListView>,
) -> impl IntoElement {
    div()
        .id(("focus", id))
        .flex()
        .items_center()
        .justify_center()
        .size(px(26.0))
        .rounded_md()
        .cursor_pointer()
        .opacity(if hovered { 1.0 } else { 0.0 })
        .hover(|style| style.bg(theme.raised))
        .on_click(cx.listener(move |this, _: &ClickEvent, _: &mut Window, cx: &mut Context<ListView>| {
            cx.stop_propagation();
            if this.hover == Some(id) {
                let parent = this.parent.clone();
                parent.update(cx, |nimbus, cx| nimbus.start_focus(id, cx));
            }
        }))
        .tooltip(label_tooltip(strings.focus_tooltip, theme))
        .child(icons::crosshair(theme.text_muted, 13.0))
}

/// Cycles the repetition rule (off → Daily → Weekly → Monthly). Faded out
/// for one-off tasks until the row is hovered; always visible while a rule
/// is set so the state can be changed back.
fn repeat_button(
    id: TaskId,
    recurrence: Option<model::Recurrence>,
    hovered: bool,
    theme: Theme,
    strings: &'static Strings,
    cx: &mut Context<ListView>,
) -> impl IntoElement {
    let active = recurrence.is_some();
    let color = if active { theme.accent_text } else { theme.text_muted };

    div()
        .id(("repeat", id))
        .flex()
        .items_center()
        .justify_center()
        .size(px(26.0))
        .rounded_md()
        .cursor_pointer()
        .opacity(if hovered || active { 1.0 } else { 0.0 })
        .hover(|style| style.bg(theme.raised))
        .on_click(cx.listener(move |this, _: &ClickEvent, window: &mut Window, cx: &mut Context<ListView>| {
            cx.stop_propagation();
            if this.hover == Some(id) || active {
                let parent = this.parent.clone();
                parent.update(cx, |nimbus, cx| nimbus.cycle_recurrence(id, window, cx));
            }
        }))
        .tooltip(label_tooltip(
            strings.repeat_tooltip(strings.recurrence_label_opt(recurrence)),
            theme,
        ))
        .child(icons::repeat(color, 13.0))
}

fn delete_button(
    id: TaskId,
    hovered: bool,
    theme: Theme,
    strings: &'static Strings,
    cx: &mut Context<ListView>,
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
        .on_click(cx.listener(move |this, _: &ClickEvent, window: &mut Window, cx: &mut Context<ListView>| {
            cx.stop_propagation();
            // The button fades out when the row is not hovered, so make sure a
            // stray click on an invisible target cannot delete anything.
            if this.hover == Some(id) {
                let parent = this.parent.clone();
                parent.update(cx, |nimbus, cx| nimbus.delete(id, window, cx));
            }
        }))
        .tooltip(label_tooltip(strings.delete_tooltip, theme))
        .with_spring(
            ("row-delete", id),
            SpringAnimation::new(theme::SPRING_SNAPPY).with_epsilon(theme::SPRING_EPSILON)
                .to(AnimationPhase(if hovered { 1.0 } else { 0.0 })),
            move |el, phase| el.opacity(phase.0.clamp(0.0, 1.0)),
        )
        .child(icons::trash(theme.danger, 14.0))
}

// -- empty states ---------------------------------------------------------

fn empty_state_for(snapshot: &ListSnapshot) -> gpui::AnyElement {
    let theme = snapshot.theme;

    if !snapshot.query.trim().is_empty() {
        return empty_state(
            theme,
            icons::search(theme.text_faint, 44.0),
            snapshot.strings.empty_no_matches_title,
            snapshot.strings.empty_no_matches_sub,
        )
        .into_any_element();
    }

    match snapshot.scope {
        Scope::View(View::Inbox) => empty_state(
            theme,
            icons::inbox(theme.text_faint, 44.0),
            snapshot.strings.empty_inbox_title,
            snapshot.strings.empty_inbox_sub,
        )
        .into_any_element(),
        Scope::View(View::Today) => empty_state(
            theme,
            icons::sun(theme.text_faint, 44.0),
            snapshot.strings.empty_today_title,
            snapshot.strings.empty_today_sub,
        )
        .into_any_element(),
        Scope::View(View::Upcoming) => empty_state(
            theme,
            icons::calendar(theme.text_faint, 44.0),
            snapshot.strings.empty_upcoming_title,
            snapshot.strings.empty_upcoming_sub,
        )
        .into_any_element(),
        Scope::View(View::Done) => empty_state(
            theme,
            icons::check_circle(theme.text_faint, 44.0),
            snapshot.strings.empty_done_title,
            snapshot.strings.empty_done_sub,
        )
        .into_any_element(),
        Scope::Project(_) => empty_state(
            theme,
            icons::folder(theme.text_faint, 44.0),
            snapshot.strings.empty_project_title,
            snapshot.strings.empty_project_sub,
        )
        .into_any_element(),
    }
}

// -- status bar -----------------------------------------------------------

fn status_bar(nimbus: &Nimbus, cx: &mut Context<Nimbus>) -> impl IntoElement {
    let theme = nimbus.theme;
    let strings = nimbus.strings();
    let (done, total) = nimbus.store.counts();
    let open = total - done;

    // The status bar is a glass pane in its own right, so it keeps its rim
    // light rather than just a flat divider against the list.
    glass_pane(theme, theme.ribbon)
        .flex()
        .items_center()
        .justify_between()
        .h(px(34.0))
        .px(px(theme::CONTENT_PADDING))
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
                        .child(strings.saved),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child(strings.open_done_line(open, done)),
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
                            .text_color(theme.accent_text)
                            .hover(|style| style.bg(theme.accent_faint))
                            .on_click(cx.listener(|this, _: &ClickEvent, window: &mut Window, cx: &mut Context<Nimbus>| {
                                this.undo_last(window, cx);
                            }))
                            .child(icons::undo(theme.accent_text, 12.0))
                            .child(strings.undo_label),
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
                        .id("settings")
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(px(26.0))
                        .h(px(20.0))
                        .rounded_sm()
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.raised))
                        .on_click(cx.listener(|this, _: &ClickEvent, _: &mut Window, cx: &mut Context<Nimbus>| {
                            this.open_settings(cx);
                        }))
                        .tooltip(label_tooltip(strings.settings_tooltip, theme))
                        .child(icons::sliders(theme.text_muted, 14.0)),
                )
                .child(
                    div()
                        .id("date-format")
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
                            let next = this.store.date_format().other();
                            this.store.set_date_format(next);
                            this.persist(cx);
                        }))
                        .tooltip(label_tooltip(
                            strings.calendar_tooltip(
                                strings.date_format_label(nimbus.store.date_format()),
                            ),
                            theme,
                        ))
                        .child(icons::calendar(theme.text_faint, 13.0))
                        .child(strings.date_format_label(nimbus.store.date_format())),
                )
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
                        .tooltip(label_tooltip(
                            strings.sort_tooltip(strings.sort_label(nimbus.sort)),
                            theme,
                        ))
                        .child(icons::sort(theme.text_faint, 13.0))
                        .child(strings.sort_label(nimbus.sort)),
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
