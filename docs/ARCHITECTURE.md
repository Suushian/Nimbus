# Architecture

Nimbus is a single-window GPUI application. This document explains how the
modules fit together, why the state lives where it does, and the few places
where the design makes a deliberate trade-off.

---

## Module map

```
main.rs
  │  creates the App, binds keys, opens the one window
  ▼
ui.rs  (Nimbus — the root view and the only owner of state)
  ├── sidebar.rs   SidebarView: ribbon + navigation panel + search field
  └── content.rs   header + composer + status bar, and ListView: the task list
        │
        ├── components.rs   stateless widgets (ring, checkbox, badges, pills)
        └── text_field.rs   the only custom Element in the app
              │
              ├── model.rs    Task / Project / View / Scope / Sort / Store
              ├── jalali.rs   Jalaali (Persian) calendar conversion for display
              ├── theme.rs    palette, springs, metrics
              ├── icons.rs    inline SVG glyphs (monochrome masks)
              └── win32.rs    local date, build number, Mica capability check
```

Dependencies point downward only. `components`, `icons`, `theme` and `model`
know nothing about `Nimbus`; `sidebar` and `content` know about `Nimbus` but
not about each other.

---

## State ownership

There is exactly one source of truth: the `Nimbus` struct.

```rust
pub struct Nimbus {
    store: Store,              // tasks + projects, persisted to disk
    scope: Scope,              // which view or project is showing
    sort: Sort,                // list ordering
    query: String,             // search text, mirrored from the search field
    sidebar_open: bool,
    theme: Theme,
    input: Entity<TextField>,     // composer
    sidebar: Entity<SidebarView>, // ribbon + sidebar (owns the search field)
    list: Entity<ListView>,       // task list (owns row hover)
    undo: Option<Task>,           // last deleted task
    grain_document: Arc<str>,  // cached grain SVG, keyed by grain_size
    grain_size: (u32, u32),
}
```

The render functions in `sidebar` and `content` are still mostly free
functions returning `impl IntoElement`, but since the Phase 2 performance
work (`docs/PERFORMANCE.md`) they compose two **child views** instead of one
root render: `sidebar::SidebarView` (ribbon + sidebar, owns the search
`TextField` and the project hover) and `content::ListView` (the task list,
owns row hover). Each child holds an `Entity<Nimbus>` handle, takes an owned
snapshot of the parent state it needs on every render (`SidebarSnapshot` /
`ListSnapshot` — visible tasks, projects with counts, query), and forwards
mutations back through `parent.update(...)`. There is still no per-row
entity: rows remain pure functions of the snapshot, so no row can hold stale
state — but a hover now notifies only the region view that owns it, instead
of re-rendering the whole window at 60 fps for a background fade.

The header, composer, status bar and title bar stay in the root view: they
change only when shared state changes, which is exactly when a root
re-render is required anyway.

### Why hover lives in the region view

Each region view tracks hover in one local field (`ListView::hover:
Option<TaskId>`, `SidebarView::hover: Option<SidebarHover>`), reported
through `on_hover` listeners bound to that view's context. Every highlight
then springs towards a value derived from that one field:

```rust
.with_spring(
    ("row-bg", id),
    SpringAnimation::new(theme::SPRING_SMOOTH).with_epsilon(theme::SPRING_EPSILON)
        .to(AnimationPhase(if hovered { 1.0 } else { 0.0 })),
    move |el, phase| el.bg(theme.panel_hi.opacity(phase.0.clamp(0.0, 1.0))),
)
```

Because the spring is keyed by element id and targets a scalar, moving the
pointer from one row to another produces two independent, correctly-timed
fades rather than one hard cut. It also means the delete button can ask
"am I actually hovered?" before acting, which is what stops a click on a
faded-out button from deleting anything.

---

## The text field

GPUI ships no text input widget, so `text_field.rs` builds one from two pieces:

- **`TextField`** implements `EntityInputHandler`. This is the platform
  boundary: Windows delivers keystrokes, IME composition and clipboard
  operations here, expressed as UTF-16 ranges.
