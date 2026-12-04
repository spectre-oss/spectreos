//! Shared VSync-animated live wallpaper renderer used by both `spectre-live-wallpaper`
//! (`Layer::Background`) and `spectre-wallpaper` (`Hub` cards and `Preview`).

use bhoo::monet::{MonetScheme, MonetStyle};
use bhoo::timing::Easing;
use bhoo::{Color, Frame, Rect};
use std::f32::consts::{PI, TAU};

/// Lifetime of an interactive tap ripple wave in seconds.
pub const TAP_RIPPLE_DURATION: f64 = 1.35;
const MAX_ACTIVE_RIPPLES: usize = 8;

/// An active touch pulse wave on a live wallpaper canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapRipple {
    /// Normalized canvas coordinates (`0.0..=1.0`, `0.0..=1.0`).
    pub pos: [f32; 2],
    /// Monotonic timestamp (seconds) when the tap occurred.
    pub born_at: f64,
    /// Relative intensity multiplier (`0.0..=1.5`).
    pub strength: f32,
}

impl TapRipple {
    pub fn new(pos: [f32; 2], born_at: f64) -> Self {
        Self {
            pos: [pos[0].clamp(0.0, 1.0), pos[1].clamp(0.0, 1.0)],
            born_at,
            strength: 1.0,
        }
    }

    /// Normalized progress `0.0..=1.0`, or `None` once expired.
    pub fn progress(self, now: f64) -> Option<f32> {
        let age = now - self.born_at;
        if age < 0.0 || age >= TAP_RIPPLE_DURATION {
            None
        } else {
            Some((age / TAP_RIPPLE_DURATION) as f32)
        }
    }
}

/// Smoothed runtime state for an animated live wallpaper surface (parallax, zoom, tap ripples).
#[derive(Clone, Debug)]
pub struct LiveArtState {
    pub x_offset: f32,
    pub target_x_offset: f32,
    pub zoom_out: f32,
    pub target_zoom_out: f32,
    pub tap_ripples: Vec<TapRipple>,
    pub last_tap_seq: u64,
    last_time: Option<f64>,
}

impl Default for LiveArtState {
    fn default() -> Self {
        Self {
            x_offset: 0.5,
            target_x_offset: 0.5,
            zoom_out: 0.0,
            target_zoom_out: 0.0,
            tap_ripples: Vec::new(),
            last_tap_seq: 0,
            last_time: None,
        }
    }
}

impl LiveArtState {
    /// Spawn a new interactive tap ripple at normalized coordinates `pos`.
    pub fn add_tap(&mut self, pos: [f32; 2], now: f64) {
        self.prune_ripples(now);
        if self.tap_ripples.len() >= MAX_ACTIVE_RIPPLES {
            self.tap_ripples.remove(0);
        }
        self.tap_ripples.push(TapRipple::new(pos, now));
    }

    /// Remove expired tap ripples.
    pub fn prune_ripples(&mut self, now: f64) {
        self.tap_ripples
            .retain(|r| r.progress(now).is_some());
    }

    /// Exponentially ease parallax and zoom-out toward their targets and prune expired ripples.
    pub fn step(&mut self, now: f64, reduced_motion: bool) {
        let dt = match self.last_time {
            Some(prev) if now.is_finite() && now >= prev => (now - prev).min(0.1) as f32,
            _ => 0.0,
        };
        if now.is_finite() {
            self.last_time = Some(now);
        }

        if reduced_motion {
            self.x_offset = self.target_x_offset;
            self.zoom_out = self.target_zoom_out;
        } else if dt > 0.0 {
            // Smooth 85ms time constant for launcher page swipes & overview zoom
            let alpha = 1.0 - (-dt / 0.085).exp();
            self.x_offset += (self.target_x_offset - self.x_offset) * alpha;
            self.zoom_out += (self.target_zoom_out - self.zoom_out) * alpha;
        }

        self.prune_ripples(now);
    }

