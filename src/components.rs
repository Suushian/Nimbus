//! Small, self-contained visual building blocks.
//!
//! Everything here is a pure function of its inputs: no entity state, no event
//! handlers. Motion is expressed with GPUI springs so the widgets animate
//! themselves towards whatever value they are handed — the caller only has to
//! change the target.

use gpui::{
    AnimationExt as _, AnimationPhase, FontWeight, LineCap, PathBuilder, PathStyle,
    SpringAnimation, StrokeOptions, canvas, div, point, prelude::*, px,
};

use crate::{
    icons,
    model::{DateFormat, DueDate, Language, Priority, Recurrence, Urgency},
    theme::{self, Theme},
};

/// Circular completion indicator with an animated stroke and counter.
///
/// The spring starts at zero on first mount, so the ring sweeps into place when
/// the window opens and then glides whenever the ratio changes.
///
/// # How the ring is drawn, and the bug it replaces
///
/// Track and progress arc are painted by a single `canvas` element into the
/// same bounds: the track as a full stroked circle, the arc as a stroked
/// polyline swept clockwise from the top. Painting both from one centre makes
/// the two strokes coincide by construction.
///
/// The previous version used two SVG documents (one per tint, because GPUI
/// reduces an SVG to a monochrome alpha mask) as ordinary children of the
/// ring's container. A GPUI `div` lays its children out *in a column*, so the
/// track sat at the container's origin and the arc was placed one ring-height
/// below it — visually two separate progress rings, one dark and one blue,
/// offset by exactly the ring's size. It also re-parsed and re-rasterised two
/// SVG documents on every animation frame, because the arc's
/// `stroke-dashoffset` changes each frame and therefore missed GPUI's sprite
/// cache on every single frame. A vector stroke painted by `canvas` costs
/// neither: no document, no raster, no cache key.
/// What a ring shows in its centre.
enum RingCenter {
    /// Animated percentage of the fraction (the header completion ring).
    Percent,
    /// Fixed text supplied by the caller (the focus timer's clock).
    Label(String),
}

pub fn progress_ring(fraction: f32, size: f32, theme: Theme) -> impl IntoElement {
    ring(fraction, size, 7.0, "progress-ring", RingCenter::Percent, theme)
}

/// The large ring used by focus mode, with a custom centre label (the
/// remaining time). The fraction springs towards its target, which smooths
/// the focus timer's 100 ms tick updates into continuous motion.
pub fn timer_ring(fraction: f32, size: f32, label: String, theme: Theme) -> impl IntoElement {
    ring(fraction, size, 10.0, "timer-ring", RingCenter::Label(label), theme)
}