- **`TextElement`** is a custom `gpui::Element`. It shapes the line with
  `text_system().shape_line`, paints the selection quad and the caret, and
  registers itself with the window via `window.handle_input`.

The two are connected by an `Entity<TextField>`: the element reads the entity
to paint, and the entity calls `cx.notify()` when the platform changes the
text.

Two instances exist — the composer (15px) and the search box (13px) — and
`TextField::new` / `TextField::search` differ only in placeholder and type
metrics. Everything else is shared.

The search field lives in `SidebarView`, which mirrors its content into the
root view's `query` through `cx.observe`, because the field notifies its own
entity, not the views:

```rust
cx.observe(&this.search, |this, search, cx| {
    let text = search.read(cx).content().to_string();
    if this.parent.read(cx).query != text {
        this.parent.update(cx, |nimbus, cx| {
            nimbus.query = text;
            cx.notify();
        });
    }
}).detach();
```

Typing is animated in the same module (all three fields — composer,
search, rename editors — share it). A freshly inserted run pops in: it
starts 3px raised and faded and its spring settles it in ~150ms, painted
as before/inserted/after segments in `TextElement::prepaint` (the full
line is still shaped for hit-testing). The caret glides to its target on
a pixel-space spring instead of jumping. Both springs are advanced
analytically (`SpringConfig::step`) in `paint` and request animation
frames only while moving, so the field is fully idle the moment they
settle — and `reduce_motion` snaps both instantly. IME composition text
is exempt: it is already on screen while composing, so only committed
insertions pop.

---

Word-wise motion and deletion (Ctrl/Alt+arrows, Ctrl+Backspace/Delete),
double-click word selection, and a bounded undo/redo history complete the
editor: snapshots are taken before each edit in `replace_text_in_range`,
with a contiguous typing burst grouped into a single step. Ctrl+Z inside a
field is therefore text undo (bound in the field's `TextField` key
context); elsewhere it remains the app-level task-delete undo
(`Nimbus::on_undo` guards on any field being focused). The task list has a
keyboard cursor (`ListView::cursor`) that hover/click also move, with
↑/↓ navigation, Enter-to-rename and Delete handled in the root view and
scroll-into-view via the list's `ScrollHandle`.

## Motion model

Two mechanisms, chosen by whether the animation is interruptible.

| Mechanism | Use | Why |
| --- | --- | --- |
| `with_spring(id, SpringAnimation, animator)` | Hover, selection, progress, sidebar width | Target-driven and interruptible. Changing the target mid-flight retargets the existing spring instead of restarting it. |
| `with_animation(id, Animation, animator)` | Row entrance | Plays once on mount. Nothing to interrupt. |

Springs are configured with damping just under critical, so they settle
without overshoot. `SPRING_SNAPPY` (320/30) for small controls,
`SPRING_SMOOTH` (180/24) for anything travelling a distance, `SPRING_SOFT`
(130/21) reserved for large decorative moves.

### Frame rate: the 60 fps budget

`theme::ANIMATION_FPS` (60.0) is the app's frame budget. What that means
differs by mechanism, because GPUI schedules them differently:

- **Springs** have no fps knob. `SpringAnimationElement` calls
  `window.request_animation_frame()` until settled, and on Windows that is
  serviced by a vsync thread waiting on the DWM compositor clock. The spring
  itself steps *analytically* from the elapsed time since the last frame
  (`SpringConfig::step`), so the trajectory is frame-rate independent: on a
  120 Hz panel the same motion is simply sampled twice as often.
- **Timed animations** (`Animation::with_max_fps`) schedule the next render
  1/60 s ahead by timer instead of asking for the next vsync. Row entrances
  use this: on a 144 Hz display a 420 ms fade would otherwise re-render the
  whole window 60 extra times for no visible gain. On a 60 Hz panel the cap
  and the vsync cadence coincide.

