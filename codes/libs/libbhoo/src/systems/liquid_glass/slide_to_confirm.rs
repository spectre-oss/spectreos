//! `GlassSlideToConfirm` (Drag) — slide-to-confirm track whose glass thumb commits at the end
//! or springs back when released early.
//! Ported from bilalgursen/liquid-glass (`glass-slide-to-confirm.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, DrawCommand, Frame, Key, Rect, Response, Role, Spring, TextStyle,
    systems::liquid_glass::{
        layer::GlassSurface,
        tokens::{GlassMaterial, GlassTempo},
    },
};

/// State machine for `GlassSlideToConfirm`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassSlideState {
    #[default]
    Idle,
    Dragging,
    Pending,
    Done,
}

/// Size preset for `GlassSlideToConfirm`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassSlideSize {
    Compact,
    #[default]
    Default,
    ExtraLarge,
}

impl GlassSlideSize {
    pub fn height(self) -> f32 {
        match self {
            Self::Compact => 44.0,
            Self::Default => 54.0,
            Self::ExtraLarge => 96.0,
        }
    }
}

/// Caller-owned state for `GlassSlideToConfirm`.
#[derive(Clone, Copy, Debug, Default)]
pub struct GlassSlideToConfirmState {
    pub state: GlassSlideState,
    /// Current normalized drag progress `[0.0, 1.0]`.
    pub progress: f32,
    drag_grab_offset: f32,
}

impl GlassSlideToConfirmState {
    pub fn reset(&mut self) {
        self.state = GlassSlideState::Idle;
        self.progress = 0.0;
        self.drag_grab_offset = 0.0;
    }
    pub fn mark_done(&mut self) {
        self.state = GlassSlideState::Done;
        self.progress = 1.0;
    }
}

/// Configuration for `GlassSlideToConfirm`.
#[derive(Clone, Copy, Debug)]
pub struct GlassSlideToConfirmOptions<'a> {
    pub idle_label: &'a str,
    pub pending_label: &'a str,
    pub done_label: &'a str,
    pub size: GlassSlideSize,
    pub tint: Option<Color>,
    /// Commit threshold in `[0.5, 0.98]` (default `0.86`).
    pub threshold: f32,
    pub enabled: bool,
    pub tempo: GlassTempo,
}

impl Default for GlassSlideToConfirmOptions<'_> {
    fn default() -> Self {
        Self {
            idle_label: "Slide to confirm",
            pending_label: "Sending…",
            done_label: "Sent ✓",
            size: GlassSlideSize::Default,
            tint: None,
            threshold: 0.86,
            enabled: true,
            tempo: GlassTempo::Default,
        }
    }
}

