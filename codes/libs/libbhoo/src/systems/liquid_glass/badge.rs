//! `GlassBadge` (Flow) — pill badge with text flowing continuously through the glass,
//! accelerating smoothly on hover.
//! Ported from bilalgursen/liquid-glass (`glass-badge.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, Frame, MotionPreference, Rect, Response, Role, TextStyle,
    systems::liquid_glass::{
        layer::GlassSurface,
        tokens::{GlassMaterial, GlassTempo},
    },
};

/// Options for `GlassBadge`.
#[derive(Clone, Copy, Debug)]
pub struct GlassBadgeOptions {
    pub material: GlassMaterial,
    pub tint: Option<Color>,
    /// Base marquee speed in logical px/s (`24.0` default).
    pub speed: f32,
    pub flow: bool,
    /// Track hover on an enclosing card/region so hovering the card accelerates the marquee.
    pub hover_bounds: Option<Rect>,
    pub tempo: GlassTempo,
}

impl Default for GlassBadgeOptions {
    fn default() -> Self {
        Self {
            material: GlassMaterial::Clear,
            tint: None,
            speed: 24.0,
            flow: true,
            hover_bounds: None,
            tempo: GlassTempo::Default,
        }
    }
}

impl Frame<'_> {
    /// Flow: one-word/short pill badge with text flowing through glass (`HOVER_SPEED = 3.5`).
    pub fn glass_badge(
        &mut self,
        id: u64,
        label: impl AsRef<str>,
        options: GlassBadgeOptions,
    ) -> Response {
        let mut bounds = self.allocate(28.0);
        let text_w = self.ui.text_metrics.width(
            label.as_ref(),
            TextStyle {
                size: 12.5,
                weight: 600,
                ..TextStyle::default()
            },
        );
        bounds.width = bounds.width.min((text_w + 28.0).max(64.0));
        self.glass_badge_at(id, bounds, label.as_ref(), options)
    }

    pub fn glass_badge_at(
        &mut self,
        id: u64,
        bounds: Rect,
        label: &str,
        options: GlassBadgeOptions,
    ) -> Response {
        let response = self.interact(id, bounds, true);
        let tokens = self.glass_tokens();
        let card_hovered = response.hovered
            || options
                .hover_bounds
                .is_some_and(|hb| self.input.pointer.is_some_and(|p| hb.contains(p)));
        let wobble = self.sample_glass_wobble(id, bounds, response.hovered, false, false, options.tempo);

        self.paint_glass_surface(
            wobble.bounds,
            GlassSurface {
                material: options.material,
                tint: options.tint,
                radius: wobble.bounds.height * 0.5,
                frost: 0.22,
                strength: 1.0,
                elevation: 0.85,
                pointer_glow: None,
                glow_amount: 0.0,
                enabled: true,
            },
        );

        let fg = match options.material {
            GlassMaterial::Tinted => Color(255, 255, 255, 255),
            _ => tokens.text,
        };
        let style = TextStyle {
            size: 12.0,
            weight: 600,
            align: 0,
            padding: 0.0,
            ..TextStyle::default()
        };

        let reduced = self.motion_preference() == MotionPreference::Reduced;
        if options.flow && !reduced && !label.is_empty() {
            // Smooth hover speed multiplier (1.0 -> 3.5 matching upstream HOVER_SPEED = 3.5).
            let rate = self
                .animate_spring(
                    id,
                    227,
                    if card_hovered { 3.5 } else { 1.0 },
                    1.0,
                    crate::Spring::from_omega_zeta(4.0, 1.0),
                )
                .value;
            let elapsed = self.animate_elapsed(id, 228) as f32;
            self.request_animation();
            let text_w = self.ui.text_metrics.width(label, style);
            let period = (text_w + 13.0).max(37.0);
            let offset = (elapsed * options.speed * rate) % period;
            let dot_r = 1.2_f32;
            let dot_y = wobble.bounds.y + wobble.bounds.height * 0.5;
            self.within_rounded_layer(wobble.bounds, wobble.bounds.height * 0.5, |f| {
                for copy in -1..=3 {
                    let x = wobble.bounds.x - offset + copy as f32 * period;
                    let r = Rect {
                        x,
                        y: wobble.bounds.y,
                        width: period,
                        height: wobble.bounds.height,
                    };
                    f.styled_text(r, label, fg, style);
                    let dot_x = x + text_w + 5.5;
                    f.commands.push(crate::DrawCommand::RoundedRect {
                        bounds: Rect { x: dot_x - dot_r, y: dot_y - dot_r, width: dot_r * 2.0, height: dot_r * 2.0 },
                        radius: dot_r,
                        color: fg.opacity(0.65),
                    });
                }
            });
        } else {
            self.styled_text(wobble.bounds, label, fg, TextStyle { align: 1, ..style });
        }

        self.semantic(response, Role::Status, label, false, None, None, None);
        response
    }
}