fn ring(
    fraction: f32,
    size: f32,
    stroke_width: f32,
    spring_id: &'static str,
    center: RingCenter,
    theme: Theme,
) -> impl IntoElement {
    /// Segments around the full circle. At the rendered sizes used here
    /// (56 px and the 210 px focus ring) 96 segments keep each vertex well
    /// under a device pixel from the true circle, so the polyline is
    /// indistinguishable from an arc.
    const SEGMENTS: u32 = 96;

    div().relative().size(px(size)).child(
        div().absolute().inset_0().with_spring(
            spring_id,
            SpringAnimation::new(theme::SPRING_SMOOTH).with_epsilon(theme::SPRING_EPSILON)
                .to(AnimationPhase(fraction.clamp(0.0, 1.0)))
                .from(AnimationPhase(0.0)),
            move |el, phase| {
                let value = phase.0.clamp(0.0, 1.0);

                el.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            let center_x = bounds.origin.x.as_f32() + bounds.size.width.as_f32() / 2.0;
                            let center_y = bounds.origin.y.as_f32() + bounds.size.height.as_f32() / 2.0;
                            let radius = (bounds.size.width.as_f32() - stroke_width) / 2.0;
                            let on_ring = |angle: f32| {
                                point(
                                    px(center_x + radius * angle.cos()),
                                    px(center_y + radius * angle.sin()),
                                )
                            };
                            // Twelve o'clock, sweeping clockwise (screen-space
                            // angles grow clockwise because y points down).
                            let start = -std::f32::consts::FRAC_PI_2;

                            // Track: the full circle in the raised tint.
                            let mut track = PathBuilder::stroke(px(stroke_width));
                            for i in 0..=SEGMENTS {
                                let angle = start + std::f32::consts::TAU * i as f32 / SEGMENTS as f32;
                                if i == 0 {
                                    track.move_to(on_ring(angle));
                                } else {
                                    track.line_to(on_ring(angle));
                                }
                            }
                            if let Ok(path) = track.build() {
                                window.paint_path(path, theme.raised);
                            }

                            // Progress arc over the track, round-capped so the
                            // leading end reads as a drawn stroke, not a slice.
                            if value > 0.001 {
                                let sweep = std::f32::consts::TAU * value;
                                let segments = ((SEGMENTS as f32 * value).ceil() as u32).max(1);
                                let mut arc = PathBuilder::stroke(px(stroke_width)).with_style(
                                    PathStyle::Stroke(StrokeOptions {
                                        line_width: stroke_width,
                                        line_cap: LineCap::Round,
                                        ..Default::default()
                                    }),
                                );
                                for i in 0..=segments {
                                    let angle = start + sweep * i as f32 / segments as f32;
                                    if i == 0 {
                                        arc.move_to(on_ring(angle));
                                    } else {
                                        arc.line_to(on_ring(angle));
                                    }
                                }
                                if let Ok(path) = arc.build() {
                                    window.paint_path(path, theme.accent_text);
                                }
                            }
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(match &center {
                            RingCenter::Percent => div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child(format!("{:.0}%", value * 100.0))
                                .into_any_element(),
                            RingCenter::Label(text) => div()
                                .text_2xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child(text.clone())
                                .into_any_element(),
                        }),
                )
            },
        ),
    )
}

/// Completion checkbox that fills, tints and reveals its tick on a spring.
pub fn checkbox(id: u64, done: bool, theme: Theme) -> impl IntoElement {
    div().size(px(22.0)).child(
        div().with_spring(
            ("checkbox", id),
            SpringAnimation::new(theme::SPRING_SNAPPY).with_epsilon(theme::SPRING_EPSILON).to(AnimationPhase(if done { 1.0 } else { 0.0 })),
            move |el, phase| {
                let value = phase.0.clamp(0.0, 1.0);
                // Centring is load-bearing: without it the tick is laid
                // out at the circle's top-left and its left arm spills
                // outside the disc, reading as clipped against the row.
                el.size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .border_1()
                    .border_color(
                        phase.interpolate_between_clamped(
                            0.0..=1.0,
                            theme.border_strong,
                            theme.accent,
                        ),
                    )
                    .bg(theme.accent.opacity(value))
                    // Dark check on the sky accent (~9:1); a light glyph
                    // measured under 2:1 here. Same pairing as the brand mark.
                    .child(icons::check(theme.on_accent, 13.0).opacity(value))
            },
        ),
    )
}

/// Small coloured dot that encodes a task's priority. Unprioritised tasks get a
/// hollow ring so the row still reads as interactive.
pub fn priority_dot(priority: Priority, theme: Theme) -> impl IntoElement {
    let (color, filled) = match priority {
        // The hollow "no priority" ring is an affordance (click to cycle),
        // so it uses the muted tone at full strength rather than faint.
        Priority::None => (theme.text_muted, false),
        Priority::Low => (theme.accent_text, true),
        Priority::Medium => (theme.warning, true),
        Priority::High => (theme.danger, true),
    };

    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(8.0))
        .rounded_full()
        .when_else(
            filled,
            |el| el.bg(color),
            |el| el.border_1().border_color(color),
        )
}

/// A project's colour swatch.
pub fn project_dot(color: gpui::Hsla) -> impl IntoElement {
    div()
        .size(px(8.0))
        .rounded_full()
        .bg(color)
}

/// Due-date label with a clock glyph, tinted by how close the date is.
pub fn due_badge(
    due: DueDate,
    format: DateFormat,
    recurrence: Option<Recurrence>,
    theme: Theme,
    lang: Language,
) -> impl IntoElement {
    let color = match due.urgency() {
        Urgency::Overdue => theme.danger,
        Urgency::Today => theme.accent_text,
        Urgency::Soon => theme.warning,
        Urgency::Later => theme.text_faint,
    };

    div()
        .flex()
        .items_center()
        .gap_1()
        .text_xs()
        .text_color(color)
        .child(icons::clock(color, 12.0))
        .child(due.label_fmt_lang(format, lang))
        .when(recurrence.is_some(), |el| {
            el.child(icons::repeat(color, 11.0))
        })
}