impl Frame<'_> {
    /// Drag: slide-to-confirm track. Returns `(Response, confirmed_this_frame)`.
    pub fn glass_slide_to_confirm(
        &mut self,
        id: u64,
        slide: &mut GlassSlideToConfirmState,
        options: GlassSlideToConfirmOptions<'_>,
    ) -> (Response, bool) {
        let bounds = self.allocate(options.size.height());
        self.glass_slide_to_confirm_at(id, bounds, slide, options)
    }

    pub fn glass_slide_to_confirm_at(
        &mut self,
        id: u64,
        bounds: Rect,
        slide: &mut GlassSlideToConfirmState,
        options: GlassSlideToConfirmOptions<'_>,
    ) -> (Response, bool) {
        let interactive = options.enabled && matches!(slide.state, GlassSlideState::Idle | GlassSlideState::Dragging);
        let tokens = self.glass_tokens();
        let inset = 4.0;
        let thumb_h = (bounds.height - inset * 2.0).max(12.0);
        let thumb_w = if options.size == GlassSlideSize::ExtraLarge {
            thumb_h.min(bounds.width * 0.45)
        } else {
            (thumb_h * 1.25).min(bounds.width * 0.45)
        };
        let travel = (bounds.width - inset * 2.0 - thumb_w).max(1.0);
        let thumb_x = bounds.x + inset + slide.progress * travel;
        let hit = Rect { x: thumb_x - 10.0, width: thumb_w + 20.0, ..bounds }.intersect(bounds);
        let response = self.interact(id, hit, interactive);
        let mut confirmed = false;

        if interactive {
            if response.pressed {
                if let Some(ptr) = self.input.pointer {
                    if slide.state != GlassSlideState::Dragging {
                        slide.state = GlassSlideState::Dragging;
                        let thumb_x = bounds.x + inset + slide.progress * travel;
                        slide.drag_grab_offset = ptr[0] - thumb_x;
                    }
                    let raw = (ptr[0] - bounds.x - inset - slide.drag_grab_offset) / travel;
                    slide.progress = raw.clamp(0.0, 1.0);
                }
            } else if slide.state == GlassSlideState::Dragging {
                if !self.input.cancelled && !self.input.blurred && slide.progress >= options.threshold.clamp(0.5, 0.98) {
                    slide.state = GlassSlideState::Pending;
                    slide.progress = 1.0;
                    confirmed = true;
                } else {
                    slide.state = GlassSlideState::Idle;
                    slide.progress = 0.0;
                }
            }
            if response.focused && !self.key_consumed {
                if let Some(key) = self.input.key {
                    if key.pressed && matches!(key.key, Key::Enter | Key::Space) {
                        slide.state = GlassSlideState::Pending;
                        slide.progress = 1.0;
                        confirmed = true;
                        self.key_consumed = true;
                    }
                }
            }
        }

        let locked = matches!(slide.state, GlassSlideState::Pending | GlassSlideState::Done);
        let collapse = self.animate_spring(id, 230, if locked { 1.0 } else { 0.0 }, 0.0,
            options.tempo.spring(Spring::from_omega_zeta(12.2, 1.0))).value.clamp(0.0, 1.0);
        let target = if locked || collapse > 0.09 { 1.0 } else { slide.progress };
        let spring = if slide.state == GlassSlideState::Dragging {
            Spring::from_omega_zeta(40.0, 1.0)
        } else {
            options.tempo.spring(Spring::from_omega_zeta(22.0, 0.75))
        };
        let p = self.animate_spring(id, 229, target, 0.0, spring).value.clamp(0.0, 1.0);
        let success = self.animate_spring(id, 231,
            if slide.state == GlassSlideState::Done && collapse > 0.99 { 1.0 } else { 0.0 },
            0.0, Spring::from_omega_zeta(20.0, 1.0)).value.clamp(0.0, 1.0);
        let off = collapse * travel;
        let track_col = Color(255, 255, 255, 22); // dark translucent track matching upstream
        self.commands.push(DrawCommand::RoundedRect {
            bounds: Rect { x: bounds.x + off, width: bounds.width - off, ..bounds },
            radius: bounds.height * 0.5,
            color: track_col.opacity(1.0 - success),
        });
        let fill_travel = ((p - collapse) * travel).max(0.0);
        if fill_travel > 0.0 {
            self.commands.push(DrawCommand::RoundedRect {
                bounds: Rect { x: bounds.x + inset + off, y: bounds.y + inset,
                    width: thumb_w + fill_travel, height: thumb_h },
                radius: thumb_h * 0.5,
                color: options.tint.unwrap_or(tokens.accent).opacity((fill_travel / 6.0).min(1.0)),
            });
        }

        let label = match slide.state {
            GlassSlideState::Idle | GlassSlideState::Dragging => options.idle_label,
            GlassSlideState::Pending => options.pending_label,
            GlassSlideState::Done => options.done_label,
        };
        let label_alpha = ((1.0 - 0.7 * p) * (1.0 - (collapse * 3.0).clamp(0.0, 1.0))).clamp(0.0, 1.0);
        let label_bounds = Rect {
            x: bounds.x + thumb_w + inset + 12.0 * p,
            y: bounds.y,
            width: (bounds.width - thumb_w - inset).max(0.0),
            height: bounds.height,
        };
        self.styled_text(
            if locked { Rect { x: bounds.x + off - 108.0, width: 108.0, ..bounds } } else { label_bounds },
            label,
            tokens.text.opacity(if locked { ((collapse - 0.5) * 2.0).clamp(0.0, 1.0) } else { label_alpha * 0.55 }),
            TextStyle {
                size: if options.size == GlassSlideSize::ExtraLarge { 20.0 } else { 14.0 },
                weight: 500,
                align: 1,
                padding: 16.0,
                ..TextStyle::default()
            },
        );
        if !locked {
            let phase = ((self.input.time as f32 / 2.0) % 1.0).clamp(0.0, 1.0);
            let band_x = label_bounds.x + label_bounds.width * (phase * 1.5 - 0.25);
            self.commands.push(DrawCommand::PushClip(Rect {
                x: band_x,
                y: label_bounds.y,
                width: 18.0,
                height: label_bounds.height,
            }));
            self.styled_text(label_bounds, label, tokens.text.opacity(label_alpha), TextStyle {
                size: if options.size == GlassSlideSize::ExtraLarge { 20.0 } else { 14.0 },
                weight: 500,
                align: 1,
                padding: 16.0,
                ..TextStyle::default()
            });
            self.commands.push(DrawCommand::PopClip);
        }

        // Glass thumb.
        {
            let moving = response.pressed || slide.state == GlassSlideState::Dragging || (target - p).abs() * travel > thumb_h * 0.06;
            let press = self.animate_spring(id, 233, f32::from(moving), 0.0,
                options.tempo.spring(Spring::LIQUID_PRESS)).value;
            let swell = 0.12 * press.clamp(-0.12, 1.15);
            let clear = press.clamp(0.0, 1.0);
            let thumb_rect = Rect {
                x: bounds.x + inset + travel * p - thumb_w * swell * 0.5,
                y: bounds.y + inset - thumb_h * swell * 0.5,
                width: thumb_w * (1.0 + swell),
                height: thumb_h * (1.0 + swell),
            };
            let mut lens = self.build_glass_lens(
                thumb_rect,
                GlassSurface {
                    material: GlassMaterial::Clear,
                    tint: Some(Color(255, 255, 255, 255).mix(options.tint.unwrap_or(tokens.accent), success)),
                    radius: thumb_rect.height * 0.5,
                    frost: 1.0 - clear,
                    strength: 1.0,
                    elevation: 0.85 + 0.85 * clear,
                    pointer_glow: None,
                    glow_amount: 0.0,
                    enabled: options.enabled,
                },
            );
            // The upstream thumb uses 80 design units across; the renderer uses 120.
            let optics_scale = 1.5 / (1.0 + swell);
            lens.shadow = 0.12 * (0.55 + 0.45 * clear);
            lens.shadow_softness = 34.0 * 0.9 * (0.6 + 0.4 * clear) * optics_scale;
            lens.shadow_offset = 22.0 * 0.9 * (0.5 + 0.5 * clear) * optics_scale;
            lens.bevel = (33.6 + (55.8 - 33.6) * clear) * optics_scale;
            lens.edge_clear = 0.0;
            lens.frost = 1.0 - clear;
            self.paint_glass_lens(lens);
            if !locked && clear < 1.0 {
                self.commands.push(DrawCommand::RoundedRect {
                    bounds: thumb_rect,
                    radius: thumb_h * 0.5,
                    color: Color(255, 255, 255, 170).opacity(1.0 - clear),
                });
            }
            let cx = thumb_rect.x + thumb_rect.width * 0.5;
            let cy = thumb_rect.y + thumb_rect.height * 0.5;
            if slide.state == GlassSlideState::Pending && collapse > 0.6 {
                let phase = (self.animate_elapsed(id, 232) * 6.0) as f32;
                let sr = if options.size == GlassSlideSize::ExtraLarge { 12.0 } else { 8.0 };
                let sw = if options.size == GlassSlideSize::ExtraLarge { 2.75 } else { 2.25 };
                self.commands.push(DrawCommand::Arc {
                    bounds: Rect { x: cx - sr, y: cy - sr, width: sr * 2.0, height: sr * 2.0 },
                    start: phase, sweep: 4.5, stroke: sw, rounded: true,
                    color: Color(23, 23, 23, 255),
                });
            } else {
                // Upstream 24-unit chevron and check share a single morphing path.
                let unit = if options.size == GlassSlideSize::ExtraLarge { 32.0 } else { 18.0 } / 24.0;
                let point = |x: f32, y: f32, end_x: f32, end_y: f32| [
                    cx + (x + (end_x - x) * success - 12.0) * unit,
                    cy + (y + (end_y - y) * success - 12.0) * unit,
                ];
                self.commands.push(DrawCommand::Polyline {
                    points: [point(9.5, 5.5, 4.5, 12.75), point(16.0, 12.0, 10.5, 18.75),
                             point(9.5, 18.5, 19.5, 5.25)],
                    count: 3, width: 2.25 * unit,
                    color: if slide.state == GlassSlideState::Dragging || success > 0.5 {
                        tokens.text
                    } else { Color(23, 23, 23, 255) },
                });
            }
        }

        self.focus_ring(response);
        self.semantic(
            response,
            Role::Slider,
            label,
            slide.state == GlassSlideState::Done,
            None,
            Some(p),
            Some([0.0, 1.0]),
        );
        (response, confirmed)
    }
}
