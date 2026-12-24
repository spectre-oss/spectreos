//! `GlassActionButton` (Merge) — async action button whose trailing arrow droplet melts into
//! the body when pressed and stays merged through `Pending` → `Done`.
//! Ported from bilalgursen/liquid-glass (`glass-action-button.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, DrawCommand, Frame, Rect, Response, Role, Spring, TextStyle,
    systems::liquid_glass::{
        layer::GlassSurface,
        tokens::{GlassMaterial, GlassTempo},
    },
};

/// Lifecycle state of a `GlassActionButton`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassActionState {
    #[default]
    Idle,
    Pending,
    Done,
}

/// Configuration for `GlassActionButton`.
#[derive(Clone, Copy, Debug)]
pub struct GlassActionButtonOptions<'a> {
    pub idle_label: &'a str,
    pub pending_label: &'a str,
    pub done_label: &'a str,
    pub material: GlassMaterial,
    pub tint: Option<Color>,
    pub enabled: bool,
    /// When `true`, renders an upward arrow (`↑`) in the trailing droplet instead of `→`.
    pub arrow_up: bool,
    pub tempo: GlassTempo,
}

impl Default for GlassActionButtonOptions<'_> {
    fn default() -> Self {
        Self {
            idle_label: "Deploy",
            pending_label: "Deploying…",
            done_label: "Deployed ✓",
            material: GlassMaterial::Tinted,
            tint: None,
            enabled: true,
            arrow_up: false,
            tempo: GlassTempo::Default,
        }
    }
}

