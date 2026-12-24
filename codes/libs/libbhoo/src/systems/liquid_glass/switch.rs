//! `Switch` (Flip) — on/off switch whose knob swells into clear glass as it crosses the track.
//! Ported from bilalgursen/liquid-glass (`controls/Switch.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use std::cell::RefCell;

use crate::{
    Color, DrawCommand, Frame, Rect, Response, Role, Spring, TextStyle,
    systems::liquid_glass::{
        layer::GlassSurface,
        tokens::{GlassMaterial, GlassOptics, GlassTempo, pressed_lens},
    },
};

#[derive(Clone, Copy, Debug, Default)]
struct SwitchDrag {
    id: u64,
    active: bool,
    start_x: f32,
    start_pos: f32,
    moved: bool,
    drag_pos: f32,
    trail: [(f64, f32); 8],
    trail_len: usize,
}

impl SwitchDrag {
    fn push(&mut self, t: f64, x: f32) {
        if self.trail_len < 8 {
            self.trail[self.trail_len] = (t, x);
            self.trail_len += 1;
        } else {
            self.trail.copy_within(1..8, 0);
            self.trail[7] = (t, x);
        }
        // Keep samples within `FLICK.window = 80ms` (while preserving at least 2 points).
        while self.trail_len > 2 && (t - self.trail[0].0) > 0.080 {
            self.trail.copy_within(1..self.trail_len, 0);
            self.trail_len -= 1;
        }
    }

    fn flick_speed_px_per_ms(&self, now: f64, cur_x: f32) -> f32 {
        if self.trail_len == 0 {
            return 0.0;
        }
        let (t0, x0) = self.trail[0];
        let span_ms = ((now - t0) * 1000.0) as f32;
        if span_ms > 0.0 && span_ms <= 160.0 {
            (cur_x - x0) / span_ms
        } else {
            0.0
        }
    }
}

thread_local! {
    static SWITCH_DRAG: RefCell<SwitchDrag> = RefCell::new(SwitchDrag::default());
}

/// Options for Liquid Glass `Switch`.
#[derive(Clone, Copy, Debug)]
pub struct GlassSwitchOptions {
    pub accent: Option<Color>,
    pub enabled: bool,
    pub tempo: GlassTempo,
}

impl Default for GlassSwitchOptions {
    fn default() -> Self {
        Self {
            accent: None,
            enabled: true,
            tempo: GlassTempo::Default,
        }
    }
}

