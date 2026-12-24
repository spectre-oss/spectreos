//! Shared Liquid Glass surface renderer and liquid-wobble interaction helpers.
//! Emits real `DrawCommand::GlassLens` with exact optics from bilalgursen/liquid-glass
//! (`glass-layer.tsx`, `engine.ts`), Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, DrawCommand, Frame, GlassLensCommand, Rect, Spring, rubber_band,
    systems::liquid_glass::tokens::{GlassMaterial, GlassTempo, GlassTokens},
};

/// Exact CSS `cubic-bezier(x1, y1, x2, y2)` evaluation for `t in [0, 1]` (Newton-Raphson solve).
/// Matches Chromium's CSS transition timing curves (e.g. `GLASS_REVEAL`: `(0.4, 0.0, 0.6, 1.0)`).
pub fn cubic_bezier_ease(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x <= 0.0 || x >= 1.0 {
        return x;
    }
    let ax = 3.0 * x1 - 3.0 * x2 + 1.0;
    let bx = 3.0 * x2 - 6.0 * x1;
    let cx = 3.0 * x1;
    let ay = 3.0 * y1 - 3.0 * y2 + 1.0;
    let by = 3.0 * y2 - 6.0 * y1;
    let cy = 3.0 * y1;
    let mut u = x;
    for _ in 0..6 {
        let xu = ((ax * u + bx) * u + cx) * u - x;
        let dx = (3.0 * ax * u + 2.0 * bx) * u + cx;
        if dx.abs() < 1e-6 {
            break;
        }
        u = (u - xu / dx).clamp(0.0, 1.0);
    }
    ((ay * u + by) * u + cy) * u
}

/// Exact `GLASS_REVEAL` (`320ms cubic-bezier(0.4, 0, 0.6, 1)`) animated reveal state for
/// icon-to-label buttons (`GlassButtonGroupItem` with `reveal`).
#[derive(Clone, Copy, Debug)]
pub struct GlassRevealState {
    raw: f32,
    last_time: f64,
}

impl Default for GlassRevealState {
    fn default() -> Self {
        Self {
            raw: 0.0,
            last_time: -1.0,
        }
    }
}

impl GlassRevealState {
    /// Step the reveal progress toward `target` (`0.0` or `1.0`) over `320ms` (`GLASS_REVEAL`).
    /// Returns eased progress in `[0.0, 1.0]`.
    pub fn step(&mut self, f: &mut Frame<'_>, shown: bool, always_open: bool) -> f32 {
        let target = if shown || always_open { 1.0_f32 } else { 0.0_f32 };
        let reduced = f.motion_preference() == crate::MotionPreference::Reduced;
        if reduced || (always_open && self.last_time < 0.0) {
            self.raw = target;
            self.last_time = -1.0;
            return target;
        }
        let now = f.time();
        let dt = if self.last_time >= 0.0 {
            ((now - self.last_time) as f32).clamp(0.0, 1.0 / 30.0)
        } else {
            1.0 / 60.0
        };
        let speed = 1.0 / 0.320; // GLASS_REVEAL = 320ms
        if (target - self.raw).abs() > 1e-4 {
            if target > self.raw {
                self.raw = (self.raw + dt * speed).min(target);
            } else {
                self.raw = (self.raw - dt * speed).max(target);
            }
            self.last_time = now;
            f.request_animation();
        } else {
            self.raw = target;
            self.last_time = -1.0;
        }
        cubic_bezier_ease(0.4, 0.0, 0.6, 1.0, self.raw)
    }

