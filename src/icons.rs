//! Inline SVG icon set.
//!
//! GPUI has no icon font, so every glyph is drawn from a small SVG document.
//!
//! # How GPUI draws these
//!
//! This matters, because it is not what SVG normally does. GPUI rasterises the
//! document with resvg and then keeps **only the alpha channel**
//! (`render_alpha_mask` in `svg_renderer.rs`), discarding the RGB entirely. The
//! resulting monochrome mask is tinted with the element's own `text_color`.
//!
//! Two consequences, both of which are easy to get wrong:
//!
//! 1. The `stroke` colour inside the document is irrelevant — only its alpha
//!    shapes the glyph. So the documents here use a flat opaque stroke and the
//!    real colour is applied through `.text_color()`.
//! 2. `Svg::paint` bails out entirely when `style.text.color` is `None`, and an
//!    element's computed style is *not* inherited from its ancestors
//!    (`compute_style_internal` starts from `Style::default()`). Setting
//!    `.text_color()` on a parent `div` therefore does **not** reach an icon
//!    inside it. Every glyph must set its own, which is what [`icon`] does.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

use gpui::{Hsla, Svg, Styled, px};

/// The stroke colour baked into every document.
///
/// Only the alpha of this survives rasterisation, so a flat opaque black is
/// used: the mask is solid, and [`icon`] applies the real colour via
/// `text_color`.
const MASK_STROKE: &str = "#000000";

/// Rendered stroke weight in device pixels for a glyph of `size` px.
///
/// Optical sizing, not a constant: a fixed 2.1px stroke that reads well at
/// 44px closes up the counters of an 11px glyph (a knob's hole, an
/// arrowhead's notch) into blobs, while a fixed viewBox width vanishes at
/// small sizes. So the target grows with the glyph — floored at 1.25px so
/// the smallest status-bar icons stay present, capped at 2.75px so large
/// empty-state glyphs stay drawn rather than outlined in bold.
fn stroke_for(size: f32) -> f32 {
    let target_px = (size * 0.09).clamp(1.25, 2.75);
    (24.0 * target_px / size).clamp(1.2, 4.2)
}

/// The SVG document for a glyph body at a given stroke weight, cached.
///
/// `icon` runs on every render for every glyph on screen (~30 icons × 60
/// frames during an animation), and building the same document string each
/// time is pure allocation churn: the document depends only on the glyph
/// body and the stroke weight, of which there are a handful of distinct
/// values in practice. The cache is keyed by `(body, stroke in hundredths)`
/// — the same precision the document formats the stroke to — and bounded by
/// construction (~20 glyphs × a few sizes). A poisoned lock simply falls
/// back to building the document uncached.
fn icon_document(body: &'static str, stroke: f32) -> Arc<str> {
    static CACHE: OnceLock<Mutex<HashMap<(&'static str, u32), Arc<str>>>> = OnceLock::new();
    let key = (body, (stroke * 100.0).round() as u32);
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));

    if let Ok(map) = cache.lock() {
        if let Some(document) = map.get(&key) {
            return document.clone();
        }
    }

    let document: Arc<str> = format!(
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24""#,
            r#" fill="none" stroke="{stroke_color}" stroke-width="{stroke:.2}""#,
            r#" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"#,
        ),
        stroke_color = MASK_STROKE,
        stroke = stroke,
        body = body,
    )
    .into();

    if let Ok(mut map) = cache.lock() {
        map.insert(key, document.clone());
    }
    document
}

fn icon(body: &'static str, color: impl Into<Hsla>, size: f32) -> Svg {
    let color = color.into();
    let stroke = stroke_for(size);
    let document = icon_document(body, stroke);
    gpui::svg()
        .data(document.as_bytes())
        .size(px(size))
        // Required: without a text colour the element paints nothing at all.
        .text_color(color)
}

// -- navigation -----------------------------------------------------------

/// Inbox tray — the "everything" view.
pub fn inbox(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(
        concat!(
            r#"<path d="M22 12h-6l-2 3h-4l-2-3H2"/>"#,
            r#"<path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6"/>"#,
            r#"<path d="m3.45 5.11A2 2 0 0 1 5.24 4h13.52a2 2 0 0 1 1.79 1.11L22 12"/>"#,
        ),
        color,
        size,
    )
}

/// Sun — the "today" view.
pub fn sun(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(
        concat!(
            r#"<circle cx="12" cy="12" r="4"/>"#,
            r#"<path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41"#,
            r#"M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/>"#,
        ),
        color,
        size,
    )
}

/// Calendar — the "upcoming" view.
pub fn calendar(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(
        concat!(
            r#"<rect x="3" y="6" width="18" height="15" rx="3"/>"#,
            r#"<path d="M8 3v5M16 3v5M3 11h18"/>"#,
        ),
        color,
        size,
    )
}

/// Check inside a circle — the "done" view.
pub fn check_circle(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(
        concat!(
            r#"<path d="M22 11.08V12a10 10 0 1 1-5.93-9.14"/>"#,
            r#"<path d="M22 4 12 14.01l-3-3"/>"#,
        ),
        color,
        size,
    )
}

