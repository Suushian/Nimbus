//! The application window: layout, interaction and motion.
//!
//! [`Nimbus`] is the root view. It owns the [`Store`], the current [`Scope`],
//! the sort order, the search query and the two [`TextField`] entities, and
//! composes the interface from the `sidebar` and `content` modules.
//!
//! Nothing here mutates state during `render`; all changes happen in event
//! handlers, which then call `cx.notify()`.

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

/// Which interactive element the pointer is currently over. Hover is tracked in
/// the view rather than in each row so that a single spring can drive every
/// highlight, which is what makes the whole surface feel like one material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HoverId {
    Row(TaskId),
    Project(ProjectId),
    NewProject,
}

pub struct Nimbus {
    pub(crate) store: Store,
    pub(crate) scope: Scope,
    pub(crate) sort: Sort,
    pub(crate) query: String,
    pub(crate) sidebar_open: bool,
    pub(crate) theme: Theme,
    pub(crate) input: gpui::Entity<TextField>,
    pub(crate) search: gpui::Entity<TextField>,
    pub(crate) hover: Option<HoverId>,
    /// The last task deleted, kept so `Undo` can put it back.
    pub(crate) undo: Option<Task>,
    /// Cached film-grain SVG document, keyed by `grain_size`. Rebuilt only
    /// when the window is resized — see `components::grain_document` for why
    /// rebuilding it every frame is wasteful during 60 fps animations.
    pub(crate) grain_document: std::sync::Arc<str>,
    pub(crate) grain_size: (u32, u32),
}

impl Nimbus {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(TextField::new);
        let search = cx.new(TextField::search);
        window.focus(&input.focus_handle(cx), cx);

        let this = Self {
            store: Store::load(),
            scope: Scope::View(View::Today),
            sort: Sort::Manual,
            query: String::new(),
            sidebar_open: true,
            theme: Theme::dark(),
            input,
            search,
            hover: None,
            undo: None,
            grain_document: std::sync::Arc::from(""),
            grain_size: (0, 0),
        };

        // The search field owns its text; mirror it into the view so the list
        // can filter as the user types.
        cx.observe(&this.search, |this, search, cx| {
            let text = search.read(cx).content().to_string();
            if text != this.query {
                this.query = text;
            }
            cx.notify();
        })
        .detach();

        this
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
        // Only the composer submits; Enter inside the search box is ignored.
        if self.input.read(cx).is_focused(window) {
            self.submit(window, cx);
        }
    }

    fn on_clear(&mut self, _: &ClearInput, window: &mut Window, cx: &mut Context<Self>) {
        if self.search.read(cx).is_focused(window) {
            self.search
                .update(cx, |search, cx| search.clear(window, cx));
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
        window.focus(&self.search.focus_handle(cx), cx);
        cx.notify();
    }

    fn on_toggle_sidebar(&mut self, _: &ToggleSidebar, _: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_open = !self.sidebar_open;
        cx.notify();
    }

    fn on_new_project(&mut self, _: &NewProject, _: &mut Window, cx: &mut Context<Self>) {
        let name = self.store.next_project_name();
        let id = self.store.add_project(&name);
        self.scope = Scope::Project(id);
        self.persist(cx);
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

    /// Records which element the pointer is over, so every highlight can spring
    /// towards a single shared source of truth.
    pub(crate) fn set_hover(&mut self, target: HoverId, hovered: bool, cx: &mut Context<Self>) {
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

    // -- chrome ------------------------------------------------------------

    fn render_titlebar(&self, radius: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;

        // The title bar is a floating glass pill like every other pane. It is
        // the top rim of the window, so it carries the brightest edge in the
        // interface: the light source is directly above. `radius` is the
        // shared pane radius, or 0 when maximised.
        glass_pane(theme, theme.ribbon)
            .flex()
            .items_center()
            .justify_between()
            .h(px(theme::TITLEBAR_HEIGHT))
            .pl(px(14.0))
            .pr(px(6.0))
            .rounded(px(radius))
            .overflow_hidden()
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
                    .gap_0p5()
                    .child(self.window_button(
                        "minimize",
                        WindowControlArea::Min,
                        icons::minimize(theme.text_muted, 12.0),
                        cx.listener(|_, _: &ClickEvent, window: &mut Window, _: &mut Context<Self>| {
                            window.minimize_window();
                        }),
                    ))
                    .child(self.window_button(
                        "maximize",
                        WindowControlArea::Max,
                        icons::maximize(theme.text_muted, 12.0),
                        cx.listener(|_, _: &ClickEvent, window: &mut Window, _: &mut Context<Self>| {
                            window.zoom_window();
                        }),
                    ))
                    .child(self.window_button(
                        "close",
                        WindowControlArea::Close,
                        icons::close(theme.text_muted, 12.0),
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
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        let theme = self.theme;
        let is_close = id == "close";

        // The glyph colour is baked into `icon` by `icons::*`. Text colour does
        // not inherit down to an `svg` element, so styling this wrapper's hover
        // state could never tint the child glyph — the hover feedback comes
        // from the button surface instead.

        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .size(px(30.0))
            .rounded_md()
            .window_control_area(area)
            .cursor_pointer()
            .hover(move |style| style.bg(if is_close { theme.danger } else { theme.raised }))
            .active(|style| style.opacity(0.8))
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

        // Liquid Glass layout: the chrome is a set of floating glass panes —
        // title bar, ribbon, sidebar, main pane — hovering over the backdrop
        // material with a uniform inset and channel between them, each with
        // the same large corner radius. Maximised, the inset and radius
        // collapse to zero so the panes meet the screen edges flush, like any
        // native maximised window, instead of floating in a frame with no
        // desktop behind it.
        let (inset, radius) = if window.is_maximized() {
            (0.0, 0.0)
        } else {
            (theme::WINDOW_INSET, theme::RADIUS_GLASS)
        };

        // The window itself is the outermost pane of glass: a rim light along
        // the top and a broad sheen falling across the upper half, which is
        // what makes it read as a lens over the desktop rather than a dark
        // rectangle sitting on it. The floating panes inside it do the rest.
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
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(inset))
                    .p(px(inset))
                    .child(self.render_titlebar(radius, cx))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h_0()
                            .gap(px(inset))
                            .child(sidebar::render_ribbon(self, radius, cx))
                            .child(sidebar::render_sidebar(self, window, cx, radius))
                            .child(
                                // The main pane as the largest piece of glass:
                                // one rounded, rim-lit card that the composer,
                                // list and status bar all live inside.
                                glass_pane(theme, theme.panel)
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .rounded(px(radius))
                                    .overflow_hidden()
                                    .child(content::render(self, window, cx)),
                            ),
                    ),
            )
            // Last child, so it paints over the whole interface. It carries no
            // listeners, so it creates no hitbox and cannot intercept a click.
            .child(grain_overlay(viewport, self.grain_document.clone()))
    }
}
