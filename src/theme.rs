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
use serde::{Deserialize, Serialize};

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

/// Settle tolerance for every spring, in its scalar (usually 0..=1) space.
///
/// GPUI's default epsilon is 0.001: a spring keeps requesting animation
/// frames until it is within 0.1% of its target *and* nearly stopped, which
/// spends dozens of 60 fps frames on motion no eye can see (on a 252 px
/// sidebar width that tail is sub-pixel movement). 0.004 ends the tail
/// around the last visible pixel; GPUI snaps the value exactly onto the
/// target when a spring settles, so final positions are unaffected.
pub const SPRING_EPSILON: f32 = 0.004;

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

/// Which appearance the window uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

/// A named accent colour. The six presets span the hue wheel; `base` is the
/// bright fill used for checkboxes, buttons and rings in both themes, while
/// `shade` is the darker tone used for accent-coloured *text* in the light
/// theme (see `Theme::accent_text`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccentPreset {
    #[default]
    Sky,
    Indigo,
    Violet,
    Rose,
    Amber,
    Emerald,
}

impl AccentPreset {
    pub const ALL: [Self; 6] = [
        Self::Sky,
        Self::Indigo,
        Self::Violet,
        Self::Rose,
        Self::Amber,
        Self::Emerald,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Sky => "Sky",
            Self::Indigo => "Indigo",
            Self::Violet => "Violet",
            Self::Rose => "Rose",
            Self::Amber => "Amber",
            Self::Emerald => "Emerald",
        }
    }

    /// Position in `ALL` (for element ids).
    pub fn index(self) -> usize {
        match self {
            Self::Sky => 0,
            Self::Indigo => 1,
            Self::Violet => 2,
            Self::Rose => 3,
            Self::Amber => 4,
            Self::Emerald => 5,
        }
    }

    /// The bright accent fill, used in both themes.
    pub fn base(self) -> Hsla {
        solid(match self {
            Self::Sky => 0x38BDF8,
            Self::Indigo => 0x818CF8,
            Self::Violet => 0xA78BFA,
            Self::Rose => 0xFB7185,
            Self::Amber => 0xFBBF24,
            Self::Emerald => 0x34D399,
        })
    }

    /// A lighter tint of the accent, for hover/highlight.
    pub fn hi(self) -> Hsla {
        solid(match self {
            Self::Sky => 0x7DD3FC,
            Self::Indigo => 0xA5B4FC,
            Self::Violet => 0xC4B5FD,
            Self::Rose => 0xFDA4AF,
            Self::Amber => 0xFCD34D,
            Self::Emerald => 0x6EE7B7,
        })
    }

    /// The light-theme text shade (700-level): ≥4.5:1 on white and on the
    /// accent's own soft tint, where the bright base manages only ~2:1.
    pub fn shade(self) -> Hsla {
        solid(match self {
            Self::Sky => 0x0369A1,
            Self::Indigo => 0x4338CA,
            Self::Violet => 0x6D28D9,
            Self::Rose => 0xBE123C,
            Self::Amber => 0xB45309,
            Self::Emerald => 0x047857,
        })
    }

    /// Foreground that sits on the bright base fill. Every preset is a
    /// light, saturated colour, so near-black beats white by a wide margin
    /// (6.6:1 to 11.7:1 across the set, versus 1.7:1 to 3.0:1 for white).
    pub fn on_accent(self) -> Hsla {
        solid(0x0A0C10)
    }
}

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
    /// Accent shade meant for text and small icons on light surfaces. In
    /// the dark theme this is the accent itself; in the light theme it
    /// darkens to a 700-level shade so accent-coloured text stays ≥4.5:1
    /// on white (the bright fill accent measures only ~2:1 there).
    pub accent_text: Hsla,
    /// Destructive actions.
    pub danger: Hsla,
    /// Destructive tint.
    pub danger_soft: Hsla,
    /// Deep red reserved for the window-close button's hover surface. The
    /// regular `danger` (#F87171) is a light red: white on it measures only
    /// ~2.8:1, while white on this is ~4.8:1 — the glyph stays legible the
    /// way Windows' own caption button (#E81123) intends.
    pub danger_deep: Hsla,
    /// Foreground meant to sit *on* the accent: near-black navy. The accent
    /// is a bright sky blue, so light glyphs on it (a white check) measure
    /// under 2:1; this dark tone measures ~9:1 on the same surface.
    pub on_accent: Hsla,
    /// Success and completion.
    pub success: Hsla,
    /// Attention — used for medium priority and near-due dates.
    pub warning: Hsla,
}

