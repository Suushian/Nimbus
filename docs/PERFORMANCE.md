# Performance

Nimbus's pitch is a Rust edge: small binary, fast start, negligible idle cost.
This document holds the **budgets**, the **measured baseline**, and the rules
for changing either — performance work without numbers is just churn, so
every optimisation lands with a before/after entry in the results log.

---

## Budgets

| Metric | Budget | Why |
| --- | --- | --- |
| `nimbus.exe` (release, stripped) | **≤ 11,000,000 bytes** (warn) | The whole reason to choose this stack over a web shell; CI records the exact size every run and warns past this. |
| Warm startup to first frame | **< 250 ms** | Click-to-window feel; measure with `script/measure.ps1`. |
| Idle CPU (5 s, no input) | **≈ 0 %** | The app must not burn battery sitting still: no timers, springs stop asking for frames once settled. |
| Working set after idle | **< 120 MB** | GPUI + D3D11 + font caches set the floor; a todo app must stay far under a browser tab. |
| Animation frame cost | **< 16.7 ms** end-to-end | The 60 fps budget (`theme::ANIMATION_FPS`): a frame that misses its vsync slot halves the perceived rate. |

## How to measure (Windows)

```powershell
# After `cargo build --release`, from the repo root:
powershell -ExecutionPolicy Bypass -File script\measure.ps1
# …or point it at a downloaded release binary:
powershell -ExecutionPolicy Bypass -File script\measure.ps1 -ExePath C:\path\to\nimbus.exe
```

The script reports exe size, three warm-start trials (process start → window
responding), idle working set, and CPU time consumed during 5 idle seconds.
Frame-time analysis is *not* in the script: use the GPUI profiler / Windows
Performance Recorder on a development machine when a specific animation
feels heavy.

CI measures what it can on the runner — exe size and dependency count land
in `build-info.txt` (artifact) and the run summary on every build.

## Baseline (before the performance phases, commit `60c9493`)

