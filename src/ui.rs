//! The application window: layout, interaction and motion.
//!
//! [`Nimbus`] is the root view. It owns the [`Store`], the current [`Scope`],
//! the sort order, the search query and the composer [`TextField`] entity,
//! and composes the interface from two child views — the sidebar/ribbon
//! (`sidebar::SidebarView`, which owns the search field) and the task list
//! (`content::ListView`) — each of which owns only its local hover state and
//! reads the rest from here through an entity handle. See
//! `docs/PERFORMANCE.md` Phase 2 for why the split exists.
//!
//! Nothing here mutates state during `render`; all changes happen in event
//! handlers, which then call `cx.notify()`.

use std::time::{Duration, Instant};

use gpui::{
    App, ClickEvent, Context, Focusable, MouseButton, MouseDownEvent, Render, Window,
    WindowControlArea, div, prelude::*, px,
};

use crate::{
    components::{glass_pane, grain_document, grain_overlay, sheen_pane},
    content,
    icons,
    model::{ProjectId, Scope, Sort, Store, Task, TaskId, View},
    sidebar,
    text_field::TextField,
    theme::{self, Theme},
};

use self::actions::*;

pub(crate) mod actions {
    //! The actions bound to keys in `main.rs` and handled by [`Nimbus`].

    gpui::actions!([
        SubmitTask,
        ClearInput,
        FocusComposer,
        FocusSearch,
        ViewInbox,
        ViewToday,
        ViewUpcoming,
        ViewDone,
        ToggleSidebar,
        Undo,
        NewProject,
        CycleSort,
    ]);
}

/// Length of one focus (Pomodoro) session.
pub(crate) const FOCUS_DURATION: Duration = Duration::from_secs(25 * 60);

/// A running focus session on one task. Elapsed time is tracked as
/// `elapsed_before_pause` plus the current running stretch, so pausing is
/// just a matter of folding the stretch into the accumulator.
pub(crate) struct FocusSession {
    /// Session id, matched against the timer loop that spawned it.
    pub(crate) id: u64,
    pub(crate) task_id: TaskId,
    /// Title snapshot taken at start; the task itself may be edited or
    /// deleted while focusing, and the view must not break.
    pub(crate) title: String,
    started_at: Instant,
    elapsed_before_pause: Duration,
    paused: bool,
    finished: bool,
}

impl FocusSession {
    pub(crate) fn elapsed(&self, now: Instant) -> Duration {
        self.elapsed_before_pause
            + if self.paused {
                Duration::ZERO
            } else {
                now.duration_since(self.started_at)
            }
    }

    pub(crate) fn remaining(&self, now: Instant) -> Duration {
        FOCUS_DURATION.saturating_sub(self.elapsed(now))
    }

    pub(crate) fn fraction(&self, now: Instant) -> f32 {
        (self.elapsed(now).as_secs_f32() / FOCUS_DURATION.as_secs_f32()).clamp(0.0, 1.0)
    }

    pub(crate) fn is_paused(&self) -> bool {
        self.paused
    }

    pub(crate) fn is_finished(&self) -> bool {
        self.finished
    }
}

pub struct Nimbus {
    pub(crate) store: Store,
    pub(crate) scope: Scope,
    pub(crate) sort: Sort,
    pub(crate) query: String,
    pub(crate) sidebar_open: bool,
    pub(crate) theme: Theme,
    pub(crate) input: gpui::Entity<TextField>,
    /// Ribbon + sidebar child view (owns the search field and project hover).
    pub(crate) sidebar: gpui::Entity<sidebar::SidebarView>,
    /// Task-list child view (owns row hover).
    pub(crate) list: gpui::Entity<content::ListView>,
    /// The last task deleted, kept so `Undo` can put it back.
    pub(crate) undo: Option<Task>,
    /// Active focus session, if any. While set, the main pane shows the
    /// focus timer instead of the list (see `content::focus_view`).
    pub(crate) focus: Option<FocusSession>,
    /// Monotonic id handed to each focus session; the timer loop captures
    /// it so a stale loop from a previous session stops itself.
    focus_seq: u64,
    /// Which window-control button (`"minimize"` / `"maximize"` / `"close"`)
    /// the pointer is over, so the title bar can re-tint the glyphs — their
    /// colour is baked into the SVG at build time and cannot follow a
    /// CSS-style hover on the wrapper.
    window_hover: Option<&'static str>,
    /// Cached film-grain SVG document, keyed by `grain_size`. Rebuilt only
    /// when the window is resized — see `components::grain_document` for why
    /// rebuilding it every frame is wasteful during 60 fps animations.
    pub(crate) grain_document: std::sync::Arc<str>,
    pub(crate) grain_size: (u32, u32),
}

