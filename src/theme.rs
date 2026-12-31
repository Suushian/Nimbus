//! Visual language: palette, motion and typography.
//!
//! The interface is assembled from a short stack of surfaces — canvas, ribbon,
//! sidebar and panel — each one a step lighter than the last, in the spirit of
//! Obsidian's and Notion's dark themes. A single sky-blue accent carries every
//! interactive affordance, so the eye always knows where to go.
//!
//! Everything the UI renders is derived from one [`Theme`] value, which keeps
//! the whole surface coherent and makes a future light theme a one-file change.

use std::time::Duration;

use gpui::{Hsla, SharedString, SpringConfig, rgb};

/// Entrance timing for elements that mount into a new view.
pub const DURATION_ENTER: Duration = Duration::from_millis(420);
/// Micro-timing for state flips that should feel instantaneous.
pub const DURATION_FAST: Duration = Duration::from_millis(150);

/// Frame budget for timed (duration-based) animations, in frames per second.
///
/// GPUI's Windows backend already drives `request_animation_frame` from the
/// DWM compositor clock, so spring animations sample at the display refresh
/// rate and step analytically from elapsed time — their trajectory is identical
/// at 60, 120 or 144 Hz. Duration-based animations are the one place the app
/// chooses the cadence itself: capping them at 60 keeps a 120/144 Hz display
/// from burning frames (and battery) on a 420 ms fade while guaranteeing the
/// animation still lands a fresh sample every 16.7 ms — the smoothest cadence
/// a 60 Hz panel can show.
pub const ANIMATION_FPS: f32 = 60.0;

/// Gap between the window edge and the floating glass panes, in pixels. The
/// panes hover over the backdrop material with this much desktop showing
/// around and between them, which is what makes the glass readable as glass.
pub const WINDOW_INSET: f32 = 12.0;

/// Corner radius of a floating glass pane (title bar, ribbon, sidebar, main
/// pane), in pixels. 24 px is the radius the reference Liquid Glass cards
/// use: large enough that the rim light bends around the corner instead of
/// ending at a mitre.
pub const RADIUS_GLASS: f32 = 24.0;

/// Corner radius of large controls sitting on a pane — the composer above all.
pub const RADIUS_CONTROL: f32 = 16.0;

/// Spring presets, expressed as `(stiffness, damping, mass)`.
///
/// Damping sits just under critical so motion settles without a visible bounce:
/// the interface should feel *damped*, never rubbery.
pub const SPRING_SNAPPY: SpringConfig = SpringConfig::new(320.0, 30.0, 1.0);
pub const SPRING_SMOOTH: SpringConfig = SpringConfig::new(180.0, 24.0, 1.0);
pub const SPRING_SOFT: SpringConfig = SpringConfig::new(130.0, 21.0, 1.0);

/// Width of the icon ribbon on the far left, in pixels.
pub const RIBBON_WIDTH: f32 = 52.0;
/// Width of the navigation sidebar when open, in pixels.
pub const SIDEBAR_WIDTH: f32 = 252.0;
/// Height of the custom title bar, in pixels.
pub const TITLEBAR_HEIGHT: f32 = 42.0;
/// Height of a single task row, in pixels.
pub const ROW_HEIGHT: f32 = 44.0;
/// Horizontal padding of the main content column, in pixels.
pub const CONTENT_PADDING: f32 = 32.0;

/// Opacity of the film-grain overlay. Kept low on purpose: grain should be
/// something you notice is missing when it is switched off, not something you
/// can point at.
pub const GRAIN_OPACITY: f32 = 0.08;

/// Spatial frequency of the grain, in cycles per pixel. Around `0.9` the noise
/// lands at roughly one speck per device pixel, which is what reads as film
/// rather than as static.
pub const GRAIN_FREQUENCY: f32 = 0.9;

/// The complete palette used by the interface.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    /// Window backdrop — the deepest layer.
    pub canvas: Hsla,
    /// The icon ribbon and title bar. Slightly darker than the canvas so the
    /// chrome recedes behind the content.
    pub ribbon: Hsla,
    /// The navigation sidebar.
    pub sidebar: Hsla,
    /// Cards, rows and inputs sitting on the canvas.
    pub panel: Hsla,
    /// Hovered cards.
    pub panel_hi: Hsla,
    /// Raised elements: selected rows, segmented indicators, pressed states.
    pub raised: Hsla,
    /// Hairline borders.
    pub border: Hsla,
    /// Slightly stronger hairlines, used on hover and focus.
    pub border_strong: Hsla,
    /// The light catch along the top edge of a glass panel — the rim light that
    /// stops a translucent surface reading as flat tinted plastic.
    pub glass_edge: Hsla,
    /// The specular streak just inside the top rim: the concentrated highlight
    /// where the light source reflects off the polished edge of the pane.
    /// Stronger than [`Self::glass_edge`] and confined to a couple of pixels by
    /// a tight inset shadow, which is what keeps it reading as a reflection
    /// rather than as a second border.
    pub glass_highlight: Hsla,
    /// The brighter counterpart along the bottom edge. Glass is lit from above,
    /// so the lower rim only catches the bounce: dimmer, and slightly warm.
    pub glass_edge_low: Hsla,
    /// Faint sheen painted across the upper portion of the window, as if a
    /// light source were reflecting off the outer pane.
    pub sheen: Hsla,
    /// Deep shadow used to lift a glass pane off the surface beneath it.
    pub shade: Hsla,
    /// Primary text.
    pub text: Hsla,
    /// Secondary text.
    pub text_muted: Hsla,
    /// Tertiary and disabled text.
    pub text_faint: Hsla,
    /// Sky-blue accent — the single colour that carries the brand.
    pub accent: Hsla,
    /// Lighter accent, for hover and highlight.
    pub accent_hi: Hsla,
    /// Accent at low alpha, for tinted surfaces and glows.
    pub accent_soft: Hsla,
    /// Accent at very low alpha, for icon chips.
    pub accent_faint: Hsla,
    /// Destructive actions.
    pub danger: Hsla,
    /// Destructive tint.
    pub danger_soft: Hsla,
    /// Success and completion.
    pub success: Hsla,
    /// Attention — used for medium priority and near-due dates.
    pub warning: Hsla,
}

