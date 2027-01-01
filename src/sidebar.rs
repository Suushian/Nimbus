//! The navigation chrome: the icon ribbon and the sidebar.
//!
//! The ribbon is a narrow strip of view icons in the style of Obsidian's left
//! rail; the sidebar holds search, projects and a small daily summary, closer
//! to Notion's navigation panel.
//!
//! Ribbon + sidebar together are one independent child view ([`SidebarView`],
//! Phase 2 of the performance work in `docs/PERFORMANCE.md`): it owns the
//! search field entity and the project-hover state locally, so hovering a
//! project or typing in search re-renders only this region. It reads an
//! owned [`SidebarSnapshot`] of the parent [`Nimbus`] each render (scope,
//! sort, projects with counts, daily totals) and forwards mutations back to
//! the parent entity, which stays the single owner of the store.

use gpui::{
    Animation, AnimationExt as _, AnimationPhase, App, ClickEvent, Context, Entity, Focusable,
    MouseDownEvent, Render, SpringAnimation, Window, div, ease_out_quint, prelude::*, px,
    relative, rgb,
};

use crate::{
    components::{count_pill, glass_pane, project_dot, section_label},
    content::label_tooltip,
    icons,
    model::{Project, ProjectId, Scope, Sort, View},
    strings::Strings,
    theme::{self, Theme},
    text_field::TextField,
    ui::Nimbus,
};

/// Pitch of a ribbon item: its height plus the gap below it.
const RIBBON_PITCH: f32 = 40.0;
/// Height of a single ribbon button.
const RIBBON_BUTTON: f32 = 36.0;

/// Which element of the sidebar the pointer is over. Local to
/// [`SidebarView`] — this is the state that used to live on the root view and
/// re-render the whole window on every hover change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SidebarHover {
    Project(ProjectId),
    NewProject,
}

/// Owned copy of exactly the parent state the sidebar renders from —
/// see `content::ListSnapshot` for why a snapshot rather than a borrow.
struct SidebarSnapshot {
    theme: Theme,
    strings: &'static Strings,
    scope: Scope,
    sort: Sort,
    sidebar_open: bool,
    /// Each project with its live task count, in store order.
    projects: Vec<(Project, usize)>,
    completed_today: usize,
    done: usize,
    total: usize,
}

impl SidebarSnapshot {
    fn from_parent(parent: &Nimbus) -> Self {
        let projects = parent
            .store
            .projects()
            .iter()
            .map(|project| (project.clone(), parent.store.project_count(project.id)))
            .collect::<Vec<_>>();
        let (done, total) = parent.store.counts();
        Self {
            theme: parent.theme,
            strings: parent.strings(),
            scope: parent.scope,
            sort: parent.sort,
            sidebar_open: parent.sidebar_open,
            projects,
            completed_today: parent.store.completed_today(),
            done,
            total,
        }
    }
}

/// The ribbon + sidebar as an independent view: search field and hover state
/// are local; everything else is read from (and written back to) the parent.
pub struct SidebarView {
    parent: Entity<Nimbus>,
    search: Entity<TextField>,
    hover: Option<SidebarHover>,
    /// Project currently being renamed inline, if any.
    editing_project: Option<ProjectId>,
    /// The inline editor for `editing_project`.
    editor: Option<Entity<TextField>>,
}

impl SidebarView {
    pub fn new(parent: Entity<Nimbus>, cx: &mut Context<Self>) -> Self {
        let search = cx.new(TextField::search);
        let this = Self {
            parent,
            search,
            hover: None,
            editing_project: None,
            editor: None,
        };

        // The search field owns its text; mirror it into the parent so the
        // task list can filter as the user types. Typing in search now
        // notifies the parent (for the list) instead of the whole window
        // through a root-owned field.
        cx.observe(&this.search, |this, search, cx| {
            let text = search.read(cx).content().to_string();
            if this.parent.read(cx).query != text {
                let parent = this.parent.clone();
                parent.update(cx, |nimbus, cx| {
                    nimbus.query = text;
                    cx.notify();
                });
            }
        })
        .detach();

        this
    }