impl Frame<'_> {
    /// Merge: async action button with a separate trailing arrow droplet that melts into the body
    /// on press/pending/done via a gooey cohesion bridge.
    pub fn glass_action_button(
        &mut self,
        id: u64,
        state: GlassActionState,
        options: GlassActionButtonOptions<'_>,
    ) -> Response {
        let bounds = self.allocate(44.0);
        self.glass_action_button_at(id, bounds, state, options)
    }

    pub fn glass_action_button_at(
        &mut self,
        id: u64,
        bounds: Rect,
        state: GlassActionState,
        options: GlassActionButtonOptions<'_>,
    ) -> Response {
        let tokens = self.glass_tokens();
        let h = bounds.height.max(24.0);
        let smoothstep = |a: f32, b: f32, x: f32| -> f32 {
            let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;

        // Exact upstream `glass-action-button.tsx` geometry & label metrics:
        // left pad = 24px (lg) / 20px (md) / 16px (sm), apart = 1.625*h, merged = 0.875*h.
        let pad_left = h * 0.5;
        let apart_slot = h * 1.625;
        let merged_slot = h * 0.875;
        let label = match state {
            GlassActionState::Idle => options.idle_label,
            GlassActionState::Pending => options.pending_label,
            GlassActionState::Done => options.done_label,
        };
        let text_style = TextStyle {
            size: if h >= 46.0 { 15.0 } else if h >= 38.0 { 14.0 } else { 13.0 },
            weight: 600,
            align: 0,
            ..TextStyle::default()
        };
        let label_w = self.ui.text_metrics.width(label, text_style);
        let is_apart_state = state == GlassActionState::Idle;
        let target_w = (pad_left + label_w + if is_apart_state { apart_slot } else { merged_slot })
            .max(h * 1.8)
            .min(bounds.width.max(pad_left + label_w + apart_slot));

        // Smooth width transition matching CSS `duration-300 ease-[cubic-bezier(.2,.8,.2,1)]`.
        let w = self
            .animate_spring(
                id,
                220,
                target_w,
                target_w,
                options.tempo.spring(Spring::from_omega_zeta(16.0, 0.92)),
            )
            .value
            .max(h * 1.5);

        let host_cx = bounds.x + bounds.width * 0.5;
        let host_cy = bounds.y + bounds.height * 0.5;
        let host_rect = Rect {
            x: host_cx - w * 0.5,
            y: host_cy - h * 0.5,
            width: w,
            height: h,
        };

        let interactive = options.enabled && state != GlassActionState::Pending;
        let response = self.interact(id, host_rect, interactive);

        // Exact upstream `SPRINGS.dropletIn` (omega=13, zeta=0.7) vs `SPRINGS.dropletOut` (omega=5, zeta=0.72).
        // `drop` is 1.0 when apart, 0.0 when merged (also melts in on pointer press while idle!).
        let drop_target = if state == GlassActionState::Idle && !response.pressed {
            1.0
        } else {
            0.0
        };
        let drop_spring = if drop_target < 0.5 {
            options.tempo.spring(Spring::from_omega_zeta(13.0, 0.70))
        } else {
            options.tempo.spring(Spring::from_omega_zeta(5.0, 0.72))
        };
        let drop_sample = self.animate_spring(id, 221, drop_target, drop_target, drop_spring);
        let t = drop_sample.value.clamp(0.0, 1.06);
        let closing = self
            .animate_spring(
                id,
                223,
                if drop_target < 0.5 { 1.0 } else { 0.0 },
                if drop_target < 0.5 { 1.0 } else { 0.0 },
                options.tempo.spring(Spring::from_omega_zeta(18.0, 1.0)),
            )
            .value
            .clamp(0.0, 1.0);

        // Success swell pulse (`pulse` in glass-layer.tsx) & checkmark draw-in (`CHECK = 0.54s`).
        let done_t = self
            .animate_spring(
                id,
                224,
                f32::from(state == GlassActionState::Done),
                f32::from(state == GlassActionState::Done),
                options.tempo.spring(Spring::from_omega_zeta(11.0, 0.78)),
            )
            .value
            .clamp(0.0, 1.0);
        let success_pulse = if state == GlassActionState::Done {
            (done_t * std::f32::consts::PI).sin().max(0.0) * 0.85
        } else {
            0.0
        };

        // Exact upstream hover/press springs (`HOVER_X`, `HOVER_Y`, `PRESS`, `HOVER_GROW = 0.08`, `PRESS_SCALE = 1.08`).
        let grow_x = self
            .animate_spring(
                id,
                210,
                f32::from(response.hovered),
                0.0,
                options.tempo.spring(Spring::LIQUID_HOVER_X),
            )
            .value;
        let grow_y = self
            .animate_spring(
                id,
                211,
                f32::from(response.hovered),
                0.0,
                options.tempo.spring(Spring::LIQUID_HOVER_Y),
            )
            .value;
        let press_raw = self
            .animate_spring(
                id,
                212,
                if response.pressed { 1.0 } else { success_pulse },
                0.0,
                options.tempo.spring(Spring::LIQUID_PRESS),
            )
            .value;
        let p = press_raw.clamp(-0.12, 1.15);
        let k_scale = lerp(1.0, 1.08, p);
        let grow = h * 0.08;

        // EXACT `glass-layer.tsx` lines 843–946 droplet separation & merge equations:
        //   DROPLET_GAP = 0.25
        //   pull  = h * (1 + DROPLET_GAP) * t
        //   hx    = (w/2 - pull/2) * k + grow * growX
        //   hy    = (h/2) * k + grow * growY
        //   bodyX = (-pull/2) * k
        //   dropX = (w/2 - h/2) * k + grow * lerp(growX - growY, growX * 0.5, smooth(0, 0.15, t))
        //   bridge = h * 0.34 * smooth(0, 0.15, t) * (1 - smooth(0.8, 1, t))
        //   dip    = hypot(hy, pull * k / 2) - hy
        //   bridgeK = lerp(bridge, min(bridge, 4 * dip), closing)
        const DROPLET_GAP: f32 = 0.25;
        let pull = h * (1.0 + DROPLET_GAP) * t;
        let hx = ((w * 0.5 - pull * 0.5) * k_scale + grow * grow_x).max(h * 0.35);
        let hy = ((h * 0.5) * k_scale + grow * grow_y).max(4.0);
        let body_x = (-pull * 0.5) * k_scale;
        let drop_x = (w * 0.5 - h * 0.5) * k_scale
            + grow * lerp(grow_x - grow_y, grow_x * 0.5, smoothstep(0.0, 0.15, t));
        let bridge = h * 0.34 * smoothstep(0.0, 0.15, t) * (1.0 - smoothstep(0.8, 1.0, t));
        let dip = hy.hypot((pull * k_scale) * 0.5) - hy;
        let bridge_k = lerp(bridge, bridge.min(4.0 * dip), closing).max(0.0);

        // Smoothly interpolate tint color (e.g., white -> vivid #30d158 green over ~300ms).
        let target_tint = match state {
            GlassActionState::Done => options.tint.unwrap_or(tokens.success),
            _ => options.tint.unwrap_or(tokens.accent),
        };
        let color_spring = options.tempo.spring(Spring::from_omega_zeta(14.0, 1.0));
        let cr = self.animate_spring(id, 225, target_tint.0 as f32, target_tint.0 as f32, color_spring).value.clamp(0.0, 255.0) as u8;
        let cg = self.animate_spring(id, 226, target_tint.1 as f32, target_tint.1 as f32, color_spring).value.clamp(0.0, 255.0) as u8;
        let cb = self.animate_spring(id, 227, target_tint.2 as f32, target_tint.2 as f32, color_spring).value.clamp(0.0, 255.0) as u8;
        let anim_tint = Color(cr, cg, cb, 255);

        let lens_bounds = Rect {
            x: host_cx - hx,
            y: host_cy - hy,
            width: hx * 2.0,
            height: hy * 2.0,
        };
        let surface = GlassSurface {
            material: options.material,
            tint: Some(anim_tint),
            radius: hy,
            frost: 0.10,
            strength: 1.0,
            elevation: 1.0 + 0.5 * p.max(0.0),
            pointer_glow: self.input.pointer.filter(|pt| host_rect.contains(*pt)),
            glow_amount: if response.pressed { 0.85 } else if response.hovered { 0.35 } else { success_pulse * 0.5 },
            enabled: options.enabled,
        };

        let click_glow = self
            .animate_spring(
                id,
                228,
                if response.pressed || state == GlassActionState::Pending { 1.0 } else { 0.0 },
                0.0,
                options.tempo.spring(Spring::from_omega_zeta(6.5, 1.0)),
            )
            .value
            .clamp(0.0, 1.0);
        // Peak flash right after press/merge, decaying smoothly during pending.
        let flash_env = if state == GlassActionState::Pending {
            let elapsed = self.animate_elapsed(id, 229) as f32;
            (-elapsed * 3.2).exp().clamp(0.0, 1.0)
        } else {
            f32::from(response.pressed)
        };
        let total_glow = (click_glow * flash_env * 0.85).max(success_pulse * 0.5);

        let mut lens = self.build_glass_lens(lens_bounds, surface);
        lens.body_x = body_x;
        if total_glow > 0.01 {
            lens.glow = [0.0, 0.0, (hx * 2.0).max(48.0), total_glow];
        }
        if t > 0.001 {
            lens.droplet = [drop_x, hy, bridge_k];
        }
        self.paint_glass_lens(lens);

        let fg_base = match options.material {
            GlassMaterial::Tinted => {
                let lum = 0.2126 * anim_tint.0 as f32 + 0.7152 * anim_tint.1 as f32 + 0.0722 * anim_tint.2 as f32;
                if lum > 140.0 {
                    Color(14, 14, 18, 255)
                } else {
                    Color(255, 255, 255, 255)
                }
            }
            _ => tokens.text,
        };
        let fg = if options.enabled { fg_base } else { fg_base.opacity(0.45) };

        // Label sits at the left end of the pill (`pad_left` inset from left edge of `host_rect`).
        let label_rect = Rect {
            x: host_rect.x + pad_left,
            y: host_rect.y,
            width: (w - pad_left - merged_slot * 0.5).max(16.0),
            height: h,
        };
        self.styled_text(label_rect, label, fg, text_style);

        // Right-end icon slot: stays centered in the droplet (`drop_x`), shifting `-3px` inward when merged!
        let merged_shift = -3.0 * (1.0 - t.clamp(0.0, 1.0));
        let icx = host_cx + drop_x + merged_shift;
        let icy = host_cy;

        match state {
            GlassActionState::Idle => {
                if options.arrow_up {
                    self.commands.push(DrawCommand::Line {
                        from: [icx, icy + 5.5],
                        to: [icx, icy - 5.5],
                        width: 2.0,
                        color: fg,
                    });
                    self.commands.push(DrawCommand::Polyline {
                        points: [[icx - 4.5, icy - 1.0], [icx, icy - 5.5], [icx + 4.5, icy - 1.0]],
                        count: 3,
                        width: 2.0,
                        color: fg,
                    });
                } else {
                    self.commands.push(DrawCommand::Line {
                        from: [icx - 5.5, icy],
                        to: [icx + 5.5, icy],
                        width: 2.0,
                        color: fg,
                    });
                    self.commands.push(DrawCommand::Polyline {
                        points: [[icx + 1.0, icy - 4.5], [icx + 5.5, icy], [icx + 1.0, icy + 4.5]],
                        count: 3,
                        width: 2.0,
                        color: fg,
                    });
                }
            }
            GlassActionState::Pending => {
                let phase = (self.animate_elapsed(id, 222) * 5.8) as f32;
                let r = 7.0;
                self.commands.push(DrawCommand::Arc {
                    bounds: Rect { x: icx - r, y: icy - r, width: r * 2.0, height: r * 2.0 },
                    start: phase,
                    sweep: std::f32::consts::PI * 1.4,
                    stroke: 2.1,
                    color: fg,
                    rounded: true,
                });
            }
            GlassActionState::Done => {
                // Progressive checkmark stroke draw-in matching `d="M4.5 12.75l6 6 9-13.5"`.
                let p1 = [icx - 5.5, icy + 0.3];
                let p2 = [icx - 1.2, icy + 4.6];
                let p3 = [icx + 5.8, icy - 4.6];
                let draw_p = (done_t * 1.35).clamp(0.0, 1.0);
                if draw_p <= 0.42 {
                    let u = draw_p / 0.42;
                    let mid = [lerp(p1[0], p2[0], u), lerp(p1[1], p2[1], u)];
                    self.commands.push(DrawCommand::Line { from: p1, to: mid, width: 2.2, color: fg });
                } else {
                    let u = (draw_p - 0.42) / 0.58;
                    let end = [lerp(p2[0], p3[0], u), lerp(p2[1], p3[1], u)];
                    self.commands.push(DrawCommand::Polyline {
                        points: [p1, p2, end],
                        count: 3,
                        width: 2.2,
                        color: fg,
                    });
                }
            }
        }

        self.focus_ring(response);
        self.semantic(response, Role::Button, label, state == GlassActionState::Done, None, None, None);
        response
    }
}
