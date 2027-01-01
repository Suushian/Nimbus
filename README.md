<div align="center">

<img src="assets/icon-preview.png" alt="Nimbus icon" width="96" />

# Nimbus

**Your day, beautifully organized.**

A minimal, modern daily task tracker for Windows — written in Rust with
[GPUI](https://github.com/zed-industries/gpui), Zed's GPU-accelerated UI
framework. Native, fast, private: no account, no Electron, no clutter.
Just you and your day.

[![Build](https://github.com/Suushian/Test-App/actions/workflows/build.yml/badge.svg)](https://github.com/Suushian/Test-App/actions/workflows/build.yml)
[![Latest release](https://img.shields.io/github/v/release/Suushian/Test-App)](https://github.com/Suushian/Test-App/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Suushian/Test-App/total)](https://github.com/Suushian/Test-App/releases)
[![License: MIT](https://img.shields.io/github/license/Suushian/Test-App)](LICENSE)
![Windows](https://img.shields.io/badge/Windows-10%20%2F%2011-38BDF8?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-1.85%2B-DEA584?style=flat-square)

</div>

<p align="center">
  <img src="docs/screenshots/dark-inbox.png" alt="Nimbus — Inbox view in the dark theme" width="920" />
</p>

<p align="center"><sub>Inbox in the dark theme · Sky accent · Shamsi calendar · progress ring at 25%</sub></p>

---

## Download

### Recommended — the Nimbus installer

**[⬇ Nimbus-Setup-1.0.0.exe](https://github.com/Suushian/Test-App/releases/latest/download/Nimbus-Setup-1.0.0.exe)**

The installer is Nimbus's own — a small GPUI binary that looks exactly like
the app, not a generic wizard. You choose the install folder, it creates
Start Menu shortcuts (desktop shortcut optional), and it registers itself
in Windows Settings for a clean uninstall. It installs per-user, so no
administrator rights are needed.

### Portable

**[⬇ nimbus.exe](https://github.com/Suushian/Test-App/releases/latest/download/nimbus.exe)**

No installation at all — just run it. Both builds share the same data file,
so you can move between them freely.

> **Your data is yours.** Tasks and settings live in
> `%APPDATA%\Nimbus\tasks.json`. Uninstalling removes the program files and
> shortcuts, but deliberately keeps your data — reinstall anytime and
> everything is right where you left it.
>
> ⚠️ The binaries are not code-signed, so SmartScreen may show a warning on
> first run (*More info → Run anyway*).

Every release is also available on the
[Releases page](https://github.com/Suushian/Test-App/releases/latest), and
every push publishes a build under **Actions → latest run → Artifacts →
`nimbus-windows-x64`**.

---

## Screenshots

<table>
<tr>
<td width="55%" valign="top">
<img src="docs/screenshots/light-inbox.png" alt="Nimbus — light theme" width="100%" />
<p align="center"><sub><b>Light theme</b> — near-opaque light surfaces, identical layout</sub></p>
</td>
<td width="45%" valign="top">
<img src="docs/screenshots/accent-presets.png" alt="Six accent presets" width="100%" />
<p align="center"><sub><b>Six accent presets</b> — Sky · Indigo · Violet · Rose · Amber · Emerald</sub></p>
<p align="center"><sub>The settings panel (Ctrl+,) also switches Dark/Light, the default calendar (Shamsi/Gregorian), focus-session length, the film-grain overlay and start-with-Windows — applied and saved instantly.</sub></p>
</td>
</tr>
</table>

---

## Features

### Views & projects

- **Inbox / Today / Upcoming / Done** — switch with <kbd>Ctrl</kbd>+<kbd>1</kbd>–<kbd>4</kbd> or the icon ribbon; the indicator slides between them on a spring.
- **Projects** with a colour swatch and live count. Create with <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>N</kbd>, rename by double-clicking, delete by hovering — deleting a project returns its tasks to the Inbox instead of destroying them.

### Dates, done right

- **Due dates** shown as urgency-tinted badges: red when overdue, sky today, amber within three days, grey beyond. A task added in **Today** is due today; in **Upcoming**, tomorrow.
- **Shamsi (Jalali) calendar by default** — toggle to Gregorian in the status bar. Storage is always Gregorian epoch days, so the toggle is pure display and your data never changes format.
- **Recurring tasks** — cycle **off → Daily → Weekly → Monthly** from any row's repeat button. Completing one keeps the finished instance in Done and spawns the next occurrence in the future.
- **Focus mode** — start a 15/25/50-minute session on any open task: a large timer ring, pause/resume, complete or stop. <kbd>Esc</kbd> steps out. The timer only wakes while a session runs.

### Editing & organization

- **Keyboard navigation** — <kbd>↑</kbd>/<kbd>↓</kbd> moves a cursor through
  the task list (hovering or clicking syncs it), <kbd>Enter</kbd> renames the
  selected task, <kbd>Ctrl</kbd>+<kbd>Enter</kbd> completes it and
  <kbd>Delete</kbd> deletes it — no mouse needed. Icon-only buttons carry
  tooltips, so every control explains itself on hover.
- **Inline rename** — double-click any task or project name. <kbd>Enter</kbd> or clicking away saves, <kbd>Esc</kbd> cancels.
- **Search** — <kbd>Ctrl</kbd>+<kbd>K</kbd> filters the current view live.
- **Sorting** — Manual, Priority or Due date (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd>); completed tasks always sink to the bottom.
- **Undo** — a deleted task waits for <kbd>Ctrl</kbd>+<kbd>Z</kbd>.
- **Collapsible sidebar** — <kbd>Ctrl</kbd>+<kbd>B</kbd>, animated on a spring.

### First-run setup & languages

- **Welcome flow** — the first launch walks you through language, theme, accent colour and calendar in a few spring-animated steps, applies every choice live, and finishes with a recap (plus a friendly link to star the project on GitHub). Skip it any time; replay it from Settings → Welcome setup.
- **English & فارسی** — the whole interface, including calendar names, switches language instantly from onboarding or Settings.

### Settings & themes

The gear button or <kbd>Ctrl</kbd>+<kbd>,</kbd> opens a panel that springs in
over the app. Everything applies — and saves — immediately:

| Setting | Options |
| --- | --- |
| Language | English · فارسی |
| Theme | Dark · Light |
| Accent | Sky · Indigo · Violet · Rose · Amber · Emerald |
| Default calendar | Shamsi · Gregorian |
| Focus session | 15 · 25 · 50 minutes |
| Film grain | On · Off |
| Start with Windows | On · Off |
| Welcome setup | Replay the first-run flow |

### Private by design

- **Local-first storage** — everything is one JSON file
  (`%APPDATA%\Nimbus\tasks.json`), written on every change. Close the app at
  any moment; nothing is ever unsaved. No account, no sync, no telemetry.
- **Zero idle cost** — once animations settle, the app asks for no frames:
  idle CPU sits at ≈ 0%. Springs, not timers.
- **Day boundaries at local midnight**, not UTC.

---

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| <kbd>Enter</kbd> | Add the task in the composer · rename the selected task when not typing |
| <kbd>Esc</kbd> | Close settings · cancel a rename · clear the focused field · leave focus mode |
| <kbd>Ctrl</kbd>, | Open settings |
| <kbd>Ctrl</kbd>+<kbd>N</kbd> | Focus the composer |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | Focus search |
| <kbd>Ctrl</kbd>+<kbd>B</kbd> | Toggle the sidebar |
| <kbd>Ctrl</kbd>+<kbd>1</kbd>–<kbd>4</kbd> | Inbox / Today / Upcoming / Done |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>N</kbd> | New project |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> | Cycle sort order |
| <kbd>↑</kbd> / <kbd>↓</kbd> | Move the task cursor |
| <kbd>Ctrl</kbd>+<kbd>Enter</kbd> | Complete / uncomplete the selected task |
| <kbd>Delete</kbd> | Delete the selected task (not while typing) |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> | Undo / redo text while typing · undo the last task delete elsewhere |

Inside any text field the usual editing keys work: arrows,
<kbd>Shift</kbd>+arrows to select, <kbd>Ctrl</kbd>+<kbd>A</kbd>/<kbd>C</kbd>/<kbd>V</kbd>/<kbd>X</kbd>,
<kbd>Home</kbd>/<kbd>End</kbd> — including the same glyph pop-in and gliding
caret the whole app uses. Word-wise editing works too:
<kbd>Ctrl</kbd>+arrows jump by word, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+arrows
select by word, <kbd>Ctrl</kbd>+<kbd>Backspace</kbd>/<kbd>Delete</kbd> removes
a word, and double-clicking selects the word under the pointer.

---

## Design & engineering

Nimbus borrows the layered chrome of Obsidian and Notion — icon ribbon,
navigation sidebar, document-style main pane — then lets light do the
talking: thin glass films over a real Windows backdrop material (Mica on
Windows 11, acrylic blur before), rim light along the top edge of every
pane, a dimmer bounce along the bottom, and a generated film-grain overlay.
Motion is spring-based (stiffness/damping tuned just under critical), so
every animation is interruptible and settles without bounce, sampled on a
60 fps budget regardless of your display's refresh rate.

The interesting parts, in short:

- **Glass that stays glass** — translucent fills are kept deliberately thin
  (14–46%); stacking opaque layers converges on grey plastic. Mica supplies
  the blur, the edges are the app's job.
- **Icons are masks** — every glyph is an inline SVG whose alpha channel
  GPUI tints; stroke weight scales optically with render size.
- **Canvas, not documents, for animation** — the progress ring paints vector
  strokes directly, so a springing frame never re-rasterises anything.
- **Child views with snapshots** — hover and search re-render only their own
  region, not the whole window.
- **Its own installer** — `nimbus-setup` reuses the app's theme, icons and
  text field; the portable exe travels gzip-compressed inside it.

Deep dives live in [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) and the
measured budgets in [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md).

---

## Project layout

```text
src/
├── main.rs            # bootstrap, key bindings, window creation
├── bin/
│   └── nimbus-setup.rs  # the custom GPUI installer / uninstaller
├── theme.rs           # palette, springs, typefaces, layout metrics
├── win32.rs           # local date, build number, Mica check
├── model.rs           # Task, Project, View, Store, date maths, settings
├── jalali.rs          # Shamsi (Jalali) calendar conversion
├── icons.rs           # inline SVG icon set, optically scaled strokes
├── text_field.rs      # text input with spring caret + glyph pop-in
├── components.rs      # progress ring, checkbox, badges, pills, grain
├── sidebar.rs         # icon ribbon and navigation sidebar
├── content.rs         # header, composer, task list, status bar
├── settings.rs        # settings panel (theme, accent, focus, autostart)
└── ui.rs              # root view: state, actions, window chrome

assets/                # nimbus.ico (7 sizes), icon-preview.png, nimbus.rc
build.rs               # embeds the icon into the .exe
script/make_icon.py    # regenerates assets/nimbus.ico
docs/                  # ARCHITECTURE.md · PERFORMANCE.md · screenshots/
```

---

## Building

Requirements: **Rust 1.85+** (edition 2024) and an MSVC toolchain — GPUI
compiles DirectWrite and D3D11 backends.

```bash
cargo run --release    # run the app
cargo build --release  # target/release/nimbus.exe (+ nimbus-setup.exe)
```

GPUI is pinned to the official `v0.3.0` tag of
[`zed-industries/gpui`](https://github.com/zed-industries/gpui), hence the
git dependency in `Cargo.toml`. CI (`windows-latest`) checks, tests and
builds with `--locked`, then assembles `Nimbus-Setup-<version>.exe` by
appending the gzip-compressed portable exe (with a trailer) to the setup
binary — the same artefact the Releases page ships.

---

<div align="center">

**Nimbus** — your day, beautifully organized.

Built with Rust + GPUI · Released under the [MIT License](LICENSE) · [Architecture](docs/ARCHITECTURE.md) · [Performance](docs/PERFORMANCE.md)

</div>