    fn set_hover(&mut self, target: SidebarHover, hovered: bool, cx: &mut Context<Self>) {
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

    /// Whether the search box currently has keyboard focus (for Esc routing
    /// in the root view's clear action).
    pub fn is_search_focused(&self, window: &Window, cx: &App) -> bool {
        self.search.read(cx).is_focused(window)
    }

    pub fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |search, cx| search.clear(window, cx));
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.search.focus_handle(cx), cx);
    }

    /// Whether the inline editor currently has keyboard focus (see the
    /// task list's equivalent for why Enter/Esc routing keys off this).
    pub fn editor_is_focused(&self, window: &Window, cx: &App) -> bool {
        self.editor
            .as_ref()
            .is_some_and(|field| field.read(cx).is_focused(window))
    }

    /// Opens the inline editor on a project, seeded with its current name
    /// (fully selected). An edit already in progress is committed first.
    fn begin_edit(&mut self, id: ProjectId, window: &mut Window, cx: &mut Context<SidebarView>) {
        if self.editing_project == Some(id) {
            return;
        }
        self.commit_edit(cx);
        let parent = self.parent.read(cx);
        let theme = parent.theme;
        let name = parent
            .store
            .project(id)
            .map(|project| project.name.clone())
            .unwrap_or_default();
        let (text_color, _placeholder, caret, selection) = theme.text_field_colors();
        let field = cx.new(|cx| {
            TextField::new(cx)
                .with_placeholder("")
                .with_font(px(14.0), px(20.0))
                .with_colors(text_color, caret, selection)
        });
        field.update(cx, |field, cx| field.set_text(&name, window, cx));
        window.focus(&field.focus_handle(cx), cx);
        self.editing_project = Some(id);
        self.editor = Some(field);
        cx.notify();
    }

    /// Applies the editor's text (trimmed; empty reverts) and closes it.
    pub fn commit_edit(&mut self, cx: &mut Context<SidebarView>) {
        let Some(id) = self.editing_project.take() else {
            return;
        };
        let name = self
            .editor
            .take()
            .map(|field| field.read(cx).content().to_string());
        if let Some(name) = name {
            let parent = self.parent.clone();
            parent.update(cx, |nimbus, cx| nimbus.rename_project(id, &name, cx));
        }
        cx.notify();
    }

    /// Closes the editor without applying anything.
    pub fn cancel_edit(&mut self, cx: &mut Context<SidebarView>) {
        if self.editing_project.take().is_some() {
            self.editor = None;
            cx.notify();
        }
    }

    /// Pushes the current theme's text-field colours into the search box
    /// (and an open rename editor, if any). Called by the root view on
    /// startup and whenever the theme settings change.
    pub fn apply_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        let (text, placeholder, caret, selection) = theme.text_field_colors();
        self.search.update(cx, |field, cx| {
            field.set_colors(text, placeholder, caret, selection, cx)
        });
        if let Some(editor) = &self.editor {
            editor.update(cx, |field, cx| {
                field.set_colors(text, placeholder, caret, selection, cx)
            });
        }
    }

    /// Re-points the search box placeholder at the current interface
    /// language (the field's colours come from `apply_theme`).
    pub fn apply_language(&mut self, strings: &'static Strings, cx: &mut Context<Self>) {
        self.search.update(cx, |field, cx| {
            field.set_placeholder(strings.search_placeholder, cx);
        });
    }
}

impl Render for SidebarView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Backstop blur-commit, as in the task list: a keyboard shortcut
        // can steal focus from the rename editor without a click.
        if self.editing_project.is_some() && !self.editor_is_focused(window, cx) {
            self.commit_edit(cx);
        }
        let snapshot = SidebarSnapshot::from_parent(self.parent.read(cx));
        div()
            .flex()
            .h_full()
            .child(render_ribbon(self, &snapshot, cx))
            .child(render_sidebar(self, &snapshot, window, cx))
    }
}

// -- ribbon ---------------------------------------------------------------