impl Theme {
    /// Builds the palette for a mode/accent pair. Dark is a translucent neutral canvas over the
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
    pub fn new(mode: ThemeMode, preset: AccentPreset) -> Self {
        let accent = preset.base();
        let on_accent = preset.on_accent();
        match mode {
            ThemeMode::Dark => Self {
                // The canvas is nearly clear: Mica Alt already supplies a dark,
                // blurred desktop underneath, so tinting it again only flattens
                // the image. Depth comes from the panes that sit on top.
                canvas: alpha(0x0B0D11, 0.14),
                ribbon: alpha(0x080A0E, 0.30),
                sidebar: alpha(0x101319, 0.26),
                panel: alpha(0x161A21, 0.34),
                panel_hi: alpha(0x1F242D, 0.46),
                raised: alpha(0x2A313D, 0.62),
                border: alpha(0xFFFFFF, 0.08),
                border_strong: alpha(0xFFFFFF, 0.16),
                glass_edge: alpha(0xFFFFFF, 0.22),
                glass_edge_low: alpha(0xC9E4FF, 0.07),
                sheen: alpha(0xEAF4FF, 0.05),
                shade: alpha(0x02040A, 0.45),
                text: solid(0xE7EAF0),
                text_muted: solid(0x98A2B0),
                // ≥4.5:1 against every surface this carries small text on
                // (panel, panel_hi, sidebar, canvas — measured over a black
                // backdrop, the worst case for these translucent fills). The
                // previous #5D6775 measured 2.9–3.6:1, below AA for the section
                // labels, keycaps, badges and placeholders it is used for.
                text_faint: solid(0x75808E),
                accent,
                accent_hi: preset.hi(),
                accent_soft: accent.opacity(0.14),
                accent_faint: accent.opacity(0.07),
                accent_text: accent,
                danger: solid(0xF87171),
                danger_soft: alpha(0xF87171, 0.14),
                danger_deep: solid(0xDC2626),
                on_accent,
                success: solid(0x4ADE80),
                warning: solid(0xFBBF24),
            },
            ThemeMode::Light => Self {
                // Light surfaces run at much higher alphas than the dark
                // ones: over a light Mica backdrop they stay airy, and over
                // a dark one they still resolve to a light hierarchy instead
                // of collapsing into the desktop. Values audited for ≥4.5:1
                // text contrast against every surface (worst case: faint
                // text on `raised`, 4.52:1).
                canvas: alpha(0xEFEFEC, 0.88),
                ribbon: alpha(0xE7E7E2, 0.88),
                sidebar: alpha(0xFAFAF7, 0.92),
                panel: alpha(0xFFFFFF, 0.94),
                panel_hi: alpha(0xF0EFE9, 0.96),
                raised: alpha(0xE6E5DE, 0.96),
                border: alpha(0x1A1C20, 0.10),
                border_strong: alpha(0x1A1C20, 0.18),
                glass_edge: alpha(0xFFFFFF, 0.55),
                glass_edge_low: alpha(0x1A1C20, 0.08),
                sheen: alpha(0xFFFFFF, 0.28),
                shade: alpha(0x2E3036, 0.22),
                text: solid(0x191D23),
                text_muted: solid(0x5A636E),
                text_faint: solid(0x5F6873),
                accent,
                accent_hi: preset.hi(),
                accent_soft: accent.opacity(0.14),
                accent_faint: accent.opacity(0.10),
                accent_text: preset.shade(),
                // #C81E1E keeps danger text ≥4.5:1 both on white and on its
                // own soft tint, where the brighter #DC2626 dips under.
                danger: solid(0xC81E1E),
                danger_soft: alpha(0xC81E1E, 0.10),
                danger_deep: solid(0xDC2626),
                on_accent,
                success: solid(0x15803D),
                warning: solid(0xB45309),
            },
        }
    }

    /// Colours for a text field under this theme: body text, placeholder,
    /// caret and selection wash. The caret uses `accent_text` so it stays
    /// visible on light surfaces.
    pub fn text_field_colors(&self) -> (Hsla, Hsla, Hsla, Hsla) {
        (
            self.text,
            self.text_faint,
            self.accent_text,
            self.accent.opacity(0.35),
        )
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::new(ThemeMode::Dark, AccentPreset::Sky)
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