    /// Apply external runtime parameters (from `EngineRuntimeState`), spawning a ripple
    /// whenever `tap_seq` advances.
    pub fn apply_runtime(
        &mut self,
        x_offset: f32,
        zoom_out: f32,
        tap_seq: u64,
        tap_pos: [f32; 2],
        now: f64,
    ) {
        self.target_x_offset = if x_offset.is_finite() {
            x_offset.clamp(0.0, 1.0)
        } else {
            0.5
        };
        self.target_zoom_out = if zoom_out.is_finite() {
            zoom_out.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if self.last_time.is_none() && now.is_finite() {
            self.last_time = Some(now);
        }
        if tap_seq > self.last_tap_seq {
            self.last_tap_seq = tap_seq;
            self.add_tap(tap_pos, now);
        }
    }
}

/// Paint one frame of a SpectreOS live wallpaper (`aurora` or `ripples`) inside `rect`.
#[allow(clippy::too_many_arguments)]
pub fn paint_live_wallpaper(
    f: &mut Frame<'_>,
    rect: Rect,
    preset_id: &str,
    time: f64,
    x_offset: f32,
    zoom_out: f32,
    dark_mode: bool,
    accent: Color,
    tap_ripples: &[TapRipple],
) {
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return;
    }
    let t = if time.is_finite() { time as f32 } else { 0.0 };
    let px = (x_offset.clamp(0.0, 1.0) - 0.5) * 2.0; // -1.0..=1.0
    let zoom = 1.0 + zoom_out.clamp(0.0, 1.0) * 0.12;
    let scheme = MonetScheme::new(accent, dark_mode, MonetStyle::Vibrant);

    f.within(rect, |f| {
        if (zoom - 1.0).abs() > 1e-4 {
            f.push_transform(
                [rect.x + rect.width * 0.5, rect.y + rect.height * 0.5],
                [0.0, 0.0],
                [zoom, zoom],
                0.0,
            );
        }

        if preset_id.to_ascii_lowercase().contains("ripples") {
            paint_monet_ripples(f, rect, t, px, dark_mode, &scheme, tap_ripples, time);
        } else {
            paint_material_aurora(f, rect, t, px, dark_mode, &scheme, tap_ripples, time);
        }

        if (zoom - 1.0).abs() > 1e-4 {
            f.pop_transform();
        }
    });
}

