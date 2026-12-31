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
  ├── sidebar.rs   ribbon + navigation panel
  └── content.rs   header + composer + task list + status bar
        │
        ├── components.rs   stateless widgets (ring, checkbox, badges, pills)
        └── text_field.rs   the only custom Element in the app
              │
              ├── model.rs    Task / Project / View / Scope / Sort / Store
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
    input: Entity<TextField>,  // composer
    search: Entity<TextField>, // sidebar search
    hover: Option<HoverId>,    // what the pointer is over
    undo: Option<Task>,        // last deleted task
    grain_document: Arc<str>,  // cached grain SVG, keyed by grain_size
    grain_size: (u32, u32),
}
```

`sidebar` and `content` are **free functions**, not views. They take
`&Nimbus` plus a `&mut Context<Nimbus>` and return `impl IntoElement`. This is
the key structural decision: there is no per-row entity, so there is no
lifecycle to manage, no message passing, and no risk of a row holding stale
state. Every row is a pure function of the current `Nimbus`.

The cost is that a hover anywhere re-renders the whole window. For a task list
of a few hundred rows that is free; it would not scale to ten thousand, and
that is the trade-off being made.

### Why hover lives in the view

Each interactive element reports hover through `on_hover` into a single
`hover: Option<HoverId>` field. Every highlight then springs towards a value
derived from that one field:

```rust
.with_spring(
    format!("row-bg-{id}"),
    SpringAnimation::new(theme::SPRING_SMOOTH)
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

`Nimbus` mirrors the search field's content into `query` through
`cx.observe`, because the field notifies its own entity, not the view:

```rust
cx.observe(&this.search, |this, search, cx| {
    let text = search.read(cx).content().to_string();
    if text != this.query { this.query = text; }
    cx.notify();
}).detach();
```

---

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
(14–46%), and depth is carried by light: a rim light around every edge of each
pane, a specular highlight just inside the top, a dimmer cool bounce just
inside the bottom, a sheen swept across the upper window, and a shadow lifting
each pane off the surface beneath it.

`components::glass_pane` is that treatment. It is applied to the window, the
title bar, the ribbon, the sidebar and the main pane.

Since 0.4.0 those panes **float**. `ui.rs` insets the whole layout by
`theme::WINDOW_INSET` (12 px) and separates the panes with the same gap, so
the backdrop shows through the channels between the title-bar pill, the
ribbon capsule, the sidebar card and the main card — the Liquid Glass card
look, where the gaps are what sell the blur. Every pane shares
`theme::RADIUS_GLASS` (24 px), passed down as a plain `radius: f32` argument.
When the window is maximised (`window.is_maximized()`), the inset and radius
collapse to 0 and the panes meet the screen edges flush.

Two details are worth knowing because they are not obvious:

- A `paint_quad` takes **one** border colour for all four edges, so the top
  specular and the bottom bounce cannot be borders. They are inset
  `BoxShadow`s: offset **+1 px** (down) is clipped to the inside of the box
  and shows along the interior **top** edge; offset **−1 px** shows along the
  interior **bottom**. (An earlier version used +1 px for both the rim and
  what it called the bottom bounce — the "bounce" was in fact a second top
  line.) With a tight blur each produces a soft one-pixel line.
- GPUI's `linear_gradient` paints a solid colour from its first stop, so a real
  gradient is not available. The sheen is twelve stacked bands with a computed
  quadratic falloff; twelve narrow steps stay below the threshold where the
  eye picks out banding, which five wide hand-tuned bands did not.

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