Capping the cadence is only half of it; the other half is making a frame
cheap enough to land inside 16.7 ms. Two per-frame costs were removed in
0.4.0: the progress ring no longer re-parses/re-rasterises an SVG per frame
(see below), and the grain document is cached in `Nimbus` instead of being
reformatted on every render.

`AnimationElement` and `SpringAnimationElement` do **not** implement `Styled`,
so an animator can only style the element it wraps. Where two animations are
needed on one visual element — the ribbon indicator slides *and* fades — the
springs are nested across a wrapper rather than chained.

---

## Window chrome

The native title bar is hidden (`appears_transparent: true`) and replaced with
a 42px strip. Two things make it behave like a real Windows window rather than
a painted imitation:

1. **The drag region is a sibling of the buttons, not their parent.** GPUI's
   Windows backend hit-tests `window_control_hitboxes` in paint order and
   returns the first match, so a parent drag area would swallow clicks on its
   children. Keeping them as siblings means each rectangle wins on its own.
2. **Buttons register `WindowControlArea`.** `Min`, `Max` and `Close` are
   handed to Windows, which draws the pressed state and routes the click.
   Aero Snap, shake-to-minimise and the taskbar thumbnail all work because
   Windows thinks it owns the gesture.

`window.start_window_move()` looks like the obvious API but is a no-op on
Windows in GPUI v0.3.0 — the platform never overrides the empty default. The
hitbox route is the only one that actually works there.

---

## Persistence

`%APPDATA%\Nimbus\tasks.json` (or `$XDG_CONFIG_HOME` / `~/.config` off
Windows):

```json
{
  "version": 2,
  "tasks": [
    {
      "id": 1,
      "title": "Review the quarterly roadmap",
      "done": false,
      "priority": "high",
      "project": 1,
      "due": 20468,
      "created_at": 1767180000,
      "completed_at": null
    }
  ],
  "projects": [
    { "id": 1, "name": "Work", "color": 3718648, "created_at": 1767180000 }
  ],
  "next_task_id": 8,
  "next_project_id": 3
}
```

`due` is whole days since the Unix epoch, so comparisons never depend on the
time of day. `version` gates loading: a file from an older schema is ignored
and reseeded rather than partially parsed into something wrong.

Every mutation calls `Store::save()` synchronously. The file is small, the
write is cheap, and the alternative — a debounce timer — introduces a window
where closing the app loses work.

### Day boundaries

`today()` asks Windows for the local calendar date via `GetLocalTime` and
converts it with Hinnant's `days_from_civil`. This avoids pulling in a
timezone crate for one function call, and means the date rolls over at the
user's midnight rather than UTC's. Off Windows it falls back to UTC.

### Two calendars, one storage

Due dates are stored as Gregorian epoch days and always will be — the file
format never changes for a display preference. `model::DateFormat`
(`Jalali` by default, `Gregorian` otherwise) is persisted in the store file
with a serde default, so files written before the setting existed load as
Jalali. The status bar toggle flips it.

Conversion lives in `jalali.rs`: the Borkowski algorithm (the one behind
`jalaali-js`), exact for Jalaali years −61…3177, clamped instead of panicking
outside that range. `DueDate::label_fmt` and `date_label_fmt` format badges
and the header in the chosen calendar. The calendar is Shamsi but the
labels are English (transliterated month names — `10 Dey 1405`, `Thursday,
10 Dey 1405`); digits stay Latin. The conversion is covered by unit tests
that run in CI
(`cargo test`) — anchors for known Nowruz dates plus a full 1900–2100
round-trip.

### Recurring tasks

