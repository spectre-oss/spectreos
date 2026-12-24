//! `GlassCard` (Hold) — frosted glass container card whose rim bends what slides behind.
//! Ported from bilalgursen/liquid-glass (`glass-card.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, Frame, Rect,
    systems::liquid_glass::{
        layer::GlassSurface,
        tokens::GlassMaterial,
    },
};

/// Options for `GlassCard`.
#[derive(Clone, Copy, Debug)]
pub struct GlassCardOptions {
    pub radius: f32,
    pub padding: f32,
    pub frost: f32,
    pub tint: Option<Color>,
    /// Mark true when placed over a moving backdrop (`live` prop upstream).
    pub live: bool,
    pub height: f32,
}

impl Default for GlassCardOptions {
    fn default() -> Self {
        Self {
            radius: 28.0,
            padding: 16.0,
            frost: 0.62,
            tint: None,
            live: false,
            height: 140.0,
        }
    }
}

impl Frame<'_> {
    /// Hold: frosted glass card container with exact `glass-card.tsx` radial rim bend,
    /// `3px` frost blur, `1.5x` saturation, and dark `#282828` (62%) / light `#ffffff` (85%) tint.
    pub fn glass_card(
        &mut self,
        options: GlassCardOptions,
        content: impl FnOnce(&mut Self, Rect),
    ) -> Rect {
        let bounds = self.allocate(options.height);
        self.glass_card_at(bounds, options, content)
    }

    pub fn glass_card_at(
        &mut self,
        bounds: Rect,
        options: GlassCardOptions,
        content: impl FnOnce(&mut Self, Rect),
    ) -> Rect {
        let bg = self.ui.theme.background;
        let is_light = (0.2126 * bg.0 as f32 + 0.7152 * bg.1 as f32 + 0.0722 * bg.2 as f32) > 128.0;
        let tint = options.tint.unwrap_or(if is_light {
            Color(255, 255, 255, 255)
        } else {
            Color(40, 40, 40, 255)
        });
        let mut lens = self.build_glass_lens(
            bounds,
            GlassSurface {
                material: GlassMaterial::Clear,
                tint: Some(tint),
                radius: options.radius,
                frost: if is_light && options.tint.is_none() { 0.85 } else { options.frost },
                strength: 1.0,
                elevation: 1.0,
                pointer_glow: None,
                glow_amount: 0.0,
                enabled: true,
            },
        );
        // Exact CARD_OPTICS from glass-card.tsx: radial bend (bendCurve=12, bendDepth=0.7),
        // 3px frost blur, frostMix=1.0, saturation=1.5, no dispersion/specular light, 0.95px rim line on dark.
        lens.frost_blur = 3.0;
        lens.frost_mix = 1.0;
        lens.saturation = 1.5;
        lens.bend_depth = 0.7;
        lens.bend_curve = 12.0;
        lens.radial_bend = true;
        lens.dispersion = 0.0;
        lens.magnify = 0.0;
        lens.shadow = 0.0;
        lens.rim = 0.0;
        lens.caustic = 0.0;
        lens.inner = 0.0;
        lens.reflection = 0.0;
        lens.fresnel = 0.0;
        lens.border = Color(255, 255, 255, 255);
        lens.border_alpha = if is_light { 0.0 } else { 0.45 };
        lens.border_width = 0.95;
        self.paint_glass_lens(lens);

        let inner = bounds.inset(options.padding);
        self.within(inner, |f| content(f, inner));
        bounds
    }
}