impl Frame<'_> {
    /// Flip: Liquid Glass switch whose knob swells into clear glass with velocity stretch.
    pub fn glass_switch(
        &mut self,
        id: u64,
        label: &str,
        checked: &mut bool,
        options: GlassSwitchOptions,
    ) -> Response {
        let bounds = self.allocate(38.0);
        self.glass_switch_at(id, bounds, label, checked, options)
    }

    pub fn glass_switch_at(
        &mut self,
        id: u64,
        bounds: Rect,
        label: &str,
        checked: &mut bool,
        options: GlassSwitchOptions,
    ) -> Response {
        let response = self.interact(id, bounds, options.enabled);
        let tokens = self.glass_tokens();
        // Exact upstream Switch.tsx proportions: TRACK 137x60, KNOB 81x51, PAD 4.5, md height 28px.
        let unit: f32 = 28.0 / 60.0;
        let track_w = 137.0 * unit;
        let track_h = 28.0;
        let pad = 4.5 * unit;
        let rest_w = 81.0 * unit;
        let rest_h = 51.0 * unit;
        let lens_scale = 1.55;
        let travel = (track_w - rest_w - pad * 2.0).max(1.0);
        let now = self.time();

        // Pointer drag + flick tracking (exact `Switch.tsx` `onPointerDown/Move/Up`, `FLICK.speed = 0.11 px/ms`).
        let mut drag_pos_opt: Option<f32> = None;
        let mut pointer_handled_release = false;
        let mut is_pressed_drag = false;
        if options.enabled {
            SWITCH_DRAG.with(|cell| {
                let mut d = cell.borrow_mut();
                if self.input.pressed && response.hovered {
                    if let Some(ptr) = self.input.pointer {
                        d.id = id;
                        d.active = true;
                        d.start_x = ptr[0];
                        d.start_pos = f32::from(*checked);
                        d.moved = false;
                        d.drag_pos = d.start_pos;
                        d.trail_len = 0;
                        d.push(now, ptr[0]);
                    }
                }
                if d.active && d.id == id {
                    is_pressed_drag = true;
                    if let Some(ptr) = self.input.pointer {
                        d.push(now, ptr[0]);
                        let dx = ptr[0] - d.start_x;
                        if d.moved || dx.abs() >= 3.0 {
                            d.moved = true;
                            d.drag_pos = (d.start_pos + dx / travel).clamp(0.0, 1.0);
                            drag_pos_opt = Some(d.drag_pos);
                        }
                    }
                    if self.input.cancelled {
                        d.active = false;
                        is_pressed_drag = false;
                        drag_pos_opt = None;
                        pointer_handled_release = true;
                    } else if self.input.released {
                        let cur_x = self.input.pointer.map_or(d.start_x, |p| p[0]);
                        let speed = d.flick_speed_px_per_ms(now, cur_x);
                        let next = if !d.moved {
                            !*checked
                        } else if speed.abs() >= 0.11 {
                            speed > 0.0
                        } else {
                            d.drag_pos > 0.5
                        };
                        *checked = next;
                        d.active = false;
                        is_pressed_drag = false;
                        drag_pos_opt = None;
                        pointer_handled_release = true;
                    }
                }
            });
        }
        // Keyboard / semantic click fallback when not already committed by pointer drag/release.
        if response.clicked && !pointer_handled_release {
            *checked = !*checked;
        }

        let track = Rect {
            x: bounds.x,
            y: bounds.y + (bounds.height - track_h) * 0.5,
            width: track_w,
            height: track_h,
        };

        let pos_target = drag_pos_opt.unwrap_or(f32::from(*checked));
        // Upstream `Switch.tsx`: stiff `ω=40, ζ=1` while dragging, bouncy `ω=15, ζ=0.7` (`1 - knobBounce`) on release.
        let pos_spring = if drag_pos_opt.is_some() {
            Spring::from_omega_zeta(40.0, 1.0)
        } else {
            options.tempo.spring(Spring::from_omega_zeta(15.0, 0.70))
        };
        let travel_sample = self.animate_spring(
            id,
            242,
            pos_target,
            f32::from(*checked),
            pos_spring,
        );
        let pos = travel_sample.value.clamp(0.0, 1.0);
        let travelling = drag_pos_opt.is_none() && (travel_sample.value - f32::from(*checked)).abs() > 0.08;
        let press_target = if response.pressed || is_pressed_drag || travelling { 1.0 } else { 0.0 };
        let press = self
            .animate_spring(
                id,
                243,
                press_target,
                0.0,
                options.tempo.spring(Spring::LIQUID_PRESS),
            )
            .value;

        let accent = options.accent.unwrap_or(tokens.accent);
        let track_color = tokens.track.mix(accent, pos);
        let track_color = if response.enabled {
            track_color
        } else {
            track_color.opacity(0.42)
        };
        self.commands.push(DrawCommand::RoundedRect {
            bounds: track,
            radius: track_h * 0.5,
            color: track_color,
        });

        let lens = pressed_lens(
            press,
            [rest_w, rest_h],
            [rest_w * lens_scale, rest_h * lens_scale],
            1.0,
            GlassOptics::default(),
        );
        let kw = lens.width;
        let kh = lens.height;
        let cx = track.x + pad + rest_w * 0.5 + pos * travel;
        let cy = track.y + track.height * 0.5;
        let knob = Rect {
            x: cx - kw * 0.5,
            y: cy - kh * 0.5,
            width: kw,
            height: kh,
        };
        // Exact Switch.tsx: resting knob stays a WHITE pill in both themes (`frostCenter: '#ffffff'`),
        // clearing into refractive glass as it swells (`press > 0`).
        let mut cmd = self.build_glass_lens(
            knob,
            GlassSurface {
                material: GlassMaterial::Clear,
                tint: Some(Color(255, 255, 255, 255)),
                radius: kh * 0.5,
                frost: lens.frost,
                strength: (1.0 - lens.frost).clamp(0.0, 1.0),
                elevation: 0.7 + 0.9 * press.clamp(0.0, 1.0),
                pointer_glow: Some([cx, cy]),
                glow_amount: 0.25 * (1.0 - lens.frost),
                enabled: response.enabled,
            },
        );
        cmd.refract = 26.0 * (1.0 - lens.frost);
        self.paint_glass_lens(cmd);

        if !label.is_empty() {
            let label_r = Rect {
                x: track.x + track.width + 12.0,
                y: bounds.y,
                width: (bounds.width - track.width - 12.0).max(0.0),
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
                    size: 14.0,
                    weight: 500,
                    align: 0,
                    ..TextStyle::default()
                },
            );
        }

        self.focus_ring(response);
        self.semantic(response, Role::Switch, label, *checked, None, None, None);
        response
    }
}