/// A small uppercase section heading, Notion-style.
pub fn section_label(label: &'static str, theme: Theme) -> impl IntoElement {
    div()
        .px_2()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.text_faint)
        .child(label)
}

/// A count pill used in the sidebar and status bar.
pub fn count_pill(count: usize, active: bool, theme: Theme) -> impl IntoElement {
    div()
        .min_w(px(18.0))
        .px_1p5()
        .h(px(18.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .when_else(
            active,
            |el| el.bg(theme.accent_soft).text_color(theme.accent_text),
            |el| el.text_color(theme.text_faint),
        )
        .text_xs()
        .child(count.to_string())
}

/// A keyboard-shortcut hint, drawn as a small keycap.
pub fn keycap(label: &'static str, theme: Theme) -> impl IntoElement {
    div()
        .px_1p5()
        .h(px(18.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .border_1()
        .border_color(theme.border)
        .bg(theme.panel)
        .text_xs()
        .font_family(theme::mono_font())
        .text_color(theme.text_faint)
        .child(label)
}

/// Placeholder shown when a view has nothing to display.
pub fn empty_state(
    theme: Theme,
    icon: gpui::Svg,
    title: &'static str,
    hint: &'static str,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_2()
        .pb_16()
        .child(icon)
        .child(
            div()
                .text_sm()
                .text_color(theme.text_muted)
                .child(title),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.text_faint)
                .child(hint),
        )
}

/// Builds the grain SVG document for a window of the given size.
///
/// Split out from [`grain_overlay`] so the caller can cache the document and
/// rebuild it only when the window is resized. The document is identical
/// between resizes, and GPUI keys its sprite cache on the document's hash
/// plus the painted size — rebuilding the string on every frame (which is
/// what happens while a spring is animating at 60 fps) is pure allocation
/// churn for zero visual change.
pub fn grain_document(width: f32, height: f32) -> String {
    format!(
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.0}" height="{h:.0}""#,
            r#" viewBox="0 0 {w:.0} {h:.0}">"#,
            r#"<filter id="grain" x="0" y="0" width="100%" height="100%""#,
            r#" color-interpolation-filters="sRGB">"#,
            r#"<feTurbulence type="fractalNoise" baseFrequency="{freq}" numOctaves="2""#,
            r#" seed="7" stitchTiles="stitch"/>"#,
            r#"<feColorMatrix type="matrix" values=""#,
            r#""0.33 0.33 0.33 0 0 0.33 0.33 0.33 0 0 0.33 0.33 0.33 0 0 0 0 0 0 0.55""#,
            r#"/></filter>"#,
            r#"<rect width="{w:.0}" height="{h:.0}" filter="url(#grain)"/></svg>"#,
        ),
        w = width,
        h = height,
        freq = theme::GRAIN_FREQUENCY,
    )
}

/// A full-window film-grain overlay over a cached [`grain_document`].
///
/// The noise is generated by `feTurbulence` and rasterised by resvg, which is
/// what GPUI uses to draw SVG. That matters: the grain is genuine per-pixel
/// noise at the window's own resolution, not a small bitmap stretched until it
/// turns to mush, and resvg caches the rasterisation so it costs nothing after
/// the first frame.
///
/// `feColorMatrix` then collapses the noise to luminance and pins its alpha, so
/// the overlay modulates brightness evenly instead of drifting into blotches.
///
/// The colour comes from `text_color` rather than the document: resvg output is
/// reduced to its alpha channel and tinted with the element's text colour, so
/// anything specified inside the SVG is discarded. A light tint at low opacity
/// is what keeps the glass from looking like flat tinted plastic.
pub fn grain_overlay(size: gpui::Size<gpui::Pixels>, document: std::sync::Arc<str>) -> impl IntoElement {
    let width = size.width.as_f32().max(1.0);
    let height = size.height.as_f32().max(1.0);

    div()
        .absolute()
        .inset_0()
        .opacity(theme::GRAIN_OPACITY)
        .child(
            gpui::svg()
                .data(document.as_bytes())
                .w(px(width))
                .h(px(height))
                .text_color(theme::grain_tint()),
        )
}

/// A glass pane: the surface treatment the whole interface is built from.
///
/// Windows 11's Mica Alt material supplies the *blur* — it is composited by
/// the OS behind the app and this code never sees it. What it does not supply
/// is the thing that makes glass read as glass rather than as tinted plastic:
/// the edges. A pane of real glass catches light on the rim facing the source
/// and lets a dimmer bounce back along the opposite edge, and that asymmetry is
/// what tells the eye there is a solid object there.
///
/// This function adds those cues, plus a shadow so the pane sits *above* the
/// surface beneath it instead of blending into it:
///
/// * a bright hairline along the top rim (`glass_edge`),
/// * a dim, slightly cool hairline along the bottom (`glass_edge_low`),
/// * a soft dark shadow underneath (`shade`).
///
/// The fill itself is left to the caller, because panes differ in how much of
/// the backdrop they should let through.
///
/// # Why two separate elements
///
/// A `paint_quad` takes exactly one border colour for all four edges, and the
/// whole point of the treatment is that the top and bottom edges are lit
/// differently. So the bottom bounce is an inset shadow on the same element
/// instead of a border: a negative vertical offset with a tight blur produces
/// a one-pixel line along the interior bottom edge, which is indistinguishable
/// from a hairline at the sizes used here.
pub fn glass_pane(theme: Theme, fill: gpui::Hsla) -> gpui::Div {
    div()
        .bg(fill)
        .border_t_1()
        .border_color(theme.glass_edge)
        .shadow(vec![
            // Lift: the pane floats above the material behind it.
            gpui::BoxShadow::new(px(0.0), px(8.0), theme.shade)
                .blur_radius(px(20.0))
                .spread_radius(px(-8.0)),
            // Inner bounce: a sliver of light caught along the bottom rim.
            gpui::BoxShadow::new(px(0.0), px(1.0), theme.glass_edge_low)
                .blur_radius(px(2.0))
                .inset(),
        ])
}

/// A soft reflection swept across the top of a pane.
///
/// This is the cue that makes the window read as a lens rather than as a
/// window: a broad, very faint highlight falling away from the upper edge, the
/// way a sheet of glass in front of a monitor picks up the light of the room.
/// It is drawn as a band whose opacity decreases downwards, approximated with
/// a few nested strips because GPUI's gradient fills are flat (a
/// `linear_gradient` paints only its first stop).
///
/// The strips are stacked inside one absolutely positioned container, so they
/// add no layout and cannot intercept a click.
pub fn sheen_overlay(width: f32, height: f32, theme: Theme) -> impl IntoElement {
    // Five bands, each a fifth of the sweep. The alpha is hand-tuned rather
    // than computed: the falloff needs to be quick at the top and nearly
    // invisible by the bottom, which is not a straight line.
    const STEPS: usize = 5;
    let step = height / STEPS as f32;
    // Weights per band, top to bottom. The first band carries almost all of it.
    let weights = [1.0, 0.62, 0.34, 0.15, 0.05];

    let mut bands = div().absolute().left_0().top_0().w(px(width)).h(px(height));
    for (index, weight) in weights.iter().enumerate() {
        bands = bands.child(
            div()
                .absolute()
                .left_0()
                .top(px(step * index as f32))
                .w(px(width))
                .h(px(step + 1.0))
                .bg(theme.sheen.opacity(*weight)),
        );
    }
    bands
}

/// A glass pane with a sheen across it: the treatment for the window as a
/// whole, rather than for a single surface inside it.
///
/// The window is one pane of glass; the ribbon, sidebar and panes inside it are
/// smaller pieces of the same material. Both need the rim light, but only the
/// outer one needs the broad reflection.
pub fn sheen_pane(theme: Theme, fill: gpui::Hsla, width: f32, height: f32) -> gpui::Div {
    glass_pane(theme, fill).relative().child(sheen_overlay(width, height, theme))
}