/// The icon rail on the far left. Returns `AnyElement` for the same reason
/// as `content::list`: the snapshot is a local in `SidebarView::render`, so
/// an `impl Trait` return would capture its lifetime.
fn render_ribbon(view: &SidebarView, snapshot: &SidebarSnapshot, cx: &mut Context<SidebarView>) -> gpui::AnyElement {
    let theme = snapshot.theme;

    glass_pane(theme, theme.ribbon)
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .w(px(theme::RIBBON_WIDTH))
        .h_full()
        .py_2()
        .border_r_1()
        .border_color(theme.border)
        .child(brand_mark(theme))
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .w(px(40.0))
                .child(ribbon_indicator(snapshot))
                .children(
                    View::ALL
                        .iter()
                        .map(|entry| view_button(view, snapshot, *entry, cx).into_any_element())
                        .collect::<Vec<_>>(),
                ),
        )
        .child(div().flex_1())
        .child(ribbon_button(
            "sort",
            sort_icon(snapshot.sort, theme),
            cx.listener(|this, _: &ClickEvent, _: &mut Window, cx: &mut Context<SidebarView>| {
                let parent = this.parent.clone();
                parent.update(cx, |nimbus, cx| {
                    nimbus.sort = nimbus.sort.next();
                    cx.notify();
                });
            }),
            theme,
        ))
        .child(ribbon_button(
            "sidebar",
            icons::sidebar(
                if snapshot.sidebar_open {
                    theme.text_muted
                } else {
                    theme.accent_text
                },
                20.0,
            ),
            cx.listener(|this, _: &ClickEvent, _: &mut Window, cx: &mut Context<SidebarView>| {
                let parent = this.parent.clone();
                parent.update(cx, |nimbus, cx| {
                    nimbus.sidebar_open = !nimbus.sidebar_open;
                    cx.notify();
                });
            }),
            theme,
        ))
        .into_any_element()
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
        .child(icons::check(theme.on_accent, 16.0))
}

/// The sliding highlight behind the active view icon.
fn ribbon_indicator(snapshot: &SidebarSnapshot) -> impl IntoElement {
    let theme = snapshot.theme;
    let (target, visible) = match snapshot.scope {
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
                .rounded_md()
                .bg(theme.raised)
                .with_spring(
                    "ribbon-visibility",
                    SpringAnimation::new(theme::SPRING_SMOOTH).with_epsilon(theme::SPRING_EPSILON)
                        .to(AnimationPhase(visible)),
                    move |el, phase| el.opacity(phase.0.clamp(0.0, 1.0)),
                ),
        )
        .with_spring(
            "ribbon-position",
            SpringAnimation::new(theme::SPRING_SMOOTH).with_epsilon(theme::SPRING_EPSILON).to(AnimationPhase(target)),
            move |el, phase| el.top(px(phase.0.clamp(0.0, 3.0) * RIBBON_PITCH)),
        )
}

