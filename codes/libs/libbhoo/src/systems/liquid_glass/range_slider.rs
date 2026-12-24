//! `RangeSlider` (Slide) — range slider whose frosted glass pill opens into a wide clear
//! magnifying lens while held or dragged.
//! Ported from bilalgursen/liquid-glass (`controls/RangeSlider.tsx`, `controls/glass/physics.ts`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, DrawCommand, Frame, Key, Rect, Response, Role, Spring,
    systems::liquid_glass::{
        layer::GlassSurface,
        tokens::{GlassMaterial, GlassOptics, GlassTempo, pressed_lens},
    },
};

/// Options for `RangeSlider`.
#[derive(Clone, Copy, Debug)]
pub struct GlassRangeSliderOptions {
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub accent: Option<Color>,
    pub enabled: bool,
    pub tempo: GlassTempo,
}

impl Default for GlassRangeSliderOptions {
    fn default() -> Self {
        Self {
            min: 0.0,
            max: 100.0,
            step: 1.0,
            accent: None,
            enabled: true,
            tempo: GlassTempo::Default,
        }
    }
}

impl Frame<'_> {
    /// Slide: single-value Liquid Glass slider whose pill expands into a wide clear lens when held.
    pub fn glass_range_slider(
        &mut self,
        id: u64,
        label: &str,
        value: &mut f32,
        options: GlassRangeSliderOptions,
    ) -> Response {
        let bounds = self.allocate(40.0);
        self.glass_range_slider_at(id, bounds, label, value, options)
    }

    pub fn glass_range_slider_at(
        &mut self,
        id: u64,
        bounds: Rect,
        label: &str,
        value: &mut f32,
        options: GlassRangeSliderOptions,
    ) -> Response {
        let span = (options.max - options.min).max(0.0001);
        *value = value.clamp(options.min, options.max);
        let response = self.interact(id, bounds, options.enabled);
        let tokens = self.glass_tokens();
        let pad = 24.0;
        let track_w = (bounds.width - pad * 2.0).max(1.0);
        let track_x = bounds.x + pad;
        let cy = bounds.y + bounds.height * 0.5;

        if response.enabled {
            if response.pressed {
                if let Some(ptr) = self.input.pointer {
                    let t = ((ptr[0] - track_x) / track_w).clamp(0.0, 1.0);
                    let raw = options.min + t * span;
                    let snapped = if options.step > 0.0 {
                        (raw / options.step).round() * options.step
                    } else {
                        raw
                    };
                    *value = snapped.clamp(options.min, options.max);
                }
            }
            if response.focused && !self.key_consumed {
                if let Some(key) = self.input.key {
                    if key.pressed {
                        let delta = options.step.max(span * 0.05);
                        match key.key {
                            Key::Left | Key::Down => {
                                *value = (*value - delta).clamp(options.min, options.max);
                                self.key_consumed = true;
                            }
                            Key::Right | Key::Up => {
                                *value = (*value + delta).clamp(options.min, options.max);
                                self.key_consumed = true;
                            }
                            Key::Home => {
                                *value = options.min;
                                self.key_consumed = true;
                            }
                            Key::End => {
                                *value = options.max;
                                self.key_consumed = true;
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        let norm = ((*value - options.min) / span).clamp(0.0, 1.0);
        let accent = options.accent.unwrap_or(tokens.accent);
        let track_h = 12.0;
        let track_rect = Rect {
            x: track_x,
            y: cy - track_h * 0.5,
            width: track_w,
            height: track_h,
        };
        // Inactive track.
        self.commands.push(DrawCommand::RoundedRect {
            bounds: track_rect,
            radius: track_h * 0.5,
            color: tokens.track,
        });
        // Active fill.
        if norm > 0.001 {
            self.commands.push(DrawCommand::RoundedRect {
                bounds: Rect {
                    x: track_x,
                    y: track_rect.y,
                    width: track_w * norm,
                    height: track_h,
                },
                radius: track_h * 0.5,
                color: if response.enabled { accent } else { accent.opacity(0.45) },
            });
        }

        // Morph between resting frosted pill and wide clear magnifying lens (`pressed_lens`).
        let press_spring = options.tempo.spring(Spring::LIQUID_PRESS);
        let press = self
            .animate_spring(id, 240, f32::from(response.pressed), 0.0, press_spring)
            .value;
        let pos_sample = self.animate_spring(
            id,
            241,
            track_x + track_w * norm,
            track_x + track_w * norm,
            options.tempo.spring(Spring::from_omega_zeta(28.0, 0.82)),
        );
        let lens = pressed_lens(press, [49.5, 25.5], [91.875, 45.0], 1.0, GlassOptics::default());
        let vel_stretch = (pos_sample.velocity.abs() * 0.008).min(6.0);
        let thumb_w = lens.width + vel_stretch;
        let thumb_h = (lens.height - vel_stretch * 0.25).max(16.0);
        let thumb = Rect {
            x: pos_sample.value - thumb_w * 0.5,
            y: cy - thumb_h * 0.5,
            width: thumb_w,
            height: thumb_h,
        };

        let mut cmd = self.build_glass_lens(
            thumb,
            GlassSurface {
                material: GlassMaterial::Clear,
                tint: Some(Color(255, 255, 255, 255)),
                radius: thumb_h * 0.5,
                frost: lens.frost,
                strength: (1.0 - lens.frost).clamp(0.0, 1.0),
                elevation: 0.7 + 1.1 * press.clamp(0.0, 1.0),
                pointer_glow: Some([pos_sample.value, cy]),
                glow_amount: 0.35 * (1.0 - lens.frost),
                enabled: response.enabled,
            },
        );
        cmd.refract = 37.0 * (1.0 - lens.frost);
        self.paint_glass_lens(cmd);

        self.focus_ring(response);
        self.semantic(
            response,
            Role::Slider,
            label,
            false,
            None,
            Some(*value),
            Some([options.min, options.max]),
        );
        response
    }
}
