//! Visual tokens, optics, and tempo profiles for Liquid Glass UI.
//! Ported from bilalgursen/liquid-glass (`controls/glass/tokens.ts`, `controls/glass/physics.ts`, `engine.ts`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{Color, Spring};

/// Light or dark glass palette matching `glassTokens` in Liquid Glass UI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassTheme {
    Light,
    #[default]
    Dark,
}

/// Surface material of a glass layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassMaterial {
    /// Clear optical glass with strong specular rim and pointer light.
    #[default]
    Clear,
    /// Accent-tinted glass whose rim thins toward the surface.
    Tinted,
    /// Frosted translucent glass (cards, dialogs, toasts, inputs).
    Frosted,
}

/// Global or per-component animation tempo (`default` vs `quick`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassTempo {
    #[default]
    Default,
    Quick,
}

impl GlassTempo {
    /// Frequency multiplier for spring animations.
    pub fn omega_scale(self) -> f64 {
        match self {
            Self::Default => 1.0,
            Self::Quick => 1.35,
        }
    }

    /// Duration multiplier for timed transitions.
    pub fn duration_scale(self) -> f64 {
        match self {
            Self::Default => 1.0,
            Self::Quick => 0.72,
        }
    }

    pub fn spring(self, base: Spring) -> Spring {
        base.scaled_omega(self.omega_scale())
    }
}

/// Shared color tokens for Liquid Glass components.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlassTokens {
    pub surface: Color,
    pub track: Color,
    pub accent: Color,
    pub accent_deep: Color,
    pub frost_center: Color,
    pub frost_edge: Color,
    pub text: Color,
    pub text_muted: Color,
    pub well: Color,
    pub rim_light: Color,
    pub rim_shadow: Color,
    pub shadow: Color,
    pub danger: Color,
    pub success: Color,
    pub warning: Color,
    pub info: Color,
}

impl GlassTokens {
    pub const LIGHT: Self = Self {
        surface: Color(0xde, 0xdf, 0xe2, 255),
        track: Color(0xc6, 0xc5, 0xc9, 255),
        accent: Color(0x32, 0x91, 0xff, 255),
        accent_deep: Color(0x02, 0x45, 0x8f, 255),
        frost_center: Color(0xf9, 0xfa, 0xfc, 224),
        frost_edge: Color(0xe2, 0xe4, 0xe9, 200),
        text: Color(0x1d, 0x1d, 0x1f, 255),
        text_muted: Color(0x6e, 0x6e, 0x75, 255),
        well: Color(0, 0, 0, 14),
        rim_light: Color(255, 255, 255, 210),
        rim_shadow: Color(0, 0, 0, 28),
        shadow: Color(0, 0, 0, 36),
        danger: Color(0xdc, 0x26, 0x26, 255),
        success: Color(0x16, 0xa3, 0x4a, 255),
        warning: Color(0xd9, 0x77, 0x06, 255),
        info: Color(0x25, 0x63, 0xeb, 255),
    };

    pub const DARK: Self = Self {
        surface: Color(0x0a, 0x0a, 0x0a, 255),
        track: Color(0x34, 0x35, 0x3b, 255),
        accent: Color(0x32, 0x91, 0xff, 255),
        accent_deep: Color(0x02, 0x45, 0x8f, 255),
        frost_center: Color(0x2a, 0x2c, 0x31, 214),
        frost_edge: Color(0x1c, 0x1d, 0x21, 188),
        text: Color(0xf5, 0xf5, 0xf7, 255),
        text_muted: Color(0x8d, 0x8d, 0x95, 255),
        well: Color(255, 255, 255, 16),
        rim_light: Color(255, 255, 255, 145),
        rim_shadow: Color(0, 0, 0, 72),
        shadow: Color(0, 0, 0, 96),
        danger: Color(0xf8, 0x71, 0x71, 255),
        success: Color(0x4a, 0xde, 0x80, 255),
        warning: Color(0xfb, 0xbf, 0x24, 255),
        info: Color(0x60, 0xa5, 0xfa, 255),
    };

    pub fn for_theme(theme: GlassTheme) -> Self {
        match theme {
            GlassTheme::Light => Self::LIGHT,
            GlassTheme::Dark => Self::DARK,
        }
    }

    /// Infer light or dark Liquid Glass tokens from the active `bhoo::Theme` background luminance.
    pub fn from_bhoo_theme(theme: crate::Theme) -> Self {
        let bg = theme.background;
        let lum = 0.2126 * bg.0 as f32 + 0.7152 * bg.1 as f32 + 0.0722 * bg.2 as f32;
        if lum > 128.0 {
            Self::LIGHT
        } else {
            Self::DARK
        }
    }
}

/// Optical parameters for a glass lens, matching `sliderOptics` in `controls/glass/physics.ts`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassOptics {
    pub refraction: f32,
    pub rest_refraction: f32,
    pub bevel_width: f32,
    pub corner_radius: f32,
    pub dispersion: f32,
    pub rim_intensity: f32,
    pub top_reflection: f32,
    pub inner_shading: f32,
    pub caustic_strength: f32,
    pub shadow_opacity: f32,
    pub shadow_softness: f32,
    pub shadow_offset: f32,
}

impl Default for GlassOptics {
    fn default() -> Self {
        Self {
            refraction: 37.0,
            rest_refraction: 6.0,
            bevel_width: 62.0,
            corner_radius: 126.0,
            dispersion: 0.12,
            rim_intensity: 0.55,
            top_reflection: 0.30,
            inner_shading: 0.10,
            caustic_strength: 0.08,
            shadow_opacity: 0.12,
            shadow_softness: 34.0,
            shadow_offset: 22.0,
        }
    }
}

/// Sampled morph between a small resting pill and an expanded clear lens (`pressedLens`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PressedLensSample {
    pub width: f32,
    pub height: f32,
    pub radius: f32,
    pub frost: f32,
    pub rim: f32,
    pub inner: f32,
    pub top_refl: f32,
    pub shadow_opacity: f32,
    pub shadow_softness: f32,
    pub shadow_offset: f32,
}

/// Morph between a resting pill `(rest_w, rest_h)` and an expanded pressed lens `(lens_w, lens_h)`.
/// `press` may overshoot `0..=1` from an underdamped spring.
pub fn pressed_lens(
    press: f32,
    rest_size: [f32; 2],
    lens_size: [f32; 2],
    frost_at_rest: f32,
    optics: GlassOptics,
) -> PressedLensSample {
    let p = press.clamp(-0.12, 1.15);
    let pc = press.clamp(0.0, 1.0);
    let w = rest_size[0] + (lens_size[0] - rest_size[0]) * p;
    let h = rest_size[1] + (lens_size[1] - rest_size[1]) * p;
    let frost = (frost_at_rest * (1.0 - pc)).clamp(0.0, 1.0);
    let clear = 1.0 - frost;
    let radius = (h * 0.5).min(w * 0.5).max(1.0);
    PressedLensSample {
        width: w.max(2.0),
        height: h.max(2.0),
        radius,
        frost,
        rim: optics.rim_intensity * (0.04 + 0.96 * clear),
        inner: optics.inner_shading * clear,
        top_refl: optics.top_reflection * clear,
        shadow_opacity: optics.shadow_opacity * (0.55 + 0.45 * pc) * clear,
        shadow_softness: optics.shadow_softness * (0.6 + 0.4 * pc) * 0.4,
        shadow_offset: optics.shadow_offset * (0.5 + 0.5 * pc) * 0.25,
    }
}
