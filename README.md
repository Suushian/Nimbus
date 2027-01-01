# Nimbus

[![Build](https://github.com/Suushian/Test-App/actions/workflows/build.yml/badge.svg)](https://github.com/Suushian/Test-App/actions/workflows/build.yml)
[![Latest release](https://img.shields.io/github/v/release/Suushian/Test-App)](https://github.com/Suushian/Test-App/releases/latest)

<img src="assets/icon-preview.png" alt="Nimbus" width="96" align="right" />

A minimal, modern daily task tracker for Windows, written in **Rust** with
**[GPUI](https://github.com/zed-industries/gpui)** — Zed's GPU-accelerated UI
framework.

The interface is built around the layered chrome that Obsidian and Notion use:
an icon ribbon, a navigation sidebar and a document-style main pane. Deep
neutral surfaces, an accent colour of your choosing, rounded corners and
spring-driven motion throughout. No clutter — just your day.

---

## Download

For most people, download **Nimbus-Setup-<version>.exe** from the
[Releases page](https://github.com/Suushian/Test-App/releases/latest) and run
it. The installer is Nimbus's own `nimbus-setup` binary — the same GPUI
design as the app, no generic wizard — and it is per-user (no administrator
rights needed). You choose the install folder, it creates a Start Menu
shortcut (desktop shortcut optional), and it can be removed cleanly from
Windows Settings. Prefer no installation? The portable
`nimbus.exe` is attached to the same release. Build it yourself (see
[Building](#building)).

Every push also publishes a build as a workflow artifact under
**Actions → latest run → Artifacts → `nimbus-windows-x64`**.

---

## Features

### Views

| View | Shows |
| --- | --- |
| **Inbox** | Every task, in any state |
| **Today** | Open tasks due today or overdue |
| **Upcoming** | Open tasks due after today |
| **Done** | Everything you have ticked off |

Switch with <kbd>Ctrl</kbd>+<kbd>1</kbd>–<kbd>4</kbd> or the ribbon on the left.
The ribbon indicator slides between them on a spring.

### Projects

File tasks into named projects, each with its own colour swatch and live count.
Create one with <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>N</kbd> or the **New
project** row; rename one by double-clicking its name; delete one by hovering
it and clicking the cross. Deleting a
project moves its tasks back to the inbox rather than destroying them.

### Due dates

Tasks can carry a due date, shown as a badge tinted by urgency — red when
overdue, sky-blue today, amber within three days, grey beyond. A new task
created from **Today** inherits today's date; from **Upcoming**, tomorrow's.

Dates can be shown in the **Shamsi (Jalali) calendar** — the default — with
English labels throughout (`Today`, `Tomorrow`, `10 Dey 1405`). Toggle
between **Shamsi** and **Gregorian** with the calendar button in the status
bar; the choice persists. Storage is always Gregorian epoch days, so the
toggle is display-only.

### Recurring tasks

Hover a task and click its repeat button to cycle
**off → Daily → Weekly → Monthly**. Completing a recurring task keeps the
finished instance in **Done** and spawns the next occurrence, due one period
later (if that lands in the past, it keeps advancing until it is in the
future). A small repeat glyph next to the due badge marks recurring tasks.

### Focus mode

Hover an open task and click its crosshair button to focus on it for a
session (25 minutes by default — 15 or 50 in Settings): the main pane
switches to a large timer ring with the remaining
time, and you can pause, resume, complete the task or stop. <kbd>Esc</kbd>
leaves focus mode. Sessions are not persisted across restarts. The timer
only wakes while a session runs, so idle CPU stays at zero.

### Search

<kbd>Ctrl</kbd>+<kbd>K</kbd> focuses the sidebar search box. It filters the
current view live as you type, and <kbd>Esc</kbd> clears it and returns focus
to the composer.

### Sorting

Cycle the list order with <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> or the
sort control in the status bar: **Manual**, **Priority** or **Due date**.
Completed tasks always sink to the bottom whichever order is active.

### Settings & themes

The gear button in the status bar (or <kbd>Ctrl</kbd>+<kbd>,</kbd>) opens a
settings panel that springs in over the app. Everything applies — and saves —
immediately:

- **Theme** — Dark or Light.
- **Accent** — Sky, Indigo, Violet, Rose, Amber or Emerald.
- **Default calendar** — Shamsi or Gregorian.
- **Focus session** — 15, 25 or 50 minutes.
- **Film grain** — the analog noise overlay, on or off.
- **Start with Windows** — launch Nimbus at sign-in.

Preferences are stored in the same `tasks.json` as your tasks, so they
survive restarts and old files keep loading with the original defaults.

### Everything else

- **Renaming** — double-click any task title or project name to edit it in
  place. <kbd>Enter</kbd> saves, <kbd>Esc</kbd> cancels, clicking away saves
  too. (Single-clicking a task title no longer completes it — the checkbox
  does that — so the first click of a double-click can't accidentally tick
  a task off.)

- **Persistence** — tasks, projects and counters are written to
  `%APPDATA%\Nimbus\tasks.json` on every mutation, so the app can be closed at
  any moment.
- **Undo** — deleting a task keeps it for <kbd>Ctrl</kbd>+<kbd>Z</kbd>.
- **Collapsible sidebar** — <kbd>Ctrl</kbd>+<kbd>B</kbd>, animated on a spring.
- **Local-time day boundaries** — the date rolls over at your local midnight,
  not UTC.
- **Keyboard first** — every action has a shortcut; nothing needs a mouse.

---

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| <kbd>Enter</kbd> | Add the task in the composer |
| <kbd>Esc</kbd> | Close settings; cancel a rename; clear the focused field; leave focus mode |
| <kbd>Ctrl</kbd>+<kbd>,</kbd> | Open settings |
| <kbd>Ctrl</kbd>+<kbd>N</kbd> | Focus the composer |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | Focus search |
| <kbd>Ctrl</kbd>+<kbd>B</kbd> | Toggle the sidebar |
| <kbd>Ctrl</kbd>+<kbd>1</kbd>–<kbd>4</kbd> | Inbox / Today / Upcoming / Done |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>N</kbd> | New project |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> | Cycle sort order |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> | Undo the last delete |

Inside any text field the usual editing keys work: arrows, <kbd>Shift</kbd> +
arrows to select, <kbd>Ctrl</kbd>+<kbd>A</kbd>/<kbd>C</kbd>/<kbd>V</kbd>/<kbd>X</kbd>,
<kbd>Home</kbd>/<kbd>End</kbd>.

---

## Design language

### Palette

The table lists the dark theme with the default Sky accent. The light theme
mirrors it with near-opaque light surfaces, and every accent preset swaps
the accent tokens throughout.

| Token | Value | Role |
| --- | --- | --- |
| Canvas | `#0B0D11` @ 14% | Window backdrop — deliberately thin |
| Ribbon | `#080A0E` @ 30% | Title bar and icon rail |
| Sidebar | `#101319` @ 26% | Navigation panel |
| Panel | `#161A21` @ 34% | Cards, rows, inputs |
| Panel (hover) | `#1F242D` @ 46% | Hovered rows |
| Raised | `#2A313D` @ 62% | Selection, indicators |
| Border | white @ 8% | Hairlines |
| Rim light | white @ 22% | Light catch on the top edge of every pane |
| Rim bounce | `#C9E4FF` @ 7% | The dimmer catch along the bottom edge |
| Sheen | `#EAF4FF` @ 5% | Reflection swept across the upper window |
| Shade | `#02040A` @ 45% | Lifts each pane off the surface beneath it |
| Text | `#E7EAF0` | Primary |
| Muted text | `#98A2B0` | Secondary |
| Faint text | `#75808E` | Tertiary labels — tuned to ≥ 4.5:1 on every surface |
| Accent | `#38BDF8` | Sky blue by default — one of six presets (Settings) |
| Success | `#4ADE80` | Completion, "all clear" |
| Danger | `#F87171` | Overdue, delete |
| Danger (deep) | `#DC2626` | Window close-button hover — white on it is ~4.8:1 |
| On accent | `#0A0C10` | Glyphs on the accent (a light glyph there is < 2:1) |

Depth comes from light, not from stacking. Each pane is a thin film over the
backdrop with a bright rim along its top edge and a dimmer bounce along its
bottom — the asymmetry a real sheet of glass shows when lit from above.

### Glass

The window asks Windows for a real backdrop material rather than faking one:

| Windows | Material |
| --- | --- |
| 11, build 22621+ | **Mica Alt** — the tabbed-window backdrop, tinted by your wallpaper |
| older | **Acrylic blur** — frosted glass over whatever is behind the window |

This comes from `WindowBackgroundAppearance`, which GPUI's Windows backend maps
onto `DWMWA_SYSTEMBACKDROP_TYPE`. It is the same call the framework makes
internally, so the effect is composited by DWM rather than painted by the app —
which is why it stays correct when the window moves over other content.

The material is composited *behind* the app, so every translucent fill the app
paints on top darkens the desktop image again. Stacking several 50%-opaque
surfaces converges on flat grey: the backdrop is technically still there, but
you can no longer see it, and the result reads as tinted plastic rather than
glass. This is the mistake the 0.3.0 palette made.

Panes are therefore much thinner than they look like they should be (14–46%),
and the structure is carried by light instead — a rim light, a rim bounce, a
sheen and a shadow per pane. Mica supplies the blur; the edges
are the app's job, and they are what make it read as glass.

The alphas are not pushed to zero, which is what keeps the interface legible in
the fallback case where no backdrop is available and the window is simply
black.

### Icons

There is no icon font. Every glyph is a small SVG document in `src/icons.rs`,
handed to GPUI as a monochrome mask.

That is a specific behaviour worth knowing, because it is not how SVG normally
works: GPUI rasterises the document with resvg and keeps **only its alpha
channel**, discarding the RGB, then tints the result with the element's own
`text_color`. Two consequences follow:

- The `stroke` colour inside the document is irrelevant. Only its alpha shapes
  the glyph; the real colour comes from `.text_color()`.
- **Text colour does not inherit.** A computed style starts from
  `Style::default()` rather than from the parent, and `Svg::paint` returns
  early when there is no colour at all. Setting `.text_color()` on a wrapping
  `div` therefore does *not* reach an icon inside it — the glyph is simply not
  drawn. Every icon must set its own, which `icons::icon` does for its caller.

This is why the icons in 0.3.0 and earlier were invisible rather than merely
faint: they had no colour of their own, so nothing was ever painted.

A two-colour widget *can* be one SVG-shaped drawing, but it cannot be one
SVG document: a single document carries one tint. The progress ring used to
be two overlapping SVG documents, and was broken by it — as ordinary children
of a column-flexed container they stacked vertically instead of overlapping,
so the blue arc rendered one ring-height below its track and the header
showed what looked like two progress rings. The ring is now painted directly
with a `canvas` element: one centre, track and arc as vector strokes in the
same bounds. That also removes a per-frame cost — the old arc's
`stroke-dashoffset` changed every frame, missing GPUI's sprite cache and
re-rasterising two documents per frame during the spring.

Stroke weight is scaled to the render size (`24 × 1.9 / size`, clamped) so a
12px glyph keeps the same optical weight as a 44px one. A fixed viewBox stroke
would render as a hairline at small sizes and as a blob at large ones.

### Grain

A film-grain overlay sits above everything, at 8% opacity. It is generated with
`feTurbulence` and rasterised by resvg — the same renderer GPUI uses for SVG —
so the noise is genuine per-pixel detail at the window's own resolution rather
than a small bitmap stretched until it turns to mush. `feColorMatrix` collapses
it to luminance and pins its alpha, so it modulates brightness evenly instead
of drifting into blotches.

The overlay carries no event listeners, so it creates no hitbox and cannot
intercept a click. Its SVG document is cached in the root view and rebuilt
only on resize, so a 60 fps spring doesn't reformat it every frame.

### Motion

Motion is spring-based, not duration-based, so it stays interruptible — change
the target mid-flight and the animation retargets instead of restarting.

| Spring | Stiffness / damping / mass | Used for |
| --- | --- | --- |
| `SPRING_SNAPPY` | 320 / 30 / 1 | Checkboxes, buttons |
| `SPRING_SMOOTH` | 180 / 24 / 1 | Highlights, indicator, sidebar width |
| `SPRING_SOFT` | 130 / 21 / 1 | Large travelling values |

Damping sits just under critical, so motion settles without a visible bounce.
New rows enter on a 420 ms ease-out-quint.

Animations run on a **60 fps frame budget** (`theme::ANIMATION_FPS`). GPUI's
Windows backend drives frames from the DWM compositor clock, and springs step
analytically from elapsed time, so a spring's trajectory is identical at 60,
120 or 144 Hz — it just gets sampled more often. Duration-based animations are
capped with `with_max_fps(60.0)` so a 420 ms fade on a high-refresh display
schedules a sample every 16.7 ms instead of re-rendering the whole window as
fast as the panel allows. The other half of smoothness is keeping each frame
cheap: the progress ring paints vector strokes instead of re-rasterising SVG
per frame, and the grain document is cached across frames.

---

## Project layout

```
src/
├── main.rs         # bootstrap, key bindings, window creation
├── theme.rs        # palette, springs, typefaces, layout metrics
├── win32.rs        # three Win32 calls: local date, build number, Mica check
├── model.rs        # Task, Project, View, Scope, Sort, Store, date maths
├── icons.rs        # inline SVG icon set, stroke scaled to render size
├── text_field.rs   # text input: EntityInputHandler + custom painting element
├── components.rs   # progress ring, checkbox, badges, pills, empty states
├── sidebar.rs      # icon ribbon and navigation sidebar
├── content.rs      # header, composer, task list, status bar
└── ui.rs           # root view: state, actions, window chrome

assets/
├── nimbus.ico      # application icon (7 sizes)
├── icon-preview.png
└── nimbus.rc       # Windows resource script

build.rs            # embeds the icon into the .exe
script/make_icon.py # regenerates assets/nimbus.ico
docs/               # architecture notes
```

See [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) for how the pieces fit
together.

---

## Building

Requirements: **Rust 1.85+** (edition 2024) and an MSVC build toolchain — GPUI
compiles DirectWrite and D3D11 backends.

```bash
cargo run --release
```

GPUI is pulled from the official `v0.3.0` tag of
[`zed-industries/gpui`](https://github.com/zed-industries/gpui), which is why
`Cargo.toml` uses a git dependency.

```bash
cargo build --release
# target/release/nimbus.exe
```

The same build also produces `nimbus-setup.exe`, the app's own installer.
CI appends the portable exe to it (gzip-compressed, with a trailer the
setup binary reads back) to form `Nimbus-Setup-<version>.exe`; the setup
binary shows the install wizard, extracts the app into the folder you
pick, and registers itself as the uninstaller.

---

## Continuous integration

`.github/workflows/build.yml` runs on `windows-latest`:

1. `cargo check --locked --all-targets` and `cargo test --locked`
2. `cargo build --release --locked`
3. assembles `Nimbus-Setup-<version>.exe` (setup binary + app payload)
4. uploads `nimbus.exe` and the installer as the `nimbus-windows-x64` artifact

The cargo registry and target directory are cached between runs. If
`cargo check` fails, the compiler output is mirrored into a comment on the
`CI build log` issue, written to the run summary, and uploaded as the
`cargo-check-log` artifact — three independent ways to read it, because the
Actions log archive is not always downloadable.

---

## Known limitations

- Tasks cannot be reordered by hand; `Manual` sort means creation order.
- There is no per-task note or description field.
- Recurring tasks support fixed Daily/Weekly/Monthly periods only.
- Focus sessions are not persisted.
- The window is not resizable below 900×600.

## License

MIT