impl Nimbus {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(TextField::new);
        window.focus(&input.focus_handle(cx), cx);

        // Child views get a handle to this entity for reading shared state
        // and forwarding mutations; they own no task data themselves. The
        // search field now lives in the sidebar view, which mirrors its
        // text into `query` here (see `SidebarView::new`).
        let parent = cx.entity();
        let sidebar = cx.new(|cx| sidebar::SidebarView::new(parent.clone(), cx));
        let list = cx.new(|cx| content::ListView::new(parent, cx));

        Self {
            store: Store::load(),
            scope: Scope::View(View::Today),
            sort: Sort::Manual,
            query: String::new(),
            sidebar_open: true,
            theme: Theme::dark(),
            input,
            sidebar,
            list,
            undo: None,
            focus: None,
            focus_seq: 0,
            window_hover: None,
            grain_document: std::sync::Arc::from(""),
            grain_size: (0, 0),
        }
    }

    // -- persistence -------------------------------------------------------

    /// Writes to disk. Called after every mutation so the app can be closed at
    /// any moment without losing state.
    pub(crate) fn persist(&mut self, cx: &mut Context<Self>) {
        self.store.save();
        cx.notify();
    }

    // -- actions -----------------------------------------------------------

    /// Adds whatever is in the composer, filing it under the current scope.
    pub(crate) fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.input.read(cx).content().trim().to_string();
        if title.is_empty() {
            return;
        }
        let (project, due) = match self.scope {
            Scope::Project(id) => (Some(id), None),
            Scope::View(view) => (None, view.default_due()),
        };
        self.store.add(&title, project, due);
        self.input.update(cx, |input, cx| input.clear(window, cx));
        self.persist(cx);
    }

    fn on_submit(&mut self, _: &SubmitTask, window: &mut Window, cx: &mut Context<Self>) {
        // A focused inline rename editor captures Enter first.
        if self.list.read(cx).editor_is_focused(window, cx) {
            let list = self.list.clone();
            list.update(cx, |list, cx| list.commit_edit(cx));
            window.focus(&self.input.focus_handle(cx), cx);
            return;
        }
        if self.sidebar.read(cx).editor_is_focused(window, cx) {
            let sidebar = self.sidebar.clone();
            sidebar.update(cx, |sidebar, cx| sidebar.commit_edit(cx));
            window.focus(&self.input.focus_handle(cx), cx);
            return;
        }
        // Only the composer submits; Enter inside the search box is ignored.
        if self.input.read(cx).is_focused(window) {
            self.submit(window, cx);
        }
    }

    fn on_clear(&mut self, _: &ClearInput, window: &mut Window, cx: &mut Context<Self>) {
        // Esc cancels a focused inline rename first — it is the most
        // local edit in progress.
        if self.list.read(cx).editor_is_focused(window, cx) {
            let list = self.list.clone();
            list.update(cx, |list, cx| list.cancel_edit(cx));
            window.focus(&self.input.focus_handle(cx), cx);
            cx.notify();
            return;
        }
        if self.sidebar.read(cx).editor_is_focused(window, cx) {
            let sidebar = self.sidebar.clone();
            sidebar.update(cx, |sidebar, cx| sidebar.cancel_edit(cx));
            window.focus(&self.input.focus_handle(cx), cx);
            cx.notify();
            return;
        }
        // Esc leaves focus mode first; the composer/search are not even
        // visible while focusing.
        if self.focus.is_some() {
            self.stop_focus(cx);
        } else if self.sidebar.read(cx).is_search_focused(window, cx) {
            let sidebar = self.sidebar.clone();
            sidebar.update(cx, |sidebar, cx| sidebar.clear_search(window, cx));
            self.query.clear();
            window.focus(&self.input.focus_handle(cx), cx);
            cx.notify();
        } else {
            self.input
                .update(cx, |input, cx| input.clear(window, cx));
            cx.notify();
        }
    }

    fn on_focus_composer(
        &mut self,
        _: &FocusComposer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.input.focus_handle(cx), cx);
    }

    fn on_focus_search(&mut self, _: &FocusSearch, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_open = true;
        let sidebar = self.sidebar.clone();
        sidebar.update(cx, |sidebar, cx| sidebar.focus_search(window, cx));
        cx.notify();
    }

    fn on_toggle_sidebar(&mut self, _: &ToggleSidebar, _: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_open = !self.sidebar_open;
        cx.notify();
    }

    fn on_new_project(&mut self, _: &NewProject, _: &mut Window, cx: &mut Context<Self>) {
        self.create_project(cx);
    }

    /// Creates a project with the next default name and opens it. Shared by
    /// the keyboard action above and the sidebar's "New project" row (which
    /// reaches it through the parent entity handle).
    pub(crate) fn create_project(&mut self, cx: &mut Context<Self>) {
        let name = self.store.next_project_name();
        let id = self.store.add_project(&name);
        self.scope = Scope::Project(id);
        self.persist(cx);
    }

    /// Applies an inline rename coming from the task list.
    pub(crate) fn rename_task(&mut self, id: TaskId, title: &str, cx: &mut Context<Self>) {
        if self.store.rename_task(id, title) {
            self.persist(cx);
        }
    }

    /// Applies an inline rename coming from the sidebar.
    pub(crate) fn rename_project(&mut self, id: ProjectId, name: &str, cx: &mut Context<Self>) {
        if self.store.rename_project(id, name) {
            self.persist(cx);
        }
    }

    fn on_undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        self.undo_last(window, cx);
    }

    fn on_view_inbox(&mut self, _: &ViewInbox, window: &mut Window, cx: &mut Context<Self>) {
        self.set_scope(Scope::View(View::Inbox), window, cx);
    }

    fn on_view_today(&mut self, _: &ViewToday, window: &mut Window, cx: &mut Context<Self>) {
        self.set_scope(Scope::View(View::Today), window, cx);
    }

    fn on_view_upcoming(&mut self, _: &ViewUpcoming, window: &mut Window, cx: &mut Context<Self>) {
        self.set_scope(Scope::View(View::Upcoming), window, cx);
    }

    fn on_view_done(&mut self, _: &ViewDone, window: &mut Window, cx: &mut Context<Self>) {
        self.set_scope(Scope::View(View::Done), window, cx);
    }

    fn on_cycle_sort(&mut self, _: &CycleSort, _: &mut Window, cx: &mut Context<Self>) {
        self.sort = self.sort.next();
        cx.notify();
    }

    // -- mutation handlers -------------------------------------------------

    pub(crate) fn toggle(&mut self, id: TaskId, _: &mut Window, cx: &mut Context<Self>) {
        self.store.toggle(id);
        self.persist(cx);
    }

    pub(crate) fn delete(&mut self, id: TaskId, _: &mut Window, cx: &mut Context<Self>) {
        self.undo = self.store.remove(id);
        self.persist(cx);
    }

    pub(crate) fn cycle_priority(&mut self, id: TaskId, _: &mut Window, cx: &mut Context<Self>) {
        self.store.cycle_priority(id);
        self.persist(cx);
    }

    pub(crate) fn cycle_recurrence(&mut self, id: TaskId, _: &mut Window, cx: &mut Context<Self>) {
        self.store.cycle_recurrence(id);
        self.persist(cx);
    }

    pub(crate) fn remove_project(
        &mut self,
        id: ProjectId,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.store.remove_project(id);
        if self.scope == Scope::Project(id) {
            self.scope = Scope::View(View::Inbox);
        }
        self.persist(cx);
    }

    pub(crate) fn set_scope(&mut self, scope: Scope, _: &mut Window, cx: &mut Context<Self>) {
        if self.scope != scope {
            self.scope = scope;
            cx.notify();
        }
    }

    pub(crate) fn undo_last(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(task) = self.undo.take() {
            self.store.restore(task);
            self.persist(cx);
        }
    }

    // -- focus mode --------------------------------------------------------

    /// Starts a focus session on an open task and spawns its tick loop.
    /// The loop wakes every 100 ms — but only while a session is running,
    /// so the idle-CPU rule in `docs/PERFORMANCE.md` is untouched the rest
    /// of the time. It stops itself when the session ends, is replaced, or
    /// finishes (the finished state needs no further ticks).
    pub(crate) fn start_focus(&mut self, id: TaskId, cx: &mut Context<Self>) {
        let Some(task) = self.store.task(id) else {
            return;
        };
        if task.done {
            return;
        }
        let title = task.title.clone();

        self.focus_seq += 1;
        let seq = self.focus_seq;
        self.focus = Some(FocusSession {
            id: seq,
            task_id: id,
            title,
            started_at: Instant::now(),
            elapsed_before_pause: Duration::ZERO,
            paused: false,
            finished: false,
        });
        cx.notify();

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let keep_going = this
                    .update(cx, |nimbus, cx| {
                        let Some(session) = nimbus.focus.as_mut() else {
                            return false;
                        };
                        if session.id != seq {
                            return false;
                        }
                        if !session.paused
                            && !session.finished
                            && session.elapsed(Instant::now()) >= FOCUS_DURATION
                        {
                            session.finished = true;
                        }
                        cx.notify();
                        !session.finished
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    pub(crate) fn toggle_focus_pause(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.focus.as_mut() else {
            return;
        };
        if session.finished {
            return;
        }
        if session.paused {
            session.started_at = Instant::now();
            session.paused = false;
        } else {
            session.elapsed_before_pause = session.elapsed(Instant::now());
            session.paused = true;
        }
        cx.notify();
    }

    /// Ends the session without touching the task. The tick loop notices
    /// the missing session on its next wake (≤100 ms) and exits.
    pub(crate) fn stop_focus(&mut self, cx: &mut Context<Self>) {
        if self.focus.take().is_some() {
            cx.notify();
        }
    }

    /// Marks the focused task done and leaves focus mode. Goes through
    /// `toggle`, so a recurring task also spawns its next occurrence.
    pub(crate) fn complete_focused(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(session) = self.focus.take() {
            self.toggle(session.task_id, window, cx);
        }
    }

    /// Restarts the clock on the same task (the "Again" button).
    pub(crate) fn restart_focus(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = &self.focus {
            let id = session.task_id;
            self.start_focus(id, cx);
        }
    }

    // -- chrome ------------------------------------------------------------

    fn render_titlebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;

        // Caption glyphs re-tint with hover (tracked in `window_hover`):
        // bright on the raised surface for min/max, white on the deep-red
        // surface for close. Muted grey on the old light-red danger surface
        // measured ~1.1:1 — effectively invisible.
        let minimize_color = if self.window_hover == Some("minimize") {
            theme.text
        } else {
            theme.text_muted
        };
        let maximize_color = if self.window_hover == Some("maximize") {
            theme.text
        } else {
            theme.text_muted
        };
        let close_color: gpui::Hsla = if self.window_hover == Some("close") {
            gpui::rgb(0xFFFFFF).into()
        } else {
            theme.text_muted
        };

        // The title bar is the top rim of the window, so it carries the
        // brightest edge in the interface: the light source is directly above.
        glass_pane(theme, theme.ribbon)
            .flex()
            .items_center()
            .justify_between()
            .h(px(theme::TITLEBAR_HEIGHT))
            .pl(px(14.0))
            .border_color(theme.glass_edge)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .gap_2()
                    .h_full()
                    // The whole strip is a native Windows drag handle: Windows
                    // itself owns the move and maximise gestures, so snapping
                    // works exactly as it does for any other window.
                    .window_control_area(WindowControlArea::Drag)
                    .on_mouse_down(
                        MouseButton::Left,
                        |event: &MouseDownEvent, window: &mut Window, _: &mut App| {
                            if event.click_count >= 2 {
                                window.zoom_window();
                            }
                        },
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.text_muted)
                            .child("Nimbus"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(self.window_button(
                        "minimize",
                        WindowControlArea::Min,
                        icons::minimize(minimize_color, 12.0),
                        cx,
                        cx.listener(|_, _: &ClickEvent, window: &mut Window, _: &mut Context<Self>| {
                            window.minimize_window();
                        }),
                    ))
                    .child(self.window_button(
                        "maximize",
                        WindowControlArea::Max,
                        icons::maximize(maximize_color, 12.0),
                        cx,
                        cx.listener(|_, _: &ClickEvent, window: &mut Window, _: &mut Context<Self>| {
                            window.zoom_window();
                        }),
                    ))
                    .child(self.window_button(
                        "close",
                        WindowControlArea::Close,
                        icons::close(close_color, 12.0),
                        cx,
                        cx.listener(|_, _: &ClickEvent, window: &mut Window, _: &mut Context<Self>| {
                            window.remove_window();
                        }),
                    )),
            )
    }

    /// A window control button. The `window_control_area` call registers the
    /// button's rectangle with Windows so the OS routes the click itself and
    /// draws the pressed state.
    fn window_button(
        &self,
        id: &'static str,
        area: WindowControlArea,
        icon: gpui::Svg,
        cx: &mut Context<Self>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        let theme = self.theme;
        let is_close = id == "close";

        // Native-sized caption buttons (46×40, flush to the top-right
        // corner) so the hit target matches Windows' own. The glyph colour
        // is baked into `icon` by `icons::*` and cannot follow a hover style
        // on this wrapper, so hover is tracked in `window_hover` and the
        // caller re-tints the glyph per state; the surface change (deep red
        // for close, raised for the others) comes from `.hover()`.

        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .w(px(46.0))
            .h(px(40.0))
            .window_control_area(area)
            .cursor_pointer()
            .hover(move |style| style.bg(if is_close { theme.danger_deep } else { theme.raised }))
            .active(|style| style.opacity(0.8))
            .on_hover(cx.listener(move |this, hovered: &bool, _: &mut Window, cx: &mut Context<Self>| {
                let next = if *hovered {
                    Some(id)
                } else if this.window_hover == Some(id) {
                    None
                } else {
                    this.window_hover
                };
                if next != this.window_hover {
                    this.window_hover = next;
                    cx.notify();
                }
            }))
            .on_click(on_click)
            .child(icon)
    }

    /// The name of whatever the main pane is showing.
    pub(crate) fn scope_title(&self) -> String {
        match self.scope {
            Scope::View(view) => view.label().to_string(),
            Scope::Project(id) => self
                .store
                .project(id)
                .map(|project| project.name.clone())
                .unwrap_or_else(|| "Project".to_string()),
        }
    }
}

impl Render for Nimbus {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;

        let viewport = window.bounds().size;

        // Refresh the cached grain document only when the viewport size
        // actually changed. During a spring animation this render runs at
        // display rate (60 fps and up); formatting the `feTurbulence`
        // document again for each of those frames would be pure churn.
        let grain_width = viewport.width.as_f32().max(1.0);
        let grain_height = viewport.height.as_f32().max(1.0);
        let grain_key = (grain_width.round() as u32, grain_height.round() as u32);
        if self.grain_size != grain_key {
            self.grain_document = grain_document(grain_width, grain_height).into();
            self.grain_size = grain_key;
        }

        // The window itself is the outermost pane of glass: a rim light along
        // the top and a broad sheen falling across the upper half, which is
        // what makes it read as a lens over the desktop rather than a dark
        // rectangle sitting on it.
        sheen_pane(theme, theme.canvas, viewport.width.as_f32(), viewport.height.as_f32())
            .flex()
            .flex_col()
            .size_full()
            .font_family(theme::ui_font())
            .text_color(theme.text)
            .on_action(cx.listener(Self::on_submit))
            .on_action(cx.listener(Self::on_clear))
            .on_action(cx.listener(Self::on_focus_composer))
            .on_action(cx.listener(Self::on_focus_search))
            .on_action(cx.listener(Self::on_toggle_sidebar))
            .on_action(cx.listener(Self::on_new_project))
            .on_action(cx.listener(Self::on_undo))
            .on_action(cx.listener(Self::on_cycle_sort))
            .on_action(cx.listener(Self::on_view_inbox))
            .on_action(cx.listener(Self::on_view_today))
            .on_action(cx.listener(Self::on_view_upcoming))
            .on_action(cx.listener(Self::on_view_done))
            .child(self.render_titlebar(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.sidebar.clone())
                    .child(content::render(self, &self.list, window, cx)),
            )
            // Last child, so it paints over the whole interface. It carries no
            // listeners, so it creates no hitbox and cannot intercept a click.
            .child(grain_overlay(viewport, self.grain_document.clone()))
    }
}