    pub fn value(&self) -> f32 {
        cubic_bezier_ease(0.4, 0.0, 0.6, 1.0, self.raw)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct LayerSpring {
    x: f32,
    v: f32,
}

fn step_layer_spring(s: &mut LayerSpring, target: f32, omega: f32, zeta: f32, dt: f32) -> bool {
    let d = s.x - target;
    if zeta > 0.9995 {
        let b = s.v + omega * d;
        let e = (-omega * dt).exp();
        s.x = target + (d + b * dt) * e;
        s.v = (s.v - omega * b * dt) * e;
    } else {
        let wd = omega * (1.0 - zeta * zeta).max(1e-6).sqrt();
        let b = (s.v + zeta * omega * d) / wd;
        let e = (-zeta * omega * dt).exp();
        let (sin, cos) = (wd * dt).sin_cos();
        let x = (d * cos + b * sin) * e;
        s.x = target + x;
        s.v = e * wd * (b * cos - d * sin) - zeta * omega * x;
    }
    let scale = target.abs().max(1.0);
    let settled = (s.x - target).abs() < 5e-4 * scale && s.v.abs() < 0.005 * scale;
    if settled {
        s.x = target;
        s.v = 0.0;
    }
    !settled
}

#[inline]
fn layer_smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn layer_lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Complete `GlassLayer` button physics state (`glass-layer.tsx` + `engine.ts` `PULL` / `GLOW` / `LIGHT`).
/// Zero-alloc `Copy` state giving any button or button-group 1:1 hover wobble, press swell,
/// rubber-band gel pull + axis stretch, size-adapted `GLOW` / `GLOW_SMALL` flash, and `LIGHT` veil.
#[derive(Clone, Copy, Debug)]
pub struct GlassLayerState {
    last_time: f64,
    press: LayerSpring,
    grow_x: LayerSpring,
    grow_y: LayerSpring,
    scale: LayerSpring,
    pull_x: LayerSpring,
    pull_y: LayerSpring,
    held: bool,
    down_at: [f32; 2],
    glow: LayerSpring,
    glow_spread: LayerSpring,
    glow_at: [f32; 2],
    glow_hold: f32,
    glow_level: f32,
    glow_small: f32,
    light: LayerSpring,
    light_at: [f32; 2],
    light_held: bool,
}

impl Default for GlassLayerState {
    fn default() -> Self {
        Self {
            last_time: -1.0,
            press: LayerSpring::default(),
            grow_x: LayerSpring::default(),
            grow_y: LayerSpring::default(),
            scale: LayerSpring { x: 1.0, v: 0.0 },
            pull_x: LayerSpring::default(),
            pull_y: LayerSpring::default(),
            held: false,
            down_at: [0.0; 2],
            glow: LayerSpring::default(),
            glow_spread: LayerSpring::default(),
            glow_at: [0.0; 2],
            glow_hold: 0.0,
            glow_level: 0.0,
            glow_small: 0.0,
            light: LayerSpring::default(),
            light_at: [0.0; 2],
            light_held: false,
        }
    }
}

/// Per-frame visual geometry & optics computed by [`Frame::step_glass_layer`].
#[derive(Clone, Copy, Debug)]
pub struct GlassLayerFrame {
    /// Visual glass bounds (including hover wobble, press growth, pull translation & gel stretch).
    pub bounds: Rect,
    /// Content scale factor (`scale.x * stretch_x`, `scale.x * stretch_y`) matching host CSS `scale`.
    pub content_scale: [f32; 2],
    /// Pull translation `[dx, dy]` in px applied to both glass and content.
    pub translate: [f32; 2],
    /// Clamped press progress `0..=1` (drives bevel & shadow lerp).
    pub press_t: f32,
    /// `uGlow` uniform `[x, y, reach, amount]`.
    pub glow: [f32; 4],
    /// `uLight` uniform `[x, y, radius, strength]`.
    pub pointer_light: [f32; 4],
    /// Whether this layer is currently held by pointer.
    pub held: bool,
}

/// Parameters controlling a single glass surface render.
#[derive(Clone, Copy, Debug)]
pub struct GlassSurface {
    pub material: GlassMaterial,
    pub tint: Option<Color>,
    pub radius: f32,
    /// `0.0` = crystal clear, `1.0` = flat frosted tint cover.
    pub frost: f32,
    /// `0.0` = flat liquid, `1.0` = full glass lighting.
    pub strength: f32,
    pub elevation: f32,
    pub pointer_glow: Option<[f32; 2]>,
    pub glow_amount: f32,
    pub enabled: bool,
}

impl Default for GlassSurface {
    fn default() -> Self {
        Self {
            material: GlassMaterial::Clear,
            tint: None,
            radius: 20.0,
            frost: 0.08,
            strength: 1.0,
            elevation: 1.0,
            pointer_glow: None,
            glow_amount: 0.0,
            enabled: true,
        }
    }
}

/// Sampled liquid hover/press wobble geometry for interactive glass surfaces.
#[derive(Clone, Copy, Debug)]
pub struct GlassWobble {
    pub bounds: Rect,
    pub hover_x: f32,
    pub hover_y: f32,
    pub press: f32,
    pub pull: [f32; 2],
}

impl Frame<'_> {
    pub(crate) fn glass_tokens(&self) -> GlassTokens {
        GlassTokens::from_bhoo_theme(self.ui.theme)
    }

    /// Sample asymmetric `HOVER_X` / `HOVER_Y` wobble and `PRESS` swell for an interactive glass rect.
    pub fn sample_glass_wobble(
        &mut self,
        id: u64,
        base: Rect,
        hovered: bool,
        pressed: bool,
        pull_enabled: bool,
        tempo: GlassTempo,
    ) -> GlassWobble {
        let hx_target = if hovered { 1.0 } else { 0.0 };
        let hy_target = if hovered { 1.0 } else { 0.0 };
        let p_target = if pressed { 1.0 } else { 0.0 };
        let hover_x = self
            .animate_spring(id, 210, hx_target, 0.0, tempo.spring(Spring::LIQUID_HOVER_X))
            .value;
        let hover_y = self
            .animate_spring(id, 211, hy_target, 0.0, tempo.spring(Spring::LIQUID_HOVER_Y))
            .value;
        let press = self
            .animate_spring(id, 212, p_target, 0.0, tempo.spring(Spring::LIQUID_PRESS))
            .value;

        // Exact upstream HOVER_GROW = 0.08, PRESS_SCALE = 1.08.
        let grow = base.height * 0.08;
        let k = 1.0 + 0.08 * press.clamp(-0.12, 1.15);

        let mut pull = [0.0f32; 2];
        if pull_enabled && pressed {
            if let Some(ptr) = self.input.pointer {
                let cx = base.x + base.width * 0.5;
                let cy = base.y + base.height * 0.5;
                pull[0] = rubber_band((ptr[0] - cx) * 0.36, 16.0, 0.55);
                pull[1] = rubber_band((ptr[1] - cy) * 0.36, 10.0, 0.55);
            }
        }
        let pull_x = self
            .animate_spring(id, 213, pull[0], 0.0, tempo.spring(Spring::LIQUID_PRESS))
            .value;
        let pull_y = self
            .animate_spring(id, 214, pull[1], 0.0, tempo.spring(Spring::LIQUID_PRESS))
            .value;

        let w = (base.width * k + grow * 2.0 * hover_x).max(2.0);
        let h = (base.height * k + grow * 2.0 * hover_y).max(2.0);
        let bounds = Rect {
            x: base.x + (base.width - w) * 0.5 + pull_x,
            y: base.y + (base.height - h) * 0.5 + pull_y,
            width: w,
            height: h,
        };
        GlassWobble {
            bounds,
            hover_x,
            hover_y,
            press,
            pull: [pull_x, pull_y],
        }
    }

    /// Step a [`GlassLayerState`] with verbatim `glass-layer.tsx` + `engine.ts` (`SPRINGS`, `PULL`,
    /// `GLOW`/`GLOW_SMALL`, `LIGHT`) physics and return exact visual bounds, content scale, and uniforms.
    pub fn step_glass_layer(
        &mut self,
        base: Rect,
        state: &mut GlassLayerState,
        hovered: bool,
        pull_enabled: bool,
        enabled: bool,
    ) -> GlassLayerFrame {
        let now = self.time();
        let dt = if state.last_time >= 0.0 {
            ((now - state.last_time) as f32).clamp(0.0, 1.0 / 30.0)
        } else {
            1.0 / 60.0
        };
        let reduced = self.motion_preference() == crate::MotionPreference::Reduced;
        let ptr = self.input.pointer;
        let ptr_in = ptr.is_some_and(|p| base.contains(p));
        let cx = base.x + base.width * 0.5;
        let cy = base.y + base.height * 0.5;
        let w = base.width.max(2.0);
        let h = base.height.max(2.0);
        let max_scale = 1.0 + 12.0 / w.max(1.0); // MAX_GROW_PX = 6

        let mut new_light: Option<[f32; 2]> = None;
        if enabled {
            if self.input.pressed && ptr_in {
                state.held = true;
                let p = ptr.unwrap_or([cx, cy]);
                state.down_at = p;
                // GLOW / GLOW_SMALL (engine.ts:362-450)
                if state.glow.x < 0.08 {
                    state.glow_spread = LayerSpring::default();
                }
                state.glow_at = [
                    (p[0] - cx).clamp(-w * 0.5, w * 0.5),
                    (p[1] - cy).clamp(-h * 0.5, h * 0.5),
                ];
                state.glow_small = 1.0 - layer_smooth(2.0, 2.4, w / h.max(1.0));
                state.glow_level = (state.glow.x.max(0.0) + 1.0).min(3.0);
                state.glow_hold = 0.2;
                new_light = Some([p[0] - cx, p[1] - cy]);
            }
            if self.input.released || self.input.cancelled {
                state.held = false;
                state.light_held = false;
            }
        } else {
            state.held = false;
            state.light_held = false;
        }

        let mut moving = false;
        let mut sx = 1.0_f32;
        let mut sy = 1.0_f32;

        if reduced {
            state.press = LayerSpring::default();
            state.grow_x = LayerSpring::default();
            state.grow_y = LayerSpring::default();
            state.scale = LayerSpring { x: 1.0, v: 0.0 };
            state.pull_x = LayerSpring::default();
            state.pull_y = LayerSpring::default();
            state.glow = LayerSpring::default();
            state.glow_spread = LayerSpring::default();
            state.glow_hold = 0.0;
            state.light = LayerSpring::default();
            state.light_held = false;
        } else {
            let hov = if hovered && enabled { 1.0_f32 } else { 0.0_f32 };
            let down = state.held && enabled;
            let target_scale = if down {
                1.08_f32.min(max_scale)
            } else if hov > 0.5 {
                1.04_f32.min(max_scale)
            } else {
                1.0
            };
            let a = step_layer_spring(&mut state.press, if down { 1.0 } else { 0.0 }, 16.0, 0.6, dt);
            let b = step_layer_spring(&mut state.grow_x, hov, 17.0, 0.42, dt);
            let c = step_layer_spring(&mut state.grow_y, hov, 12.0, 0.34, dt);
            let d = step_layer_spring(&mut state.scale, target_scale, 16.0, 0.6, dt);

            // PULL (`engine.ts:522-555, 2103-2145`)
            let size = w.max(h);
            let small_pull = size <= 72.0;
            let (tx, ty) = if pull_enabled && down {
                if let Some(p) = ptr {
                    let dx = if small_pull {
                        p[0] - state.down_at[0]
                    } else {
                        p[0] - p[0].clamp(base.x, base.x + w)
                    };
                    let dy = if small_pull {
                        p[1] - state.down_at[1]
                    } else {
                        p[1] - p[1].clamp(base.y, base.y + h)
                    };
                    let limit = if small_pull {
                        4.0 + 0.15 * size
                    } else {
                        (3.0 + 0.04 * size).min(10.0)
                    };
                    (rubber_band(dx, limit, 0.55), rubber_band(dy, limit, 0.55))
                } else {
                    (0.0, 0.0)
                }
            } else {
                (0.0, 0.0)
            };
            let (p_omega, p_zeta) = if pull_enabled && down {
                (std::f32::consts::TAU / (0.18 + 5e-4 * size), 1.0)
            } else {
                (std::f32::consts::TAU / 0.50, 1.0 - 0.42)
            };
            let p1 = step_layer_spring(&mut state.pull_x, tx, p_omega, p_zeta, dt);
            let p2 = step_layer_spring(&mut state.pull_y, ty, p_omega, p_zeta, dt);

            let max_st = if small_pull { 0.16_f32 } else { 0.08_f32 };
            let st_x = (0.5 * state.pull_x.x.abs() / w + 7e-5 * state.pull_x.v.abs()).min(max_st);
            let st_y = (0.5 * state.pull_y.x.abs() / h + 7e-5 * state.pull_y.v.abs()).min(max_st);
            sx = (1.0 + st_x) / (1.0 + st_y).sqrt();
            sy = (1.0 + st_y) / (1.0 + st_x).sqrt();

            // GLOW / GLOW_SMALL
            let rise_speed = layer_lerp(60.0, 24.0, state.glow_small);
            let glow_on = down || state.glow_hold > 0.0;
            state.glow_hold = (state.glow_hold - dt).max(0.0);
            let g1 = step_layer_spring(
                &mut state.glow,
                if glow_on { state.glow_level } else { 0.0 },
                if glow_on { rise_speed } else { 5.5 },
                1.0,
                dt,
            );
            let g2 = step_layer_spring(
                &mut state.glow_spread,
                if glow_on || state.glow.x > 0.004 { 1.0 } else { 0.0 },
                5.0,
                1.0,
                dt,
            );

            // LIGHT (`engine.ts:2833` stepLight -> `2679` latch press on first frame)
            let (l_omega, l_zeta) = if state.light_held {
                (std::f32::consts::TAU / 0.24, 0.8)
            } else {
                (std::f32::consts::TAU / 0.42, 1.0)
            };
            let l1 = step_layer_spring(
                &mut state.light,
                if state.light_held { 1.0 } else { 0.0 },
                l_omega,
                l_zeta,
                dt,
            );
            let mut relit = false;
            if let Some(at) = new_light {
                state.light_at = at;
                state.light_held = true;
                relit = true;
            }
            moving = a || b || c || d || p1 || p2 || state.glow_hold > 0.0 || g1 || (g2 && state.glow.x > 0.004) || l1 || relit;
        }

        if moving || state.held || state.light_held || state.light.x > 0.004 || state.glow.x > 0.004 || state.glow_hold > 0.0 {
            state.last_time = now;
            self.request_animation();
        } else {
            state.last_time = -1.0;
        }

        let p = state.press.x.clamp(-0.12, 1.15);
        let k_tot = layer_lerp(1.0, 1.08_f32.min(max_scale), p);
        let grow = h * 0.08;
        let hx = ((w * 0.5) * k_tot + grow * state.grow_x.x).max(1.0) * sx;
        let hy = ((h * 0.5) * k_tot + grow * state.grow_y.x).max(1.0) * sy;
        let bounds = Rect {
            x: cx + state.pull_x.x - hx,
            y: cy + state.pull_y.x - hy,
            width: hx * 2.0,
            height: hy * 2.0,
        };

        let reach_base = layer_lerp(1.65, 0.7, state.glow_small);
        let spread_base = layer_lerp(3.0, 0.7, state.glow_small);
        let glow = if state.glow.x > 0.004 {
            let r = h * (reach_base + spread_base * state.glow_spread.x.clamp(0.0, 1.0));
            [state.glow_at[0], state.glow_at[1], r, state.glow.x.max(0.0) * 3.55]
        } else {
            [0.0; 4]
        };

        let bg = self.ui.theme.background;
        let page_l = (0.2126 * bg.0 as f32 + 0.7152 * bg.1 as f32 + 0.0722 * bg.2 as f32) / 255.0;
        let light_strength = layer_lerp(0.16, 0.30, layer_smooth(0.25, 0.6, page_l));
        let shine = state.light.x.clamp(0.0, 1.0);
        let pointer_light = if shine > 0.002 {
            let span = (0.9 * (hx * 2.0).max(hy * 2.0)).clamp(36.0, 180.0);
            [state.light_at[0], state.light_at[1], span, shine * light_strength]
        } else {
            [0.0; 4]
        };

        GlassLayerFrame {
            bounds,
            content_scale: [state.scale.x.max(0.5) * sx, state.scale.x.max(0.5) * sy],
            translate: [state.pull_x.x, state.pull_y.x],
            press_t: state.press.x.clamp(0.0, 1.0),
            glow,
            pointer_light,
            held: state.held,
        }
    }

    /// Paint a `GlassLayerFrame` with verbatim `glass-layer.tsx` `Clear` or `Tinted` optics.
    pub fn paint_glass_layer(
        &mut self,
        layer: GlassLayerFrame,
        material: GlassMaterial,
        tint: Option<Color>,
        clear_frost: f32,
        radius: f32,
        enabled: bool,
    ) {
        let pc = layer.press_t;
        let mut lens = self.build_glass_lens(
            layer.bounds,
            GlassSurface {
                material,
                tint,
                radius,
                frost: clear_frost,
                strength: 1.0,
                elevation: 0.85 + 0.85 * pc,
                pointer_glow: None,
                glow_amount: 0.0,
                enabled,
            },
        );
        if matches!(material, GlassMaterial::Clear) {
            lens.refract = layer_lerp(44.0, 37.0, pc);
            lens.dispersion = 0.12;
            lens.blur_center = 0.35;
            lens.blur_edge = 2.2;
            lens.frost = clear_frost.clamp(0.0, 1.0);
        }
        lens.bevel = layer_lerp(50.4, 62.0, pc);
        lens.shadow = 0.12 * layer_lerp(0.55, 1.0, pc);
        lens.shadow_softness = 34.0 * layer_lerp(0.6, 1.0, pc);
        lens.shadow_offset = 22.0 * layer_lerp(0.5, 1.0, pc);
        lens.glow = layer.glow;
        lens.pointer_light = layer.pointer_light;
        self.paint_glass_lens(lens);
    }

    /// Build a `GlassLensCommand` with exact `bilalgursen/liquid-glass` optics from `GlassSurface`.
    pub fn build_glass_lens(&self, bounds: Rect, surface: GlassSurface) -> GlassLensCommand {
        let tokens = self.glass_tokens();
        let bg = self.ui.theme.background;
        let is_light = (0.2126 * bg.0 as f32 + 0.7152 * bg.1 as f32 + 0.0722 * bg.2 as f32) > 128.0;
        let pc = ((surface.elevation - 0.85) / 0.85).clamp(0.0, 1.0);
        let textured = !matches!(surface.material, GlassMaterial::Tinted);

        let default_clear_tint = if is_light {
            Color(255, 255, 255, 255)
        } else {
            Color(0, 0, 0, 255)
        };
        let color = match surface.material {
            GlassMaterial::Clear => surface.tint.unwrap_or(default_clear_tint),
            GlassMaterial::Tinted => surface.tint.unwrap_or(tokens.accent),
            GlassMaterial::Frosted => surface.tint.unwrap_or(if is_light {
                Color(255, 255, 255, 255)
            } else {
                Color(108, 112, 120, 255)
            }),
        };

        // Cursor-reactive rim light aim (`aimOf` in engine.ts: default -PI/2 when idle, mix=1 when pointer present).
        let cx = bounds.x + bounds.width * 0.5;
        let cy = bounds.y + bounds.height * 0.5;
        let (light_dir, light_mix) = if let Some(ptr) = self.input.pointer {
            let dx = ptr[0] - cx;
            let dy = ptr[1] - cy;
            let dist = dx.hypot(dy);
            if dist > 0.5 {
                ([dx / dist, dy / dist], 1.0)
            } else {
                ([0.0, -1.0], 0.0)
            }
        } else {
            ([0.0, -1.0], 0.0)
        };

        let (glow, pointer_light) = if let Some(pt) = surface.pointer_glow {
            let rx = pt[0] - cx;
            let ry = pt[1] - cy;
            let reach = bounds.width.max(bounds.height) * 0.65;
            let amt = surface.glow_amount.clamp(0.0, 1.0);
            ([rx, ry, reach, amt * 0.55], [rx, ry, reach * 0.75, amt * 0.22])
        } else {
            ([0.0; 4], [0.0; 4])
        };

        let (frost, frost_blur) = match surface.material {
            GlassMaterial::Clear => (surface.frost.clamp(0.0, 1.0), 0.0),
            GlassMaterial::Tinted => (0.0, 0.0),
            GlassMaterial::Frosted => ((0.12 + 0.22 * surface.frost).clamp(0.0, 0.48), 14.0),
        };

        let r = surface
            .radius
            .min(bounds.width * 0.5)
            .min(bounds.height * 0.5)
            .max(0.0);

        GlassLensCommand {
            bounds,
            corners: [r; 4],
            textured,
            color,
            surface: bg,
            border: tokens.rim_light,
            border_width: 1.0,
            border_alpha: if matches!(surface.material, GlassMaterial::Frosted) { 0.22 } else { 0.0 },
            edge_clear: 0.2,
            strength: surface.strength * if surface.enabled { 1.0 } else { 0.45 },
            refract: if textured { 37.0 } else { 0.0 },
            magnify: 0.0,
            dispersion: if textured { 0.12 } else { 0.0 },
            blur_center: 0.35,
            blur_edge: 2.2,
            frost,
            frost_blur,
            frost_mix: 1.0,
            bevel: 50.4 + (62.0 - 50.4) * pc,
            band: 0.0,
            shadow: 0.12 * (0.55 + 0.45 * pc),
            shadow_softness: 34.0 * (0.6 + 0.4 * pc),
            shadow_offset: 22.0 * (0.5 + 0.5 * pc),
            shadow_flush: matches!(surface.material, GlassMaterial::Frosted),
            rim: 1.0,
            caustic: 1.0,
            inner: 1.0,
            reflection: 1.0,
            fresnel: 1.0,
            saturation: if matches!(surface.material, GlassMaterial::Frosted) { 1.25 } else { 1.0 },
            bend_curve: 1.6,
            bend_depth: 1.0,
            body_x: 0.0,
            droplet: [0.0; 3],
            droplets: [[0.0; 4]; 4],
            droplet_count: 0,
            blob: [0.0; 6],
            blob_neck: [0.0; 2],
            light_dir,
            light_mix,
            glow,
            pointer_light,
            radial_bend: false,
            frost_edge: 1.0,
            blob_material: None,
            glow_halo: [0.0; 2],
            glow_blob: 1.0,
        }
    }

    /// Emit a `DrawCommand::GlassLens` directly.
    pub fn paint_glass_lens(&mut self, lens: GlassLensCommand) {
        if lens.bounds.width <= 0.5 || lens.bounds.height <= 0.5 {
            return;
        }
        self.commands.push(DrawCommand::GlassLens(Box::new(lens)));
    }

    /// Paint a Liquid Glass surface (`Clear`, `Tinted`, or `Frosted`) via the exact SDF WebGL2/GLES lens command.
    pub fn paint_glass_surface(&mut self, bounds: Rect, surface: GlassSurface) {
        if bounds.width <= 0.5 || bounds.height <= 0.5 {
            return;
        }
        let lens = self.build_glass_lens(bounds, surface);
        self.paint_glass_lens(lens);
    }

    /// Paint a gooey cohesion bridge connecting two adjacent glass shapes via an SDF melted blob lens.
    pub fn paint_glass_bridge(
        &mut self,
        a: Rect,
        b: Rect,
        softness: f32,
        material: GlassMaterial,
        tint: Option<Color>,
    ) {
        let acx = a.x + a.width * 0.5;
        let acy = a.y + a.height * 0.5;
        let bcx = b.x + b.width * 0.5;
        let bcy = b.y + b.height * 0.5;
        let mut lens = self.build_glass_lens(
            a,
            GlassSurface {
                material,
                tint,
                radius: a.height.min(a.width) * 0.5,
                frost: 0.12,
                strength: 1.0,
                elevation: 1.0,
                pointer_glow: None,
                glow_amount: 0.0,
                enabled: true,
            },
        );
        lens.blob = [
            bcx - acx,
            bcy - acy,
            b.width * 0.5,
            b.height * 0.5,
            b.height.min(b.width) * 0.5,
            softness.max(1.0),
        ];
        self.paint_glass_lens(lens);
    }
}
