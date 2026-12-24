//! `Checkbox` (Tick) — checkbox under a cap of clear glass, at rest too.
//! Ported from bilalgursen/liquid-glass (`controls/Checkbox.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, DrawCommand, Frame, Rect, Response, Role, Spring, TextStyle,
    systems::liquid_glass::{
        layer::GlassSurface,
        tokens::{GlassMaterial, GlassTempo},
    },
};

/// Options for Liquid Glass `Checkbox`.
#[derive(Clone, Copy, Debug)]
pub struct GlassCheckboxOptions {
    pub accent: Option<Color>,
    pub circle: bool,
    pub enabled: bool,
    pub tempo: GlassTempo,
}

impl Default for GlassCheckboxOptions {
    fn default() -> Self {
        Self {
            accent: None,
            circle: false,
            enabled: true,
            tempo: GlassTempo::Default,
        }
    }
}

impl Frame<'_> {
    /// Tick: checkbox under a clear glass cap even at rest, with spring press morph and animated checkmark.
    pub fn glass_checkbox(
        &mut self,
        id: u64,
        label: &str,
        checked: &mut bool,
        options: GlassCheckboxOptions,
    ) -> Response {
        let bounds = self.allocate(34.0);
        self.glass_checkbox_at(id, bounds, label, checked, options)
    }

    pub fn glass_checkbox_at(
        &mut self,
        id: u64,
        bounds: Rect,
        label: &str,
        checked: &mut bool,
        options: GlassCheckboxOptions,
    ) -> Response {
        let response = self.interact(id, bounds, options.enabled);
        if response.clicked {
            *checked = !*checked;
        }
        let tokens = self.glass_tokens();
        // Upstream `Checkbox.tsx`: critically damped fill + checkmark draw-in spring (`omega = 18, zeta = 1`).
        let check_t = self
            .animate_spring(
                id,
                244,
                f32::from(*checked),
                f32::from(*checked),
                options.tempo.spring(Spring::from_omega_zeta(18.0, 1.0)),
            )
            .value
            .clamp(0.0, 1.0);
        let press = self
            .animate_spring(
                id,
                245,
                f32::from(response.pressed),
                0.0,
                options.tempo.spring(Spring::LIQUID_PRESS),
            )
            .value;

        // Upstream `Checkbox.tsx`: 22px recessed box under a 1.2x overhanging clear glass cap (swells 1.18x on press).
        let base_size = 22.0;
        let cap_size = base_size * 1.2 * (1.0 + 0.18 * press);
        let cx = bounds.x + base_size * 0.5;
        let cy = bounds.y + bounds.height * 0.5;
        let well = Rect {
            x: cx - base_size * 0.5,
            y: cy - base_size * 0.5,
            width: base_size,
            height: base_size,
        };
        let cap = Rect {
            x: cx - cap_size * 0.5,
            y: cy - cap_size * 0.5,
            width: cap_size,
            height: cap_size,
        };
        let accent = options.accent.unwrap_or(tokens.accent);
        let well_radius = if options.circle {
            base_size * 0.5
        } else {
            base_size * 0.30
        };
        let cap_radius = if options.circle {
            cap_size * 0.5
        } else {
            cap_size * 0.30
        };

        // 1) Recessed well, accent fill, and progressive stroke-draw checkmark — ALL beneath the glass cap!
        self.commands.push(DrawCommand::RoundedRect {
            bounds: well,
            radius: well_radius,
            color: Color(52, 54, 60, 255),
        });

        if check_t > 0.02 {
            let alpha = check_t * if response.enabled { 1.0 } else { 0.42 };
            self.commands.push(DrawCommand::RoundedRect {
                bounds: well,
                radius: well_radius,
                color: accent.opacity(alpha),
            });

            // Verbatim `Checkbox.tsx` checkmark path `[-0.27, 0.02] -> [-0.08, 0.20] -> [0.29, -0.20]`
            // progressively traced along total length (`lineDashOffset = (l1 + l2) * (1 - progress)`).
            let p0 = [cx - 0.27 * base_size, cy + 0.02 * base_size];
            let p1 = [cx - 0.08 * base_size, cy + 0.20 * base_size];
            let p2 = [cx + 0.29 * base_size, cy - 0.20 * base_size];
            let l1 = (p1[0] - p0[0]).hypot(p1[1] - p0[1]);
            let l2 = (p2[0] - p1[0]).hypot(p2[1] - p1[1]);
            let drawn = (l1 + l2) * check_t;
            let stroke_w = base_size * 0.13;
            let c = Color(255, 255, 255, (255.0 * alpha).round() as u8);
            if drawn <= l1 {
                let t = (drawn / l1).clamp(0.0, 1.0);
                let end = [p0[0] + (p1[0] - p0[0]) * t, p0[1] + (p1[1] - p0[1]) * t];
                self.paint_line(p0, end, stroke_w, c);
            } else {
                let t = ((drawn - l1) / l2).clamp(0.0, 1.0);
                let end = [p1[0] + (p2[0] - p1[0]) * t, p1[1] + (p2[1] - p1[1]) * t];
                self.paint_line(p0, p1, stroke_w, c);
                self.paint_line(p1, end, stroke_w, c);
            }
        }

        // 2) Clear glass cap on top — exact `Checkbox.tsx` `sliderOptics` (`frost_blur = 0`, sharp center,
        //    no Gaussian blur smudging the 22px checkmark, crisp rim refraction & dispersion!).
        let pc = press.clamp(0.0, 1.0);
        let mut lens = self.build_glass_lens(
            cap,
            GlassSurface {
                material: GlassMaterial::Clear,
                tint: None,
                radius: cap_radius,
                frost: 0.0,
                strength: 1.0,
                elevation: 0.55 + 0.65 * pc,
                pointer_glow: None,
                glow_amount: 0.0,
                enabled: response.enabled,
            },
        );
        lens.frost_blur = 0.0;
        lens.blur_center = 0.35;
        lens.blur_edge = 2.2;
        lens.magnify = 0.0;
        lens.dispersion = 0.12;
        lens.refract = 20.35 + (37.0 - 20.35) * pc;
        lens.bevel = 50.4 + (62.0 - 50.4) * pc;
        lens.rim = 0.55;
        lens.reflection = 0.30;
        lens.inner = 0.10;
        lens.caustic = 0.08;
        lens.shadow = 0.12;
        self.paint_glass_lens(lens);

        if !label.is_empty() {
            let label_r = Rect {
                x: bounds.x + base_size + 12.0,
                y: bounds.y,
                width: (bounds.width - base_size - 12.0).max(0.0),
                height: bounds.height,
            };
            self.styled_text(
                label_r,
                label,
                if response.enabled {
                    tokens.text
                } else {
                    tokens.text_muted.opacity(0.45)
                },
                TextStyle {
                    size: 13.0,
                    weight: 500,
                    align: 0,
                    ..TextStyle::default()
                },
            );
        }

        self.focus_ring(response);
        self.semantic(response, Role::Checkbox, label, *checked, None, None, None);
        response
    }
}