/// **"Material Aurora"**: layered drifting organic translucent Monet gradient blobs,
/// sweeping ribbons, soft luminous arcs, parallax depth, and touch pulse waves.
#[allow(clippy::too_many_arguments)]
fn paint_material_aurora(
    f: &mut Frame<'_>,
    r: Rect,
    t: f32,
    px: f32,
    dark_mode: bool,
    scheme: &MonetScheme,
    tap_ripples: &[TapRipple],
    now: f64,
) {
    let w = r.width;
    let h = r.height;
    let span = w.max(h);

    let bg = if dark_mode {
        scheme.neutral1.tone(6)
    } else {
        scheme.neutral1.tone(94)
    };
    let blob1 = if dark_mode {
        scheme.accent1.tone(40)
    } else {
        scheme.accent1.tone(70)
    };
    let blob2 = if dark_mode {
        scheme.accent3.tone(45)
    } else {
        scheme.accent3.tone(80)
    };
    let blob3 = if dark_mode {
        scheme.accent2.tone(35)
    } else {
        scheme.accent2.tone(80)
    };
    let glow = if dark_mode {
        scheme.accent1.tone(80)
    } else {
        scheme.accent1.tone(50)
    };
    let ribbon_hi = if dark_mode {
        scheme.accent3.tone(85)
    } else {
        scheme.accent3.tone(55)
    };

    f.paint_rect(r, 0.0, bg);

    // 1. Deep atmospheric drifting Monet gradient blobs with depth-layered parallax
    let blobs: [(f32, f32, f32, f32, f32, Color, f32); 5] = [
        (
            0.24 + (t * 0.27).sin() * 0.11 - px * 0.12,
            0.22 + (t * 0.19).cos() * 0.08,
            0.68,
            0.65,
            0.0,
            blob1,
            if dark_mode { 0.72 } else { 0.56 },
        ),
        (
            0.78 + (t * 0.21 + 1.4).cos() * 0.12 - px * 0.18,
            0.34 + (t * 0.24 + 0.8).sin() * 0.10,
            0.64,
            0.60,
            0.0,
            blob2,
            if dark_mode { 0.66 } else { 0.52 },
        ),
        (
            0.36 + (t * 0.18 + 2.9).sin() * 0.14 - px * 0.24,
            0.74 + (t * 0.22 + 1.7).cos() * 0.09,
            0.72,
            0.55,
            0.0,
            blob3,
            if dark_mode { 0.74 } else { 0.50 },
        ),
        (
            0.72 + (t * 0.31 + 4.1).cos() * 0.10 - px * 0.28,
            0.80 + (t * 0.16 + 2.2).sin() * 0.08,
            0.56,
            0.48,
            0.0,
            blob1.mix(blob2, 0.5),
            if dark_mode { 0.60 } else { 0.45 },
        ),
        (
            0.50 + (t * 0.34 + 0.5).sin() * 0.16 - px * 0.32,
            0.46 + (t * 0.29 + 1.1).cos() * 0.12,
            0.46,
            0.44,
            0.0,
            glow,
            if dark_mode { 0.34 } else { 0.26 },
        ),
    ];

    for (cx, cy, rad_scale, _, _, col, alpha) in blobs {
        f.paint_ink(
            r,
            0.0,
            [r.x + w * cx, r.y + h * cy],
            span * rad_scale,
            col.opacity(alpha),
        );
    }

    // 2. Translucent layered organic aurora ribbons
    for layer in 0..3 {
        let lf = layer as f32;
        let depth = 0.16 + lf * 0.10;
        let angle = -0.38 + lf * 0.22 + (t * (0.20 + lf * 0.06) + lf * 1.3).sin() * 0.09;
        let cy = r.y + h * (0.30 + lf * 0.22 + (t * 0.26 + lf * 1.9).cos() * 0.04);
        let cx = r.x + w * (0.50 - px * depth + (t * 0.18 + lf).sin() * 0.06);
        let rw = span * (1.28 - lf * 0.12);
        let rh = span * (0.20 - lf * 0.03);
        let col = match layer {
            0 => blob1.mix(glow, 0.35).opacity(if dark_mode { 0.24 } else { 0.22 }),
            1 => blob2.mix(ribbon_hi, 0.4).opacity(if dark_mode { 0.22 } else { 0.20 }),
            _ => glow.opacity(if dark_mode { 0.18 } else { 0.16 }),
        };
        f.push_transform([cx, cy], [0.0, 0.0], [1.0, 1.0], angle);
        f.paint_rect(
            Rect {
                x: cx - rw * 0.5,
                y: cy - rh * 0.5,
                width: rw,
                height: rh,
            },
            rh * 0.5,
            col,
        );
        f.pop_transform();
    }

    // 3. Soft luminous aurora arcs drifting across the field
    for i in 0..2 {
        let phase = t * (0.24 + i as f32 * 0.11) + i as f32 * 2.1;
        let arc_d = span * (0.85 + i as f32 * 0.32);
        let ax = r.x + w * (0.5 - px * (0.20 + i as f32 * 0.12)) - arc_d * 0.5
            + phase.sin() * w * 0.08;
        let ay = r.y + h * (0.38 + i as f32 * 0.18) - arc_d * 0.5 + phase.cos() * h * 0.05;
        let arc_col = if i == 0 { glow } else { ribbon_hi };
        f.paint_arc(
            Rect {
                x: ax,
                y: ay,
                width: arc_d,
                height: arc_d,
            },
            phase * 0.4,
            PI * 0.72,
            (span * 0.012).clamp(2.5, 10.0),
            arc_col.opacity(if dark_mode { 0.26 } else { 0.22 }),
        );
    }

    // 4. Interactive luminous pulse waves on tap
    for ripple in tap_ripples {
        let Some(p) = ripple.progress(now) else {
            continue;
        };
        let eased = Easing::EmphasizedDecelerate.sample(p);
        let fade = (1.0 - p).powf(1.6) * ripple.strength;
        let center = [r.x + ripple.pos[0] * w, r.y + ripple.pos[1] * h];
        let radius = span * (0.04 + eased * 0.44);
        f.paint_ink(
            r,
            0.0,
            center,
            radius,
            glow.opacity(fade * if dark_mode { 0.42 } else { 0.34 }),
        );
        let ring_d = radius * 1.55;
        f.paint_arc(
            Rect {
                x: center[0] - ring_d * 0.5,
                y: center[1] - ring_d * 0.5,
                width: ring_d,
                height: ring_d,
            },
            0.0,
            TAU,
            (span * 0.008 * (1.1 - p * 0.6)).max(1.5),
            ribbon_hi.opacity(fade * 0.55),
        );
    }
}