fn view_button(_view_self: &SidebarView, snapshot: &SidebarSnapshot, view: View, cx: &mut Context<SidebarView>) -> impl IntoElement {
    let theme = snapshot.theme;
    let active = snapshot.scope == Scope::View(view);
    let color = if active { theme.accent_text } else { theme.text_muted };

    div()
        .id(("view", view.index() as usize))
        .flex()
        .items_center()
        .justify_center()
        .w(px(40.0)).h(px(RIBBON_BUTTON))
        .rounded_md()
        .cursor_pointer()
        .tooltip(label_tooltip(
            format!(
                "{} (Ctrl+{})",
                snapshot.strings.view_label(view),
                view.index() as usize + 1
            ),
            theme,
        ))
        .when(!active, |el| el.hover(|style| style.bg(theme.panel_hi)))
        .on_click(cx.listener(move |this, _: &ClickEvent, window: &mut Window, cx: &mut Context<SidebarView>| {
            let parent = this.parent.clone();
            parent.update(cx, |nimbus, cx| nimbus.set_scope(Scope::View(view), window, cx));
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
        Sort::Priority => icons::flag(theme.accent_text, 20.0),
        Sort::Due => icons::clock(theme.accent_text, 20.0),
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
        .rounded_md()
        .cursor_pointer()
        .hover(|style| style.bg(theme.panel_hi))
        .active(|style| style.opacity(0.7))
        .on_click(on_click)
        .child(icon)
}

// -- sidebar --------------------------------------------------------------

/// The navigation panel. Its width is spring-driven, so collapsing it is a
/// single continuous motion rather than a jump.
fn render_sidebar(
    view: &SidebarView,
    snapshot: &SidebarSnapshot,
    window: &mut Window,
    cx: &mut Context<SidebarView>,
) -> gpui::AnyElement {
    let theme = snapshot.theme;
    let open = snapshot.sidebar_open;

    glass_pane(theme, theme.sidebar)
        .flex()
        .flex_col()
        .h_full()
        .child(
            div()
                .flex()
                .flex_col()
                .w(px(theme::SIDEBAR_WIDTH))
                .h_full()
                .border_r_1()
                .border_color(theme.border)
                .child(search_field(view, snapshot, window, cx))
                .child(projects_section(view, snapshot, cx))
                .child(div().flex_1())
                .child(daily_summary(snapshot)),
        )
        .with_spring(
            "sidebar-width",
            SpringAnimation::new(theme::SPRING_SMOOTH).with_epsilon(theme::SPRING_EPSILON).to(AnimationPhase(if open { 1.0 } else { 0.0 })),
            move |el, phase| {
                let value = phase.0.clamp(0.0, 1.0);
                el.w(px(theme::SIDEBAR_WIDTH * value)).overflow_hidden()
            },
        )
        .into_any_element()
}

fn search_field(
    view: &SidebarView,
    snapshot: &SidebarSnapshot,
    window: &mut Window,
    cx: &mut Context<SidebarView>,
) -> impl IntoElement {
    let theme = snapshot.theme;
    let focused = view.search.read(cx).is_focused(window);

    div()
        .flex()
        .items_center()
        .gap_1p5()
        .mx_2()
        .mt_2()
        .mb_1()
        .px_2()
        .h(px(30.0))
        .rounded_md()
        .bg(theme.panel)
        .border_1()
        .child(icons::search(theme.text_faint, 14.0))
        .child(view.search.clone())
        .with_spring(
            "search-border",
            SpringAnimation::new(theme::SPRING_SMOOTH).with_epsilon(theme::SPRING_EPSILON)
                .to(AnimationPhase(if focused { 1.0 } else { 0.0 })),
            move |el, phase| {
                el.border_color(
                    phase.interpolate_between_clamped(0.0..=1.0, theme.border, theme.accent_text),
                )
            },
        )
}

fn projects_section(view: &SidebarView, snapshot: &SidebarSnapshot, cx: &mut Context<SidebarView>) -> impl IntoElement {
    let theme = snapshot.theme;

    div()
        .flex()
        .flex_col()
        .gap_0p5()
        .px_2()
        .pt_3()
        .child(section_label(snapshot.strings.projects_section, theme))
        .children(
            snapshot
                .projects
                .iter()
                .map(|(project, count)| project_row(view, snapshot, project, *count, cx).into_any_element())
                .collect::<Vec<_>>(),
        )
        .child(new_project_row(view, snapshot, cx))
}

fn project_row(view: &SidebarView, snapshot: &SidebarSnapshot, project: &Project, count: usize, cx: &mut Context<SidebarView>) -> impl IntoElement {
    let theme = snapshot.theme;
    let id = project.id;
    let active = snapshot.scope == Scope::Project(id);
    let hovered = view.hover == Some(SidebarHover::Project(id));
    let color: gpui::Hsla = rgb(project.color).into();
    // While this project is being renamed, the name slot holds the inline
    // editor instead of the name text. A double-click on the name opens
    // it; the first click still selects the project (harmless here).
    let name_slot: gpui::AnyElement = if view.editing_project == Some(id) {
        project_rename_editor(
            view.editor.as_ref().expect("editing implies an editor"),
            id,
            theme,
            cx,
        )
    } else {
        div()
            .id(("project-name", id))
            .flex_1()
            .min_w_0()
            .truncate()
            .text_sm()
            .cursor_text()
            .text_color(if active {
                theme.text
            } else {
                theme.text_muted
            })
            .on_click(cx.listener(
                move |this, click: &ClickEvent, window, cx| {
                    if click.click_count() == 2 {
                        cx.stop_propagation();
                        this.begin_edit(id, window, cx);
                    }
                },
            ))
            .child(project.name.clone())
            .into_any_element()
    };

    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .h(px(30.0))
        .px_2()
        .rounded_md()
        .cursor_pointer()
        .on_click(cx.listener(move |this, _: &ClickEvent, window: &mut Window, cx: &mut Context<SidebarView>| {
            let parent = this.parent.clone();
            parent.update(cx, |nimbus, cx| nimbus.set_scope(Scope::Project(id), window, cx));
        }))
        .on_hover(cx.listener(move |this, hovered: &bool, _: &mut Window, cx: &mut Context<SidebarView>| {
            this.set_hover(SidebarHover::Project(id), *hovered, cx);
        }))
        .child(project_dot(color))
        .child(name_slot)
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
                .on_click(cx.listener(move |this, _: &ClickEvent, window: &mut Window, cx: &mut Context<SidebarView>| {
                    cx.stop_propagation();
                    if this.hover == Some(SidebarHover::Project(id)) {
                        let parent = this.parent.clone();
                        parent.update(cx, |nimbus, cx| nimbus.remove_project(id, window, cx));
                    }
                }))
                .child(icons::close(theme.danger, 11.0)),
        )
        .child(count_pill(count, active, theme))
        .with_spring(
            ("project-bg", id),
            SpringAnimation::new(theme::SPRING_SMOOTH).with_epsilon(theme::SPRING_EPSILON).to(AnimationPhase(if active {
                1.0
            } else if hovered {
                0.45
            } else {
                0.0
            })),
            move |el, phase| el.bg(theme.raised.opacity(phase.0.clamp(0.0, 1.0))),
        )
}

/// The inline rename editor shown in place of a project's name while it
/// is being edited: an accent-tinted pill that fades in over
/// `DURATION_FAST`. Clicking anywhere outside commits (capture-phase
/// `on_mouse_down_out`), exactly as in the task list.
fn project_rename_editor(
    field: &Entity<TextField>,
    id: ProjectId,
    theme: Theme,
    cx: &mut Context<SidebarView>,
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
            ("project-rename-in", id),
            Animation::new(theme::DURATION_FAST)
                .with_easing(ease_out_quint())
                .with_max_fps(theme::ANIMATION_FPS),
            |el, delta| el.opacity(delta),
        )
        .child(field.clone())
        .into_any_element()
}

fn new_project_row(view: &SidebarView, snapshot: &SidebarSnapshot, cx: &mut Context<SidebarView>) -> impl IntoElement {
    let theme = snapshot.theme;
    let hovered = view.hover == Some(SidebarHover::NewProject);

    div()
        .id("new-project")
        .flex()
        .items_center()
        .gap_2()
        .h(px(30.0))
        .px_2()
        .rounded_md()
        .cursor_pointer()
        .on_click(cx.listener(|this, _: &ClickEvent, _: &mut Window, cx: &mut Context<SidebarView>| {
            let parent = this.parent.clone();
            parent.update(cx, |nimbus, cx| nimbus.create_project(cx));
        }))
        .on_hover(cx.listener(|this, hovered: &bool, _: &mut Window, cx: &mut Context<SidebarView>| {
            this.set_hover(SidebarHover::NewProject, *hovered, cx);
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
                .child(snapshot.strings.new_project),
        )
        .with_spring(
            "new-project-bg",
            SpringAnimation::new(theme::SPRING_SMOOTH).with_epsilon(theme::SPRING_EPSILON)
                .to(AnimationPhase(if hovered { 0.45 } else { 0.0 })),
            move |el, phase| el.bg(theme.raised.opacity(phase.0.clamp(0.0, 1.0))),
        )
}

/// A small daily summary pinned to the bottom of the sidebar.
fn daily_summary(snapshot: &SidebarSnapshot) -> impl IntoElement {
    let theme = snapshot.theme;
    let (done, total) = (snapshot.done, snapshot.total);
    let open = total - done;
    let completed_today = snapshot.completed_today;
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
        .child(section_label(snapshot.strings.today_section, theme))
        .child(summary_row(
            snapshot.strings.completed_today,
            completed_today.to_string(),
            theme,
        ))
        .child(summary_row(
            snapshot.strings.still_open,
            open.to_string(),
            theme,
        ))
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
                            SpringAnimation::new(theme::SPRING_SMOOTH).with_epsilon(theme::SPRING_EPSILON)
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