`Task.recurrence` (`Daily` / `Weekly` / `Monthly`, serde-defaulted to `None`
for old files) is cycled by the row's repeat button:
`off → Daily → Weekly → Monthly → off`. Completing a recurring task in
`Store::toggle` keeps the finished instance (it still counts for "completed
today" and shows in Done) and appends the next occurrence — a clone with a
fresh id, `done = false`, and the due date advanced one period at a time
until it is in the future, so completing an overdue recurring task late
respawns it in the future rather than instantly overdue. Un-completing a
task never removes a spawned occurrence. Monthly advancement clamps the day
to the target month's length (Jan 31 → Feb 28/29).

### Focus mode

The crosshair button on an open row starts a 25-minute focus session
(`ui::FocusSession` on the root view). While a session runs, the main pane
is replaced by `content::focus_view` — a large `timer_ring` with the
remaining clock, the task title, and Pause/Resume, Complete and Stop
controls (Esc also stops). The session is deliberately not persisted.

The one timer in the app lives here: `Nimbus::start_focus` spawns a GPUI
task that wakes every 100 ms, updates the session (flipping it to
*finished* at zero), and notifies. It captures the session id and stops
itself when the session ends, is replaced, or finishes — so outside a
session nothing wakes, and the idle-CPU rule in `docs/PERFORMANCE.md` still
holds. The ring springs towards the tick fraction, which smooths the
100 ms steps into continuous motion. Completing from focus mode goes
through the normal `toggle` path, so recurring tasks spawn their next
occurrence as usual.

### Renaming

Double-clicking a task title (in the list) or a project name (in the
sidebar) opens an inline editor in place: a `TextField` seeded with the
current name and fully selected, shown as an accent-tinted pill that fades
in over `theme::DURATION_FAST`. Enter commits (trimmed; empty reverts),
Esc cancels, and clicking anywhere outside the editor commits it too —
via capture-phase `on_mouse_down_out` on the editor pill, so the click
that ends the edit still lands on its target. A render-time backstop
commits an editor that lost focus without a click (e.g. Cmd+K stealing
focus to search). The editor state lives in the owning child view
(`ListView` / `SidebarView`); applying the new name goes through the
parent (`Store::rename_task` / `rename_project` in `model.rs`).

One deliberate quirk: a *single* click on a task title no longer toggles
the task. The title swallows its clicks (`stop_propagation`) so the first
click of a double-click cannot complete the task — for a recurring task
that would also spawn the next occurrence before the editor even opens.
The checkbox and the row padding around the title still toggle. Project
names keep the old behaviour (first click selects, second opens the
editor) since selecting is harmless there. Enter/Esc routing in the root
view keys off `editor_is_focused`, so a stale unfocused editor never
hijacks the composer or focus-mode shortcuts.

### Settings and themes

Preferences live in `model::Settings` inside the same JSON file as the
tasks (serde-defaulted, so older files load with the historical defaults:
dark theme, sky accent, 25-minute sessions, grain on).
`theme::Theme::new(mode, accent)` builds the palette. The dark theme is
the original translucent-over-Mica stack; the light theme uses near-opaque
light surfaces whose text colours were audited to ≥4.5:1 against every
surface they render on. Accent presets carry two colours — a bright
`base` for fills in both themes, and a 700-level `shade` used as
`accent_text` for text and small icons in the light theme (the bright
base measures only ~2:1 on white). Text fields keep their colours in
state, so a theme change is pushed into live fields with
`TextField::set_colors` (composer, search, open rename editors).

The panel (`src/settings.rs`; gear button in the status bar or Ctrl+,)
renders as a root-view overlay while `settings_open`: a backdrop fade plus
a card rise/fade on `SPRING_SMOOTH` springs, reversed by a
generation-guarded timer in `Nimbus::close_settings` so the close motion
always plays before unmount. The controls are spring-built to match —
segmented controls slide an accent pill (its `left` is driven by the
spring phase), switches spring their knob and track colour, accent
swatches pop a ring and check in. Autostart writes the HKCU `Run` key via
`reg.exe` (no registry crate); the preference is only persisted when the
write succeeds. The focus-session length is snapshotted into
`FocusSession` at start, so changing it mid-session applies to the next
session.

---

## Filtering pipeline

`Store::visible(scope, sort, query)` is the single place the list is decided:

1. **Scope** — `View::contains` for the built-in views, or a project id match.
2. **Query** — case-insensitive substring on the title.
3. **Sort** — completed tasks sink first, then the chosen key.

Keeping this in one function means the header's counts, the sidebar's counts
and the list itself can never disagree about what belongs where.


---

## How the window is drawn

### The backdrop is not ours

On Windows 11 build 22621 and later the window asks for the Mica Alt material
through `WindowBackgroundAppearance::MicaAltBackdrop`, which GPUI's Windows
backend maps onto `DWMWA_SYSTEMBACKDROP_TYPE`. The compositing happens in DWM,
behind the app; nothing in this codebase ever sees the blurred desktop image.
That is why the effect stays correct when the window moves over other content,
and why the app cannot blur or sample what is behind it.

Older systems get `Blurred` (acrylic). If neither is available the window is
black, and the palette's alphas are chosen so the interface still resolves into
a legible hierarchy in that case.

Because every fill the app paints sits *on top* of the material, each
translucent layer darkens the desktop image again. Stacking five 50%-opaque
surfaces converges on flat grey — the backdrop is still there, but invisible,
and the result looks like tinted plastic. The panes are therefore thin
(14–46%), and depth is carried by light: a rim light along the top edge of each
pane, a dimmer cool bounce along the bottom, a sheen swept across the upper
window, and a shadow lifting each pane off the surface beneath it.

`components::glass_pane` is that treatment. It is applied to the window, the
title bar, the ribbon, the sidebar and the status bar.

Two details are worth knowing because they are not obvious:

- A `paint_quad` takes **one** border colour for all four edges, so the bottom
  bounce cannot be a border. It is an inset `BoxShadow` with a 1px offset and a
  2px blur instead, which produces the same one-pixel line.
- GPUI's `linear_gradient` paints a solid colour from its first stop, so a real
  gradient is not available. The sheen is five stacked bands with hand-tuned
  weights, which is indistinguishable at the opacities involved.

### Icons are masks, not pictures

GPUI rasterises an SVG with resvg and keeps **only its alpha channel**
(`render_alpha_mask` in `svg_renderer.rs`), discarding the RGB, then tints the
result with the element's own `text_color`. So:

- the `stroke` colour in the document is irrelevant — only its alpha shapes the
  glyph;
- **`text_color` does not inherit.** A computed style is built from
  `Style::default()`, not from the parent, and `Svg::paint` returns early when
  there is no colour. Styling a wrapping `div` cannot reach an icon inside it;
  the glyph is simply never drawn.

`icons::icon` applies the caller's colour for exactly this reason.

Stroke weight is optically sized (`icons::stroke_for`): the rendered
weight grows with the glyph (floored at 1.25px, capped at 2.75px) instead
of holding every size at one constant 2.1px. A constant weight reads well
at 44px empty-state sizes but closes up the counters of an 11px glyph —
the sliders knob's hole, an arrowhead's notch — into blobs (the status-bar
settings icon was the worst offender). The glyphs that stayed busy at
small sizes were also redrawn: bigger sliders knobs with wider track
breaks, a corner-up-left undo arrow instead of the full circular ↩, a
crosshair with a smaller ring and longer ticks, and calendar tabs given
more air above the body.

Interface text lives in one table (`src/strings.rs`): a `Strings` per
`Language` (English, Persian) with every chrome string, the enum labels
and the Gregorian/Jalali weekday and month name tables. `Nimbus::strings()`
resolves the current table from the persisted preference; the child views
carry it in their snapshots, and persistent text fields get their
placeholder re-pointed in `apply_language`. Calendar *conversion* stays
in `jalali.rs`; only the names are language tables. Persian rendering
leans on DirectWrite (shaping + bidi) on Windows. Model enum `label()`
methods remain the canonical English wording — the table delegates to
them rather than duplicating.

The first-run onboarding flow (`src/onboarding.rs`) replaces the main
pane while the persisted `onboarded` flag is false. It is a thin driver
over the settings setters — language, theme, accent and calendar all
apply live through the same paths and persistence as the settings panel,
so the window re-themes under the card as the user picks — with Enter
advancing and Esc stepping back via the root action handlers (the root
pane tracks an onboarding focus handle so keys land while no text field
is mounted). Setup debt is tracked per major version
(`Settings::onboarded_major` vs the binary's major): the flow shows
once per major release — so a major upgrade can offer new preferences
pre-selected from the user's current settings — and never on point
releases; store files predating the flag read as "never" through the
struct-level serde default. Settings → "Welcome setup" resets the
stamp to replay the flow.

One consequence: a hover style on a wrapper can never re-tint a glyph
inside it. The window-control buttons therefore track hover in
`Nimbus::window_hover` and rebuild their glyphs in the hover colour — white
on the deep-red `danger_deep` surface for close (the old pairing, muted grey
on light-red `danger`, measured ~1.1:1). The palette as a whole is held to
WCAG AA on the surfaces each token carries small text on (measured over a
black backdrop, the worst case for the translucent fills); `text_faint` was
raised from `#5D6775` (2.9–3.6:1) to `#75808E` (≥4.5:1 everywhere it is
used) for the same reason.

The progress ring is the exception that proves the rule. It used to be two
SVG documents (track + arc, one tint each) as siblings in the ring's
container — but a GPUI `div` lays children out in a **column**, so the arc
landed one ring-height below the track and the header showed two offset
rings. It also missed the sprite cache every frame, because the arc's
`stroke-dashoffset` changes per frame, so GPUI re-rasterised it at 60 fps
throughout the spring. The ring now paints both strokes from one centre with
a `canvas` element and `window.paint_path` — track and arc coincide by
construction, and a frame of ring costs two vector strokes, no documents.

### Grain is generated, not loaded

`components::grain_overlay` builds an SVG containing an `feTurbulence` filter
and rasterises it through the same resvg path. The noise is therefore genuine
per-pixel detail at the window's own resolution rather than a small bitmap
scaled up, and resvg caches the rasterisation, so it costs nothing after the
first frame. The overlay carries no listeners, so it creates no hitbox and
cannot intercept a click.

The document itself is built by `components::grain_document` and cached in
`Nimbus` keyed by the rounded viewport size; `render` rebuilds it only on
resize. Formatting it per frame would be wasted work — during a spring the
tree is rebuilt at display rate — because GPUI's sprite cache is keyed on
the document hash plus painted size, both unchanged between resizes.

### Distribution: portable exe and the Nimbus installer

Releases attach both the portable `nimbus.exe` and `Nimbus-Setup-<version>.exe`.
The installer is not a third-party wizard: it is a second binary in this
package (`src/bin/nimbus-setup.rs`) built with GPUI and reusing the app's
own `theme`, `icons` and `text_field` modules via `#[path]`, so setup looks
exactly like the product. Its first page is the install folder — an
editable path (default `%LOCALAPPDATA%\Programs\Nimbus`) plus a Browse
button backed by GPUI's native folder prompt — followed by an animated
install page and a finish page with a launch toggle. Installing is
per-user (no elevation): the payload is extracted to the chosen folder,
Start Menu (and optionally desktop) shortcuts are created through a
temporary PowerShell `WScript.Shell` script, and the uninstall entry is
written to `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Nimbus`
with `reg.exe` — the same shell-out the autostart toggle already uses.

The payload travels inside the setup binary itself: CI gzip-compresses
`nimbus.exe` and appends it to `nimbus-setup.exe` followed by an 8-byte
little-endian length and a `NIMBSET1` magic trailer, which the setup reads
back out of its own file (no embedding bookkeeping at compile time). A
copy of the setup lands in the install folder as `uninstall.exe`; run
with `--uninstall` it removes the program files, shortcuts and registry
entry, then schedules its own deletion through a detached shell. User
data is deliberately outside the install directory
(`%APPDATA%\Nimbus\tasks.json`), so uninstalling keeps tasks and
settings, and reinstalling anywhere finds them again.