/// **"Monet Ripples"**: calm Material You geometric concentric rings & floating soft capsules
/// with parallax depth layers and spring-damped expanding tap ripple rings.
#[allow(clippy::too_many_arguments)]
fn paint_monet_ripples(
    f: &mut Frame<'_>,
    r: Rect,
    t: f32,
    px: f32,
    dark_mode: bool,
    scheme: &MonetScheme,
    tap_ripples: &[TapRipple],
    now: f64,
) {
    let w = r.width;
    let h = r.height;
    let min_dim = w.min(h);
    let max_dim = w.max(h);

    let bg = if dark_mode {
        scheme.neutral1.tone(8)
    } else {
        scheme.neutral1.tone(95)
    };
    let ring_a = if dark_mode {
        scheme.accent1.tone(70)
    } else {
        scheme.accent1.tone(45)
    };
    let ring_b = if dark_mode {
        scheme.accent2.tone(50)
    } else {
        scheme.accent2.tone(75)
    };
    let ring_c = if dark_mode {
        scheme.accent3.tone(75)
    } else {
        scheme.accent3.tone(60)
    };
    let surface_pill = if dark_mode {
        scheme.accent1.tone(25)
    } else {
        scheme.accent1.tone(88)
    };

    f.paint_rect(r, 0.0, bg);

    // Subtle radial tonal glow behind geometric center
    let hub_x = r.x + w * (0.50 - px * 0.14);
    let hub_y = r.y + h * (0.48 + (t * 0.25).sin() * 0.02);
    f.paint_ink(
        r,
        0.0,
        [hub_x, hub_y],
        max_dim * 0.58,
        ring_b.opacity(if dark_mode { 0.34 } else { 0.28 }),
    );

    // 1. Concentric breathing Material You rings at layered parallax depths
    for ring in 0..5 {
        let rf = ring as f32;
        let depth = 0.08 + rf * 0.055;
        let breathe = 1.0 + (t * 0.65 - rf * 0.7).sin() * 0.035;
        let d = min_dim * (0.34 + rf * 0.24) * breathe;
        let cx = r.x + w * (0.50 - px * depth);
        let cy = r.y + h * (0.48 + (t * 0.28 + rf * 0.5).cos() * 0.015);
        let stroke = (min_dim * (0.016 - rf * 0.0018)).max(1.8);
        let col = match ring % 3 {
            0 => ring_a,
            1 => ring_b,
            _ => ring_c,
        };
        let start = t * (0.14 - rf * 0.022) + rf * 0.9;
        let sweep = TAU * (0.72 - rf * 0.04);
        f.paint_arc(
            Rect {
                x: cx - d * 0.5,
                y: cy - d * 0.5,
                width: d,
                height: d,
            },
            start,
            sweep,
            stroke,
            col.opacity(if dark_mode { 0.34 - rf * 0.04 } else { 0.30 - rf * 0.035 }),
        );
    }

    // 2. Floating soft Monet capsules orbiting gently with foreground parallax
    let capsules: [(f32, f32, f32, f32, f32, f32, Color); 4] = [
        (0.22, 0.22, 0.34, 0.14, 0.32, 0.24, surface_pill),
        (0.80, 0.28, 0.28, 0.12, -0.45, 0.30, ring_c),
        (0.20, 0.78, 0.30, 0.13, -0.28, 0.28, ring_b),
        (0.78, 0.74, 0.36, 0.15, 0.42, 0.34, ring_a),
    ];
    for (idx, &(bx, by, cw, ch, base_rot, depth, col)) in capsules.iter().enumerate() {
        let phase = t * (0.32 + idx as f32 * 0.07) + idx as f32 * 1.5;
        let cx = r.x + w * (bx - px * depth + phase.cos() * 0.035);
        let cy = r.y + h * (by + phase.sin() * 0.03);
        let pw = min_dim * cw;
        let ph = min_dim * ch;
        let rot = base_rot + phase.sin() * 0.08;
        f.push_transform([cx, cy], [0.0, 0.0], [1.0, 1.0], rot);
        f.paint_rect(
            Rect {
                x: cx - pw * 0.5,
                y: cy - ph * 0.5,
                width: pw,
                height: ph,
            },
            ph * 0.5,
            col.opacity(if dark_mode { 0.36 } else { 0.32 }),
        );
        f.pop_transform();
    }

    // 3. Spring-damped dual concentric ripple rings expanding from every tap point
    for ripple in tap_ripples {
        let Some(p) = ripple.progress(now) else {
            continue;
        };
        // Slight spring overshoot flavor via damped cosine modulation on radius
        let base_expand = Easing::EmphasizedDecelerate.sample(p);
        let spring_hint = 1.0 + (-5.5 * p).exp() * (p * 11.0).sin() * 0.04;
        let radius = max_dim * (0.03 + base_expand * 0.46) * spring_hint;
        let fade = (1.0 - p).powf(1.45) * ripple.strength;
        let center = [r.x + ripple.pos[0] * w, r.y + ripple.pos[1] * h];

        f.paint_ink(
            r,
            0.0,
            center,
            radius * 0.72,
            ring_a.opacity(fade * 0.28),
        );

        let outer_d = radius * 2.0;
        f.paint_arc(
            Rect {
                x: center[0] - outer_d * 0.5,
                y: center[1] - outer_d * 0.5,
                width: outer_d,
                height: outer_d,
            },
            0.0,
            TAU,
            (min_dim * 0.014 * (1.0 - p * 0.55)).max(1.5),
            ring_a.opacity(fade * 0.78),
        );

        let inner_d = radius * 1.28;
        f.paint_arc(
            Rect {
                x: center[0] - inner_d * 0.5,
                y: center[1] - inner_d * 0.5,
                width: inner_d,
                height: inner_d,
            },
            0.0,
            TAU,
            (min_dim * 0.008 * (1.0 - p * 0.5)).max(1.2),
            ring_c.opacity(fade * 0.62),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bhoo::{DrawCommand, Input, Ui};

    #[test]
    fn paints_aurora_and_ripples_and_decays_tap_ripples_cleanly() {
        let mut state = LiveArtState::default();
        state.apply_runtime(0.85, 0.4, 1, [0.3, 0.7], 1.0);
        assert_eq!(state.tap_ripples.len(), 1);

        // Step smoothly toward parallax target
        state.step(1.05, false);
        assert!(state.x_offset > 0.5 && state.x_offset < 0.85);
        assert!(state.zoom_out > 0.0 && state.zoom_out < 0.4);

        let rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 390.0,
            height: 844.0,
        };
        let mut ui = Ui::default();
        for preset in ["org.spectreos.live.aurora", "org.spectreos.live.ripples"] {
            for dark in [true, false] {
                let cmds = ui.frame(Input::default(), rect, 0.0, |f| {
                    paint_live_wallpaper(
                        f,
                        rect,
                        preset,
                        1.1,
                        state.x_offset,
                        state.zoom_out,
                        dark,
                        Color(0x67, 0x50, 0xA4, 255),
                        &state.tap_ripples,
                    );
                });
                assert!(
                    cmds.iter().any(|c| matches!(c, DrawCommand::Arc { .. })),
                    "{preset} (dark={dark}) should paint arcs/ripples"
                );
                assert!(
                    cmds.iter().any(|c| matches!(c, DrawCommand::Ripple { .. })),
                    "{preset} (dark={dark}) should paint radial inks"
                );
            }
        }

        // Advance beyond TAP_RIPPLE_DURATION -> ripples expire cleanly
        state.step(1.0 + TAP_RIPPLE_DURATION + 0.05, false);
        assert!(state.tap_ripples.is_empty());

        // Reduced motion snaps parallax & zoom immediately
        state.apply_runtime(0.1, 0.9, 2, [0.5, 0.5], 3.0);
        state.step(3.01, true);
        assert!((state.x_offset - 0.1).abs() < 1e-6);
        assert!((state.zoom_out - 0.9).abs() < 1e-6);
    }
}
