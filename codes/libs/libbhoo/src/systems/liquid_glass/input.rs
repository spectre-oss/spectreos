//! `GlassInput` (Type) — frosted glass text field whose clear button pinches off its trailing
//! end as a droplet while text is present, and shakes on validation error while rising an error message.
//! Ported from bilalgursen/liquid-glass (`glass-input.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, Frame, Key, Rect, Response, Role, Spring, TextStyle,
    systems::liquid_glass::{
        layer::GlassSurface,
        tokens::{GlassMaterial, GlassTempo},
    },
};

/// Size preset for `GlassInput`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassInputSize {
    Sm,
    #[default]
    Md,
    Lg,
}

impl GlassInputSize {
    pub fn height(self) -> f32 {
        match self {
            Self::Sm => 36.0,
            Self::Md => 44.0,
            Self::Lg => 48.0,
        }
    }
}

/// Caller-owned state for `GlassInput`.
#[derive(Clone, Debug, Default)]
pub struct GlassInputState {
    pub value: String,
    pub error: Option<String>,
    shake_pending: bool,
    error_shown_at: Option<f64>,
    error_leaving_at: Option<f64>,
}

impl GlassInputState {
    /// Set an error message and trigger the damped horizontal validation shake (`INPUT_SHAKE`).
    pub fn set_error(&mut self, msg: impl Into<String>) {
        self.error = Some(msg.into());
        self.shake_pending = true;
        self.error_shown_at = None;
        self.error_leaving_at = None;
    }
    pub fn clear_error(&mut self) {
        self.error = None;
        self.shake_pending = false;
        self.error_shown_at = None;
        self.error_leaving_at = None;
    }
    /// True while the error pill is actively shown (not yet exiting after `hideAfter = 2000ms`).
    pub fn error_visible(&self) -> bool {
        self.error.is_some() && self.error_leaving_at.is_none()
    }
}

/// Options for `GlassInput`.
#[derive(Clone, Copy, Debug)]
pub struct GlassInputOptions<'a> {
    pub placeholder: &'a str,
    pub size: GlassInputSize,
    pub clearable: bool,
    pub tint: Option<Color>,
    pub enabled: bool,
    pub tempo: GlassTempo,
}

impl Default for GlassInputOptions<'_> {
    fn default() -> Self {
        Self {
            placeholder: "Type here…",
            size: GlassInputSize::Md,
            clearable: true,
            tint: None,
            enabled: true,
            tempo: GlassTempo::Default,
        }
    }
}