| Metric | Value | Source |
| --- | --- | --- |
| `nimbus.exe` | 10,051,072 bytes | v0.4.0 release asset (same code paths; the 0.4.1 window revert is style-only) |
| CI artifact (zipped exe) | 4,283,319 bytes | Actions run 53027245464 |
| Cargo packages resolved | 597 | CI build log (issue #1 history) |
| Rust source | 3,948 lines | `wc -l src/*.rs` |
| Startup / idle RAM / idle CPU | not yet measured | Run `script/measure.ps1` on a Windows machine; record here |

## Known costs (ranked, from code audit)

1. **Whole-window re-render per frame.** Any hover/state change rebuilds the
   entire element tree, and every animation frame repaints everything —
   including the fullscreen grain sprite. This is the dominant frame cost
   and the reason the view tree was split in Phase 2 (below).
2. **Icon documents rebuilt per render.** `icons::icon` ran `format!` for
   every glyph on every frame (plus GPUI hashing the bytes to key its
   sprite cache). Fixed in Phase 1 with a document cache.
3. **Fullscreen grain blend.** The `feTurbulence` raster is cached, but the
   sprite is blended fullscreen every frame. Accepted: it is one GPU quad;
   the Phase 2 view split lets its paint be reused when nothing near it
   changed. (Rasterising at half resolution through GPUI's SVG path is not
   possible — the raster size follows the painted bounds.)
4. **Spring settle tails.** GPUI's default epsilon (0.001) keeps requesting
   frames for motion far below visibility. Phase 1 sets an app epsilon.
5. **Synchronous save per mutation.** Whole-store JSON write on the UI
   thread after every change. At todo-list scale (KBs) this is negligible;
   revisit only if the store grows by orders of magnitude — correctness
   (never lose a write on close) wins over async complexity here.
6. **Per-render `format!` for animation element ids.** Replaced with tuple
   `ElementId`s in Phase 1 — no allocation to rebuild identical strings
   sixty times a second.

## Results log

| Phase | Change | exe size | Packages | Notes |
| --- | --- | --- | --- | --- |
| baseline | commit `60c9493` | 10,051,072 B (v0.4.0 asset) | 597 | See baseline table above |
| 0 | measurement tooling + CI `build-info` | — | — | `script/measure.ps1`, size recorded per CI run |
| 1 | icon cache, spring epsilon, tuple ids, `Cargo.lock`, fat LTO kept (run `53030962209`, commit `c6f7a6e`) | artifact zip 4,319,486 → 4,167,356 B (−152,130 B, −3.5%) | 598 locked | `lto = "fat"` retained after A/B against thin; check/build now `--locked` |
| 2 | child views for list + sidebar; hover and search field move out of the root; snapshots + parent forwarding (run `53033509874`, commits `c1e66fd`+`0c96346`) | artifact zip 4,175,540 B (+8,184 B vs Phase 1 — structural, not size work) | 598 locked | hover springs now re-render only their region view; root re-renders only on shared-state change. Compile fixes caught by CI: `Focusable` import, `AnyElement` returns to avoid snapshot-lifetime capture. Startup/idle numbers still need `script/measure.ps1` on a Windows machine |
| 0.4.1 | release of Phases 0–2 (tag `v0.4.1`, run `53035477067`) | **9,563,648 B** (−487,424 B / −4.8% vs the v0.4.0 asset) | 598 locked | supersedes the v0.4.0 asset, which still contains the rejected Liquid Glass window. Release job also fixed to locate `nimbus.exe` inside the artifact zip (the zip gained `build-info.txt`/`Cargo.lock` in Phase 0, which nested the exe path) |
| 0.5.0 | Persian (Jalali) dates, recurring tasks, focus mode (tag `v0.5.0`, run `53136259730`) | **9,627,136 B** (+63,488 B vs 0.4.1 — the three features) | 598 locked | Jalali conversion test-verified in CI (known anchors + full 1900–2100 round-trip) and `cargo test` now runs on every push; recurrence spawn-on-complete covered by unit tests. Focus mode is the one deliberate exception to “no timers”: a 100 ms tick loop exists only while a session runs and stops itself afterwards, so idle CPU is unchanged |
| 0.6.0 | English-labelled Shamsi calendar, inline rename, settings panel + light theme (tag `v0.6.0`, run `53152488704`) | **9,737,216 B** (+114,688 B vs 0.5.1 — the three features) | 598 locked | Settings (theme mode, 6 accent presets, focus length, grain, autostart) persist in `tasks.json` via a serde-defaulted `Settings`; light palette audited to ≥4.5:1 per surface with a darker accent shade for text. Panel/controls are spring-driven but springs only run while interacting, so idle CPU stays zero. Focus tick loop unchanged |
| 0.5.1 | Contrast fixes (tag `v0.5.1`, run `53140106910`) | **9,622,528 B** (−4,608 B vs 0.5.0) | 598 locked | Palette audited against WCAG AA over a black backdrop: title-bar close glyph was ~1.1:1 (muted grey baked into the SVG over light-red hover) — now white on deep red `danger_deep` (~4.8:1) with hover tracked in `window_hover`; caption buttons resized to native 46×40 flush-right. `text_faint` raised #5D6775 → #75808E (2.9–3.6:1 → ≥4.5:1 everywhere it carries small text). Checkbox check on accent was near-white on sky (~1.8:1) → new `on_accent` dark token (~9:1), shared with brand mark and add button. Priority “none” hollow dot strengthened to muted full-strength |
| 0.6.1 | typing pop/caret animation + Inno Setup installer (tag `v0.6.1`, run `53165117311`) | **9,742,848 B** portable (+5,632 B vs 0.6.0 — the typing animation); Setup **5,367,115 B** | 598 locked | Typing springs only run while text is inserted and the caret is moving, so idle CPU stays zero. The installer (`installer/nimbus.iss`) is per-user under `%LOCALAPPDATA%\Programs\Nimbus` (no elevation), wraps the same exe with LZMA2, and is attached next to the portable build on the release |
| 0.6.2 | custom GPUI installer replaces Inno Setup (tag `v0.6.2`, runs `53172695044`/`53173529615`) | **9,742,848 B** portable (unchanged); Setup **13,617,784 B** | 598 locked (flate2 was already transitive) | `nimbus-setup` reuses the app's theme/icons/text field, lets the user pick the install folder (editable path + native folder prompt), extracts the gzipped payload appended to itself, and registers the HKCU uninstall entry; its `--uninstall` mode keeps `%APPDATA%\Nimbus` data. The setup is larger than the Inno build because it carries a full GPUI binary — the trade for an installer that looks like the app |

| 1.0.0 | first stable release — branded README with screenshots, docs refresh (tag `v1.0.0`) | **9,742,848 B** portable, Setup **13,617,767 B** (portable size unchanged from 0.6.2; Setup differs by 17 B of build stamp — app code is identical) | 598 locked | No code change in this release, so no budget movement; sizes re-verified against the v1.0.0 assets |
| 2.0.0 | keyboard-first UX (word editing, text undo/redo, list cursor, tooltips), icon optical sizing, checkbox-centring fix, first-run onboarding + full English/Persian UI (tag `v2.0.0`, runs `53191080725`/`53192046323`); release later overwritten in place with the onboarding gating/star-card fixes (run `53196663892`) | **9,956,864 B** portable (+214,016 B vs 1.0.0 — onboarding flow, the EN/FA strings table and calendar name tables); Setup **13,689,315 B** | 598 locked | No new dependencies and no new steady-state work: onboarding springs only run while stepping, language switches are render-only (plus two placeholder updates), and every feature keeps the idle-CPU rule. Persian rendering leans on DirectWrite shaping/bidi. Still ~1.04 MB under the 11,000,000 B portable warning budget |


## Rules

- **Measure before and after.** A change whose number doesn't move doesn't
  ship on faith; if it only helps on paper, say so in the table.
- **Budgets are warnings in CI, signals for humans.** Crossing 11 MB means
  “look at what just grew”, not an automatic revert.
- **Idle must stay idle.** Anything that adds a timer, a poll, or a
  perpetual animation frame request is a regression by definition here.
- **Correctness over cleverness.** The synchronous save and the single
  source of truth in the root view are deliberate; Phase 2 keeps both and
  only moves *rendering* state (hover) into the child views.