impl Theme {
    /// The default (and only) appearance: a translucent neutral canvas over the
    /// Windows 11 backdrop material, with a sky-blue accent.
    ///
    /// # Why these particular alphas
    ///
    /// The window is not painted — Windows composites Mica Alt *behind* the
    /// app, and the app's own fills are drawn over that. Every translucent
    /// layer therefore multiplies the darkness of the desktop image again.
    /// Stacking four or five 50%-opaque fills, as an early draft of this app
    /// did, converges on flat grey: the backdrop is still there, but you can no
    /// longer see it, and the result reads as tinted plastic rather than glass.
    ///
    /// So the panes are much thinner than they look like they should be
    /// (14–46%), and the structure is carried by light instead: a bright rim
    /// along the top edge of every pane, a dimmer bounce along the bottom, a
    /// faint sheen across the window, and a shadow lifting each pane off the
    /// one beneath it. That is the recipe Apple's Liquid Glass uses, and it is
    /// the part Mica does not provide.
    ///
    /// The fallback case (no Mica, black background) is why the alphas are not
    /// pushed to zero: on black these values still resolve to a legible
    /// hierarchy.
    pub fn dark() -> Self {
        Self {
            // The canvas is nearly clear: Mica Alt already supplies a dark,
            // blurred desktop underneath, so tinting it again only flattens
            // the image. Depth comes from the panes that sit on top.
            canvas: alpha(0x0B0D11, 0.14),
            ribbon: alpha(0x080A0E, 0.30),
            sidebar: alpha(0x101319, 0.26),
            panel: alpha(0x161A21, 0.34),
            panel_hi: alpha(0x1F242D, 0.46),
            raised: alpha(0x2A313D, 0.62),
            border: alpha(0xFFFFFF, 0.10),
            border_strong: alpha(0xFFFFFF, 0.18),
            // The rim is the whole Liquid Glass cue on a floating pane: a
            // bright, continuous outline on every edge (the sample cards carry
            // a near-white 1 px stroke), a stronger specular just inside the
            // top, and a cool bounce just inside the bottom.
            glass_edge: alpha(0xFFFFFF, 0.30),
            glass_highlight: alpha(0xFFFFFF, 0.38),
            glass_edge_low: alpha(0xC9E4FF, 0.16),
            sheen: alpha(0xEAF4FF, 0.06),
            shade: alpha(0x02040A, 0.45),
            text: solid(0xE7EAF0),
            text_muted: solid(0x98A2B0),
            text_faint: solid(0x5D6775),
            accent: solid(0x38BDF8),
            accent_hi: solid(0x7DD3FC),
            accent_soft: alpha(0x38BDF8, 0.14),
            accent_faint: alpha(0x38BDF8, 0.07),
            danger: solid(0xF87171),
            danger_soft: alpha(0xF87171, 0.14),
            success: solid(0x4ADE80),
            warning: solid(0xFBBF24),
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}

fn solid(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn alpha(hex: u32, opacity: f32) -> Hsla {
    rgb(hex).opacity(opacity).into()
}

/// Tint of the film-grain overlay.
///
/// The grain is a monochrome mask, so its colour is chosen purely for how it
/// interacts with the backdrop. A neutral light tone adds a faint silvering to
/// the glass — the way real coated glass catches light — without pushing the
/// whole window towards a colour cast.
pub fn grain_tint() -> Hsla {
    rgb(0xdfe9f5).into()
}

/// The UI typeface. We prefer the platform's native UI font so the app feels at
/// home on Windows while still looking sharp elsewhere.
pub fn ui_font() -> SharedString {
    #[cfg(target_os = "windows")]
    {
        "Segoe UI".into()
    }
    #[cfg(not(target_os = "windows"))]
    {
        "Inter".into()
    }
}

/// A monospace face for numerals and timestamps.
pub fn mono_font() -> SharedString {
    #[cfg(target_os = "windows")]
    {
        "Consolas".into()
    }
    #[cfg(not(target_os = "windows"))]
    {
        "JetBrains Mono".into()
    }
}