/// Magnifier — search.
pub fn search(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(
        r#"<circle cx="11" cy="11" r="7"/><path d="m21 21-4.35-4.35"/>"#,
        color,
        size,
    )
}

/// Panel with a divider — toggle the sidebar.
pub fn sidebar(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(
        concat!(
            r#"<rect x="3" y="4" width="18" height="16" rx="2"/>"#,
            r#"<path d="M9 4v16"/>"#,
        ),
        color,
        size,
    )
}

/// Two-way arrow — cycle the sort order.
pub fn sort(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(
        r#"<path d="M7 5v14M7 19l-3-3M7 19l3-3M17 19V5M17 5l-3 3M17 5l3 3"/>"#,
        color,
        size,
    )
}

// -- task actions ---------------------------------------------------------

/// Checkmark — completion, also used as the app mark.
pub fn check(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(r#"<path d="M20 6 9 17l-5-5"/>"#, color, size)
}

/// Plus — add.
pub fn plus(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(r#"<path d="M12 5v14M5 12h14"/>"#, color, size)
}

/// Bin — delete.
pub fn trash(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(
        concat!(
            r#"<path d="M3 6h18"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>"#,
            r#"<path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/>"#,
            r#"<path d="M10 11v6M14 11v6"/>"#,
        ),
        color,
        size,
    )
}

/// Cross — dismiss and close.
pub fn close(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(r#"<path d="M18 6 6 18M6 6l12 12"/>"#, color, size)
}

/// Curved arrow — undo.
pub fn undo(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(
        concat!(
            r#"<path d="M9 14l-5-5 5-5"/>"#,
            r#"<path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5 5.5 5.5 0 0 1-5.5 5.5H10"/>"#,
        ),
        color,
        size,
    )
}

/// Chevron pointing down — expand and collapse.
pub fn chevron_down(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(r#"<path d="m6 9 6 6 6-6"/>"#, color, size)
}

/// Chevron pointing right — drill in.
pub fn chevron_right(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(r#"<path d="m9 18 6-6-6-6"/>"#, color, size)
}

/// Horizontal ellipsis — overflow menu.
pub fn more(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(
        concat!(
            r#"<circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/>"#,
            r#"<circle cx="5" cy="12" r="1"/>"#,
        ),
        color,
        size,
    )
}

/// Clock — due dates.
pub fn clock(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(
        r#"<circle cx="12" cy="12" r="9"/><path d="M12 8v4l2.5 1.5"/>"#,
        color,
        size,
    )
}

/// Folder — projects.
pub fn folder(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(
        r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>"#,
        color,
        size,
    )
}

/// Flag — priority.
pub fn flag(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(
        concat!(
            r#"<path d="M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1z"/>"#,
            r#"<path d="M4 22v-7"/>"#,
        ),
        color,
        size,
    )
}

/// Two chasing arrows — recurrence.
pub fn repeat(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(
        concat!(
            r#"<path d="M17 1l4 4-4 4"/><path d="M3 11V9a4 4 0 0 1 4-4h14"/>"#,
            r#"<path d="M7 23l-4-4 4-4"/><path d="M21 13v2a4 4 0 0 1-4 4H3"/>"#,
        ),
        color,
        size,
    )
}

/// Crosshair — focus mode.
pub fn crosshair(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(
        r#"<circle cx="12" cy="12" r="7"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3"/>"#,
        color,
        size,
    )
}

/// Triangle — play / resume.
pub fn play(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(r#"<path d="M7 4l13 8-13 8z"/>"#, color, size)
}

/// Two bars — pause.
pub fn pause(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(r#"<path d="M9 5v14M15 5v14"/>"#, color, size)
}

/// Four-point sparkle — decorative accent.
pub fn sparkle(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(
        r#"<path d="M12 3l1.9 5.8L20 11l-6.1 2.2L12 19l-1.9-5.8L4 11l6.1-2.2z"/>"#,
        color,
        size,
    )
}

// -- window chrome --------------------------------------------------------

/// Five-point star — the GitHub star call-to-action in onboarding.
pub fn star(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(
        r#"<path d="M12 2l3.09 6.26L22 9.27l-5 4.87 1.18 6.88L12 17.77l-6.18 3.25L7 14.14 2 9.27l6.91-1.01L12 2z"/>"#,
        color,
        size,
    )
}

/// Horizontal bar — minimise.
pub fn minimize(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(r#"<path d="M5 12h14"/>"#, color, size)
}

/// Rounded square — maximise and restore.
pub fn maximize(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(r#"<rect x="5" y="5" width="14" height="14" rx="2"/>"#, color, size)
}

/// Sliders — settings / preferences. Three tracks with a knob each; the
/// lines break around the knobs the way Lucide's sliders icon draws them.
pub fn sliders(color: impl Into<Hsla>, size: f32) -> Svg {
    icon(
        concat!(
            r#"<path d="M3 6h8.4M18.6 6H21M3 12h2.4M12.6 12H21M3 18h5.4M15.6 18H21"/>"#,
            r#"<circle cx="15" cy="6" r="2.9"/><circle cx="9" cy="12" r="2.9"/><circle cx="12" cy="18" r="2.9"/>"#,
        ),
        color,
        size,
    )
}