impl Frame<'_> {
    /// Type: frosted glass text field with pinching clear droplet and damped error shake.
    pub fn glass_input(
        &mut self,
        id: u64,
        state: &mut GlassInputState,
        options: GlassInputOptions<'_>,
    ) -> Response {
        let h = options.size.height();
        let has_err = state.error.is_some();
        let err_t = self
            .animate_spring(
                id,
                248,
                f32::from(has_err),
                f32::from(has_err),
                options.tempo.spring(Spring::from_omega_zeta(22.0, 0.85)),
            )
            .value
            .clamp(0.0, 1.0);
        let bounds = self.allocate(h + 22.0 * err_t);
        self.glass_input_at(id, bounds, state, options, err_t)
    }

    fn glass_input_at(
        &mut self,
        id: u64,
        bounds: Rect,
        state: &mut GlassInputState,
        options: GlassInputOptions<'_>,
        err_t: f32,
    ) -> Response {
        let tokens = self.glass_tokens();
        let h = options.size.height();
        let trigger_shake = state.shake_pending;
        state.shake_pending = false;
        let shake_x = self.animate_shake(id, 249, trigger_shake, 9.0, 6.5, 9.0);

        let show_clear = options.clearable && !state.value.is_empty() && options.enabled;
        let pinch_t = self
            .animate_spring(
                id,
                250,
                f32::from(show_clear),
                f32::from(show_clear),
                options.tempo.spring(Spring::from_omega_zeta(20.0, 0.74)),
            )
            .value
            .clamp(0.0, 1.0);

        let drop_d = (h - 6.0).max(24.0);
        let gap = 8.0 * pinch_t;
        let field_w = (bounds.width - (drop_d + 8.0) * pinch_t).max(80.0);
        let field_rect = Rect {
            x: bounds.x + shake_x,
            y: bounds.y,
            width: field_w,
            height: h,
        };

        let response = self.interact(id, field_rect, options.enabled);
        if response.focused && !self.key_consumed {
            if let Some(key) = self.input.key {
                if key.pressed {
                    match key.key {
                        Key::Character('\u{8}') => {
                            state.value.pop();
                            self.key_consumed = true;
                        }
                        Key::Character(c) if !c.is_control() => {
                            state.value.push(c);
                            self.key_consumed = true;
                        }
                        _ => {}
                    }
                }
            }
        }

        let bg = self.ui.theme.background;
        let is_light = (0.2126 * bg.0 as f32 + 0.7152 * bg.1 as f32 + 0.0722 * bg.2 as f32) > 128.0;
        let field_tint = options.tint.unwrap_or(if is_light {
            Color(255, 255, 255, 255)
        } else {
            Color(0, 0, 0, 255)
        });
        let mut lens = self.build_glass_lens(
            field_rect,
            GlassSurface {
                material: GlassMaterial::Clear,
                tint: Some(field_tint),
                radius: h * 0.5,
                frost: 0.60,
                strength: 1.0,
                elevation: 0.95,
                pointer_glow: self.input.pointer.filter(|p| field_rect.contains(*p)),
                glow_amount: if response.focused { 0.25 } else { 0.0 },
                enabled: response.enabled,
            },
        );
        lens.fresnel = 0.0;
        lens.rim = 0.0;
        lens.inner = 0.0;
        lens.reflection = 0.0;
        lens.shadow = 0.0;
        lens.border = if state.error.is_some() {
            tokens.danger
        } else if is_light {
            Color(0, 0, 0, 255)
        } else {
            Color(255, 255, 255, 255)
        };
        lens.border_width = 0.3;
        lens.border_alpha = if is_light { 0.08 } else { 0.79 };
        // Clear droplet pinches off the trailing end as one unified SDF glass body (`uDrop`).
        let mut clear_rect = None;
        if pinch_t > 0.04 {
            let drop_r = drop_d * 0.5;
            let drop_cx_rel = field_rect.width * 0.5 + gap + drop_r;
            let s1 = (pinch_t / 0.15).clamp(0.0, 1.0);
            let s2 = 1.0 - ((pinch_t - 0.8) / 0.2).clamp(0.0, 1.0);
            let k = (h * 0.34 * s1 * s2).max(2.0);
            lens.droplet = [drop_cx_rel, drop_r * pinch_t, k];
            let dr = Rect {
                x: field_rect.x + field_rect.width + gap,
                y: field_rect.y + (h - drop_d) * 0.5,
                width: drop_d,
                height: drop_d,
            };
            clear_rect = Some(dr);
        }
        self.paint_glass_lens(lens);

        if let Some(drop_rect) = clear_rect {
            let cresp = self.interact(id.wrapping_add(13_000), drop_rect, pinch_t > 0.5 && options.enabled);
            if cresp.clicked {
                state.value.clear();
            }
            self.styled_text(
                drop_rect,
                "×",
                tokens.text.opacity(pinch_t),
                TextStyle {
                    size: 15.0,
                    weight: 600,
                    align: 1,
                    ..TextStyle::default()
                },
            );
            self.semantic(cresp, Role::Button, "Clear", false, None, None, None);
        }

        let text = if state.value.is_empty() {
            options.placeholder
        } else {
            &state.value
        };
        let fg = if state.value.is_empty() {
            tokens.text_muted
        } else {
            tokens.text
        };
        self.styled_text(
            field_rect,
            text,
            if response.enabled { fg } else { fg.opacity(0.45) },
            TextStyle {
                size: 14.0,
                weight: 400,
                align: 0,
                padding: 16.0,
                ..TextStyle::default()
            },
        );

        let now = self.input.time;
        let reduced = self.reduced_motion();
        // Auto-hide error pill after `INPUT_ERROR.hideAfter = 2000ms`, then exit over `300ms` (y: -20, scale: 1.4, fade).
        if state.error.is_some() {
            let shown_at = *state.error_shown_at.get_or_insert(now);
            if state.error_leaving_at.is_none() && (now - shown_at) >= 2.0 {
                state.error_leaving_at = Some(now);
            }
            if let Some(lt) = state.error_leaving_at {
                if reduced || (now - lt) >= 0.30 {
                    state.clear_error();
                } else {
                    self.request_animation();
                }
            } else if !reduced {
                self.request_animation();
            }
        }
        if let Some(err) = &state.error {
            let (leave_alpha, leave_y, leave_scale) = if let Some(lt) = state.error_leaving_at {
                let p = ((now - lt) / 0.30).clamp(0.0, 1.0) as f32;
                let ease = 1.0 - (1.0 - p) * (1.0 - p);
                ((1.0 - ease).clamp(0.0, 1.0), -20.0 * ease, 1.0 + 0.4 * ease)
            } else {
                (1.0, 0.0, 1.0)
            };
            let alpha = (err_t * leave_alpha).clamp(0.0, 1.0);
            if alpha > 0.02 {
                let err_style = TextStyle {
                    size: 12.0,
                    weight: 500,
                    align: 1,
                    ..TextStyle::default()
                };
                let pill_w = (self.text_width(err, err_style) + 28.0).min(bounds.width);
                let pill_h = 28.0;
                let err_rect = Rect {
                    x: bounds.x + (bounds.width - pill_w) * 0.5,
                    y: bounds.y + h + 8.0 + (1.0 - err_t) * 6.0 + leave_y,
                    width: pill_w,
                    height: pill_h,
                };
                let pivot = [err_rect.x + err_rect.width * 0.5, err_rect.y + err_rect.height * 0.5];
                if (leave_scale - 1.0).abs() > 0.002 {
                    self.push_transform(pivot, [0.0, 0.0], [leave_scale, leave_scale], 0.0);
                }
                self.commands.push(crate::DrawCommand::RoundedRect {
                    bounds: err_rect,
                    radius: pill_h * 0.5,
                    color: Color(64, 24, 26, (210.0 * alpha).round() as u8),
                });
                self.styled_text(
                    err_rect,
                    err,
                    Color(252, 165, 165, 255).opacity(alpha),
                    err_style,
                );
                if (leave_scale - 1.0).abs() > 0.002 {
                    self.pop_transform();
                }
            }
        }

        self.focus_ring(response);
        self.semantic(response, Role::TextField, options.placeholder, false, None, None, None);
        response
    }
}
