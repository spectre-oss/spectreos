//! `GlassDateReel` (Spin) — 3D cylindrical drum-wheel date/time picker with staggered intro roll,
//! flick momentum glide (`e^-3t`), overdamped snap spring (`ω=17.5, ζ=1.04`), rubber-band overdrag
//! past ends (`limit=3, resistance=0.5`), and two-layer sharp center band lens.
//! Ported from bilalgursen/liquid-glass (`glass-date-reel.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, DrawCommand, Frame, Key, MotionPreference, Rect, Role, TextStyle, rubber_band,
    systems::liquid_glass::tokens::GlassTempo,
    timing::Easing,
};

/// Picker mode for `GlassDateReel`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassDateReelMode {
    #[default]
    Date,
    Time,
    DateTime,
}

/// Exact `DATE_REEL` constants from upstream `glass-date-reel.tsx`.
const ROW_H: f32 = 36.0;
const STEP_RAD: f32 = 20.0 * std::f32::consts::PI / 180.0;
const RADIUS_ROWS: f32 = 3.36;
const DEPTH_RADII: f32 = 4.0;
const FADE_POW: f32 = 1.5;
const DRAG_PX_PER_ROW: f32 = 42.0;
const FRICTION: f32 = 3.0;
const SPRING_OMEGA: f32 = 17.5;
const SPRING_ZETA: f32 = 1.04;
const SET_OMEGA: f32 = 12.75;
const SET_ZETA: f32 = 1.04;
const STRETCH_LIMIT: f32 = 3.0;
const STRETCH_RES: f32 = 0.5;
const WHEEL_PX_PER_ROW: f32 = 60.0;
const WHEEL_OMEGA: f32 = 52.5;
const WHEEL_ZETA: f32 = 1.18;
const STAGGER_S: f32 = 0.07;
const INTRO_ROWS: f32 = 6.0;
const REVEAL_DUR: f32 = 0.36;
const REVEAL_TURN: f32 = 0.12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ReelMotion {
    #[default]
    Rest,
    Drag,
    Glide,
    Spring,
    Wheel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ReelCol {
    initialized: bool,
    pos: f32,
    target: f32,
    vel: f32,
    last_val: i32,
    motion: ReelMotion,
    rate: f32,
    wait: f32,
    pace_omega: f32,
    pace_zeta: f32,
    wheel_target: f32,
    wheel_idle: f32,
    commit: bool,
}

impl Default for ReelCol {
    fn default() -> Self {
        Self {
            initialized: false,
            pos: 0.0,
            target: 0.0,
            vel: 0.0,
            last_val: 0,
            motion: ReelMotion::Rest,
            rate: FRICTION,
            wait: 0.0,
            pace_omega: SPRING_OMEGA,
            pace_zeta: SPRING_ZETA,
            wheel_target: 0.0,
            wheel_idle: 0.0,
            commit: false,
        }
    }
}

/// Caller-owned date/time state for `GlassDateReel`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassDateReelState {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub min_year: i32,
    pub max_year: i32,
    /// Whether to play the staggered intro roll-in on first render (default `true`).
    pub intro: bool,
    intro_started_at: f64,
    last_t: f64,
    cols: [ReelCol; 6],
    drag_col: Option<u8>,
    drag_y0: f32,
    drag_pos0: f32,
    drag_moved: f32,
    samples: [(f64, f32); 8],
    sample_len: u8,
}

impl Default for GlassDateReelState {
    fn default() -> Self {
        Self {
            year: 2026,
            month: 12,
            day: 10,
            hour: 11,
            minute: 30,
            min_year: 1926,
            max_year: 2046,
            intro: true,
            intro_started_at: -1.0,
            last_t: -1.0,
            cols: [ReelCol::default(); 6],
            drag_col: None,
            drag_y0: 0.0,
            drag_pos0: 0.0,
            drag_moved: 0.0,
            samples: [(0.0, 0.0); 8],
            sample_len: 0,
        }
    }
}

impl GlassDateReelState {
    pub fn clamp_day(&mut self) {
        self.month = self.month.clamp(1, 12);
        let max_d = days_in_month(self.year, self.month);
        self.day = self.day.clamp(1, max_d);
        self.hour %= 24;
        self.minute %= 60;
        self.year = self.year.clamp(self.min_year, self.max_year);
    }

    /// Reset intro state so the staggered roll-in replays on next render.
    pub fn restart_intro(&mut self) {
        self.intro_started_at = -1.0;
        self.last_t = -1.0;
        self.cols = [ReelCol::default(); 6];
        self.drag_col = None;
        self.sample_len = 0;
    }

    fn push_sample(&mut self, t: f64, y: f32) {
        let len = self.sample_len as usize;
        if len < 8 {
            self.samples[len] = (t, y);
            self.sample_len = (len + 1) as u8;
        } else {
            self.samples.copy_within(1..8, 0);
            self.samples[7] = (t, y);
        }
    }

    /// Finger speed in rows/second over the last `60ms` (exact upstream `onPointerUp`).
    fn recent_velocity(&self, now: f64) -> f32 {
        let len = self.sample_len as usize;
        if len < 2 {
            return 0.0;
        }
        let mut first = None;
        let mut last = None;
        for &(t, y) in &self.samples[..len] {
            if now - t < 0.060 {
                if first.is_none() {
                    first = Some((t, y));
                }
                last = Some((t, y));
            }
        }
        let (Some((t0, y0)), Some((t1, y1))) = (first, last) else {
            return 0.0;
        };
        let span = (t1 - t0) as f32;
        if span > 0.004 {
            -((y1 - y0) / DRAG_PX_PER_ROW) / span
        } else {
            0.0
        }
    }
}

/// Options for `GlassDateReel`.
#[derive(Clone, Copy, Debug)]
pub struct GlassDateReelOptions {
    pub mode: GlassDateReelMode,
    pub tint: Option<Color>,
    pub enabled: bool,
    pub tempo: GlassTempo,
}

impl Default for GlassDateReelOptions {
    fn default() -> Self {
        Self {
            mode: GlassDateReelMode::Date,
            tint: None,
            enabled: true,
            tempo: GlassTempo::Default,
        }
    }
}

/// Semi-implicit Euler spring matching upstream `stepSpring` in `engine.ts`.
fn step_spring(x: &mut f32, v: &mut f32, target: f32, omega: f32, zeta: f32, dt: f32) -> bool {
    let sub = 2;
    let h = dt / sub as f32;
    for _ in 0..sub {
        let a = -omega * omega * (*x - target) - 2.0 * zeta * omega * (*v);
        *v += a * h;
        *x += *v * h;
    }
    if (*x - target).abs() < 0.001 && v.abs() < 0.01 {
        *x = target;
        *v = 0.0;
        false
    } else {
        true
    }
}

#[derive(Clone, Copy)]
struct ColSpec {
    id_off: u64,
    label: &'static str,
    val: i32,
    min_v: i32,
    count: i32,
    step: i32,
    cyclic: bool,
    width_weight: f32,
    fmt: fn(i32) -> String,
}

impl ColSpec {
    fn index(&self, v: i32) -> i32 {
        let idx = ((v - self.min_v) as f32 / self.step as f32).round() as i32;
        if self.cyclic {
            idx.rem_euclid(self.count)
        } else {
            idx.clamp(0, self.count - 1)
        }
    }

    fn value_at(&self, idx: i32) -> i32 {
        let i = if self.cyclic {
            idx.rem_euclid(self.count)
        } else {
            idx.clamp(0, self.count - 1)
        };
        self.min_v + i * self.step
    }

    fn land(&self, pos: f32) -> f32 {
        let i = pos.round() as i32;
        if self.cyclic {
            i as f32
        } else {
            i.clamp(0, self.count - 1) as f32
        }
    }
}

impl Frame<'_> {
    /// Spin: 3D drum-wheel date/time picker with staggered intro roll, flick glide, and rubber-band overdrag.
    /// Returns `true` if any wheel value changed this frame.
    pub fn glass_date_reel(
        &mut self,
        id: u64,
        state: &mut GlassDateReelState,
        options: GlassDateReelOptions,
    ) -> bool {
        let bounds = self.allocate(242.0);
        self.glass_date_reel_at(id, bounds, state, options)
    }

    pub fn glass_date_reel_at(
        &mut self,
        id: u64,
        bounds: Rect,
        state: &mut GlassDateReelState,
        options: GlassDateReelOptions,
    ) -> bool {
        state.clamp_day();
        let now = self.time();
        let reduced = self.motion_preference() == MotionPreference::Reduced;
        let dt = if state.last_t < 0.0 {
            0.0
        } else {
            ((now - state.last_t) as f32).clamp(0.0, 0.05)
        };
        state.last_t = now;
        if state.intro_started_at < 0.0 {
            state.intro_started_at = now;
        }
        let intro_elapsed = (now - state.intro_started_at).max(0.0) as f32;
        let tempo_scale = options.tempo.duration_scale() as f32;

        let tokens = self.glass_tokens();
        let bg = self.ui.theme.background;
        let is_light = (0.2126 * bg.0 as f32 + 0.7152 * bg.1 as f32 + 0.0722 * bg.2 as f32) > 128.0;

        // Build active column specs for the requested mode.
        let is_pm = state.hour >= 12;
        let h12 = match state.hour % 12 {
            0 => 12,
            h => h,
        } as i32;
        let max_d = days_in_month(state.year, state.month) as i32;
        let mut specs_buf = [ColSpec {
            id_off: 0,
            label: "",
            val: 0,
            min_v: 0,
            count: 1,
            step: 1,
            cyclic: true,
            width_weight: 1.0,
            fmt: fmt_plain,
        }; 6];
        let mut n_cols = 0usize;
        if matches!(options.mode, GlassDateReelMode::Date | GlassDateReelMode::DateTime) {
            specs_buf[n_cols] = ColSpec {
                id_off: 0,
                label: "Month",
                val: state.month as i32,
                min_v: 1,
                count: 12,
                step: 1,
                cyclic: true,
                width_weight: 48.0,
                fmt: fmt_month,
            };
            n_cols += 1;
            specs_buf[n_cols] = ColSpec {
                id_off: 1,
                label: "Day",
                val: state.day as i32,
                min_v: 1,
                count: max_d,
                step: 1,
                cyclic: true,
                width_weight: 34.0,
                fmt: fmt_plain,
            };
            n_cols += 1;
            specs_buf[n_cols] = ColSpec {
                id_off: 2,
                label: "Year",
                val: state.year,
                min_v: state.min_year,
                count: (state.max_year - state.min_year + 1).max(1),
                step: 1,
                cyclic: false,
                width_weight: 56.0,
                fmt: fmt_year,
            };
            n_cols += 1;
        }
        if matches!(options.mode, GlassDateReelMode::Time | GlassDateReelMode::DateTime) {
            specs_buf[n_cols] = ColSpec {
                id_off: 3,
                label: "Hour",
                val: h12,
                min_v: 1,
                count: 12,
                step: 1,
                cyclic: true,
                width_weight: 34.0,
                fmt: fmt_plain,
            };
            n_cols += 1;
            specs_buf[n_cols] = ColSpec {
                id_off: 4,
                label: "Minute",
                val: ((state.minute / 5) * 5) as i32,
                min_v: 0,
                count: 12,
                step: 5,
                cyclic: true,
                width_weight: 36.0,
                fmt: fmt_min2,
            };
            n_cols += 1;
            specs_buf[n_cols] = ColSpec {
                id_off: 5,
                label: "AM/PM",
                val: i32::from(is_pm),
                min_v: 0,
                count: 2,
                step: 1,
                cyclic: false,
                width_weight: 42.0,
                fmt: fmt_ampm,
            };
            n_cols += 1;
        }
        let specs = &specs_buf[..n_cols];
        let total_w_weight: f32 = specs.iter().map(|s| s.width_weight).sum::<f32>().max(1.0);

        // Flat selection band across the center row (`rounded-xl bg-black/5 dark:bg-white/10`).
        let center_band = Rect {
            x: bounds.x,
            y: bounds.y + (bounds.height - ROW_H) * 0.5,
            width: bounds.width.max(8.0),
            height: ROW_H,
        };
        self.commands.push(DrawCommand::RoundedRect {
            bounds: center_band,
            radius: 12.0,
            color: if is_light {
                Color(0, 0, 0, 13)
            } else {
                Color(255, 255, 255, 26)
            },
        });

        let mut external_order = 0usize;
        let mut any_moving = false;
        let mut committed_vals = [0i32; 6];
        let mut changed = false;

        // First pass: initialize / detect external changes / handle pointer, wheel, keyboard / step physics.
        let mut col_rects = [Rect::default(); 6];
        let mut x_cursor = bounds.x;
        for (order, spec) in specs.iter().enumerate() {
            let cw = bounds.width * (spec.width_weight / total_w_weight);
            col_rects[order] = Rect {
                x: x_cursor,
                y: bounds.y,
                width: cw,
                height: bounds.height.max(ROW_H),
            };
            x_cursor += cw;

            let col = &mut state.cols[order];
            let at = spec.index(spec.val);
            committed_vals[order] = spec.val;

            if !col.initialized {
                col.initialized = true;
                col.last_val = spec.val;
                col.target = at as f32;
                if state.intro && !reduced {
                    // Exact upstream intro: start `DATE_REEL.intro + order` rows back (non-cyclic clamps/flips).
                    let mut from = at as f32 - INTRO_ROWS - order as f32;
                    if !spec.cyclic && from < 0.0 {
                        let alt = at as f32 + INTRO_ROWS + order as f32;
                        from = if alt < spec.count as f32 {
                            alt
                        } else if at == 0 {
                            (spec.count - 1).min(1) as f32
                        } else {
                            0.0
                        };
                    }
                    col.pos = from;
                    col.motion = ReelMotion::Glide;
                    col.rate = FRICTION / tempo_scale.max(0.25);
                    col.wait = (order as f32 * STAGGER_S + REVEAL_TURN) * tempo_scale;
                    col.commit = false;
                } else {
                    col.pos = at as f32;
                    col.motion = ReelMotion::Rest;
                    col.wait = 0.0;
                }
            } else if spec.val != col.last_val && col.motion != ReelMotion::Drag {
                // External value change (e.g. preset button): spin shorter way round on `DATE_REEL.set` with stagger.
                col.last_val = spec.val;
                let current = if spec.cyclic {
                    (col.target.round() as i32).rem_euclid(spec.count)
                } else {
                    col.target.round() as i32
                };
                if at != current {
                    let to = if spec.cyclic {
                        let mut d = (at - current).rem_euclid(spec.count);
                        if d > spec.count / 2 {
                            d -= spec.count;
                        }
                        col.target + d as f32
                    } else {
                        at as f32
                    };
                    col.target = to;
                    col.pace_omega = SET_OMEGA / tempo_scale.max(0.25);
                    col.pace_zeta = SET_ZETA;
                    col.wait = if reduced {
                        0.0
                    } else {
                        external_order as f32 * STAGGER_S * tempo_scale
                    };
                    col.motion = ReelMotion::Spring;
                    col.commit = false;
                    external_order += 1;
                }
            }
        }

        // Interaction + physics step per column.
        for (order, spec) in specs.iter().enumerate() {
            let col_rect = col_rects[order];
            let wheel_id = id.wrapping_add(spec.id_off);
            let resp = self.interact(wheel_id, col_rect, options.enabled);
            let this_col = order as u8;
            let mut is_dragging = state.drag_col == Some(this_col);

            // Pointer down: catch moving reel where it is.
            if options.enabled && self.input.pressed && resp.hovered {
                if let Some(ptr) = self.input.pointer {
                    let col = &mut state.cols[order];
                    col.motion = ReelMotion::Drag;
                    col.wait = 0.0;
                    col.vel = 0.0;
                    state.drag_col = Some(this_col);
                    state.drag_y0 = ptr[1];
                    state.drag_pos0 = col.pos;
                    state.drag_moved = 0.0;
                    state.sample_len = 0;
                    state.push_sample(now, ptr[1]);
                    is_dragging = true;
                }
            }

            if is_dragging {
                if let Some(ptr) = self.input.pointer {
                    state.drag_moved = state.drag_moved.max((ptr[1] - state.drag_y0).abs());
                    state.push_sample(now, ptr[1]);
                    let raw = state.drag_pos0 - (ptr[1] - state.drag_y0) / DRAG_PX_PER_ROW;
                    let last = (spec.count - 1) as f32;
                    state.cols[order].pos = if spec.cyclic {
                        raw
                    } else if raw < 0.0 {
                        -rubber_band(-raw, STRETCH_LIMIT, STRETCH_RES)
                    } else if raw > last {
                        last + rubber_band(raw - last, STRETCH_LIMIT, STRETCH_RES)
                    } else {
                        raw
                    };
                }
                if self.input.released || self.input.cancelled {
                    let ptr_y = self.input.pointer.map(|p| p[1]).unwrap_or(state.drag_y0);
                    let moved = state.drag_moved;
                    let v = state.recent_velocity(now);
                    state.drag_col = None;
                    is_dragging = false;

                    let col = &mut state.cols[order];
                    if moved < 4.0 && self.input.released {
                        // Tap off the band turns the tapped entry in (`asin(y / R) / angle`).
                        let r_px = RADIUS_ROWS * ROW_H;
                        let cy = col_rect.y + col_rect.height * 0.5;
                        let y_norm = ((ptr_y - cy) / r_px).clamp(-1.0, 1.0);
                        let rows = y_norm.asin() / STEP_RAD;
                        col.target = spec.land(col.pos + rows);
                        col.pace_omega = SPRING_OMEGA / tempo_scale.max(0.25);
                        col.pace_zeta = SPRING_ZETA;
                        col.wait = 0.0;
                        col.motion = ReelMotion::Spring;
                        col.commit = true;
                    } else {
                        col.vel = v;
                        let last = (spec.count - 1) as f32;
                        let past = !spec.cyclic && (col.pos < 0.0 || col.pos > last);
                        if !past && v.abs() > 0.5 && !reduced {
                            let target = spec.land(col.pos + v / FRICTION);
                            let delta = target - col.pos;
                            let rate = if delta.abs() > 1e-4 { v / delta } else { 0.0 };
                            if rate > 1.0 && rate < 8.0 {
                                col.target = target;
                                col.rate = rate;
                                col.motion = ReelMotion::Glide;
                                col.commit = true;
                                col.wait = 0.0;
                            } else {
                                col.target = target;
                                col.pace_omega = SPRING_OMEGA / tempo_scale.max(0.25);
                                col.pace_zeta = SPRING_ZETA;
                                col.vel = v;
                                col.motion = ReelMotion::Spring;
                                col.commit = true;
                                col.wait = 0.0;
                            }
                        } else {
                            col.target = spec.land(col.pos);
                            col.pace_omega = SPRING_OMEGA / tempo_scale.max(0.25);
                            col.pace_zeta = SPRING_ZETA;
                            col.motion = ReelMotion::Spring;
                            col.commit = true;
                            col.wait = 0.0;
                        }
                    }
                }
            }

            // Mouse wheel stepping (exact `DATE_REEL.wheel = 60` + `wheelSpring`).
            if !is_dragging && options.enabled && resp.hovered && self.input.scroll[1].abs() > 0.1 {
                let col = &mut state.cols[order];
                if col.motion != ReelMotion::Wheel {
                    col.wheel_target = if col.motion == ReelMotion::Rest {
                        col.target
                    } else {
                        col.pos
                    };
                }
                col.motion = ReelMotion::Wheel;
                col.commit = true;
                col.wait = 0.0;
                col.wheel_idle = 0.0;
                // Scroll delta: map small unit ticks (~1..3) to 1 row, larger pixel deltas by / 60.
                let sy = self.input.scroll[1];
                let d_rows = if sy.abs() <= 4.0 {
                    sy.signum()
                } else {
                    sy / WHEEL_PX_PER_ROW
                };
                col.wheel_target += d_rows;
                if !spec.cyclic {
                    col.wheel_target = col.wheel_target.clamp(0.0, (spec.count - 1) as f32);
                }
            }

            // Keyboard Up / Down stepping.
            if resp.focused && !self.key_consumed {
                if let Some(key) = self.input.key {
                    if key.pressed {
                        let step_dir = match key.key {
                            Key::Up => Some(-1.0_f32),
                            Key::Down => Some(1.0_f32),
                            _ => None,
                        };
                        if let Some(dir) = step_dir {
                            let col = &mut state.cols[order];
                            let next_t = spec.land(col.target + dir);
                            col.target = next_t;
                            col.pace_omega = SPRING_OMEGA / tempo_scale.max(0.25);
                            col.pace_zeta = SPRING_ZETA;
                            col.wait = 0.0;
                            col.motion = ReelMotion::Spring;
                            col.commit = true;
                            self.key_consumed = true;
                        }
                    }
                }
            }

            // Step column physics (`Rest` / `Drag` / `Glide` / `Wheel` / `Spring`).
            let col = &mut state.cols[order];
            let mut col_moving = false;
            match col.motion {
                ReelMotion::Rest | ReelMotion::Drag => {}
                ReelMotion::Glide | ReelMotion::Spring | ReelMotion::Wheel => {
                    if col.wait > 0.0 && !reduced {
                        col.wait = (col.wait - dt).max(0.0);
                        col_moving = true;
                    } else if reduced {
                        if col.motion == ReelMotion::Wheel {
                            col.target = spec.land(col.wheel_target);
                        }
                        col.pos = col.target;
                        col.vel = 0.0;
                        col.motion = ReelMotion::Rest;
                    } else {
                        match col.motion {
                            ReelMotion::Glide => {
                                let left = (col.target - col.pos) * (-col.rate * dt).exp();
                                col.pos = col.target - left;
                                col.vel = col.rate * left;
                                if left.abs() < 0.002 {
                                    col.pos = col.target;
                                    col.vel = 0.0;
                                    col.motion = ReelMotion::Rest;
                                } else {
                                    col_moving = true;
                                }
                            }
                            ReelMotion::Wheel => {
                                col.wheel_idle += dt;
                                if col.wheel_idle > 0.15 {
                                    col.wheel_target = spec.land(col.wheel_target);
                                }
                                let m = step_spring(
                                    &mut col.pos,
                                    &mut col.vel,
                                    col.wheel_target,
                                    WHEEL_OMEGA,
                                    WHEEL_ZETA,
                                    dt,
                                );
                                if !m && col.wheel_idle > 0.15 {
                                    col.target = col.wheel_target;
                                    col.motion = ReelMotion::Rest;
                                } else {
                                    col_moving = true;
                                }
                            }
                            ReelMotion::Spring => {
                                let m = step_spring(
                                    &mut col.pos,
                                    &mut col.vel,
                                    col.target,
                                    col.pace_omega,
                                    col.pace_zeta,
                                    dt,
                                );
                                if !m {
                                    col.motion = ReelMotion::Rest;
                                } else {
                                    col_moving = true;
                                }
                            }
                            _ => {}
                        }
                    }

                    // On landing: normalize cyclic pos and commit user value.
                    if col.motion == ReelMotion::Rest {
                        if spec.cyclic {
                            let wrapped = (col.target.round() as i32).rem_euclid(spec.count) as f32;
                            col.pos += wrapped - col.target;
                            col.target = wrapped;
                        }
                        if col.commit {
                            col.commit = false;
                            let new_v = spec.value_at(col.target.round() as i32);
                            if new_v != col.last_val {
                                col.last_val = new_v;
                                committed_vals[order] = new_v;
                                changed = true;
                            }
                        }
                    }
                }
            }
            if col_moving {
                any_moving = true;
            }

            // Intro reveal fade (`0.36s cubic-bezier(.22,1,.36,1)` staggered by `order * 0.07s`).
            let reveal_alpha = if !state.intro || reduced {
                1.0_f32
            } else {
                let start_t = order as f32 * STAGGER_S * tempo_scale;
                let dur = (REVEAL_DUR * tempo_scale).max(0.01);
                let p = ((intro_elapsed - start_t) / dur).clamp(0.0, 1.0);
                if p < 1.0 {
                    any_moving = true;
                }
                Easing::Cubic([0.22, 1.0, 0.36, 1.0]).sample(p)
            };

            // Paint two-layer 3D drum:
            //  1) Muted drum (`text-neutral-400`, opacity `cos(θ)^1.5`, `translateY = R·sin(θ)`, `scale(p, p·cos(θ))`)
            //  2) Sharp center lens clipped strictly to `center_band` (`height = 36px`, crisp `#fff`, `weight 500`)
            if reveal_alpha > 0.005 {
                let display_pos = col.pos;
                let drum_r = RADIUS_ROWS * ROW_H;
                let eye_d = DEPTH_RADII * drum_r;
                let cy = col_rect.y + col_rect.height * 0.5;
                let base_idx = display_pos.round() as i32;
                let drum_ink = if is_light {
                    Color(115, 115, 115, 255)
                } else {
                    Color(163, 163, 163, 255)
                };
                let lens_ink = tokens.text;

                if reveal_alpha < 0.999 {
                    self.push_layer(col_rect, reveal_alpha);
                }

                // Pass 1: Drum (clipped to full column height).
                self.within_rounded_layer(col_rect, 0.0, |inner| {
                    for k in -5..=5 {
                        let i = base_idx + k;
                        if !spec.cyclic && (i < 0 || i >= spec.count) {
                            continue;
                        }
                        let off = i as f32 - display_pos;
                        let theta = off * STEP_RAD;
                        if theta.abs() >= std::f32::consts::FRAC_PI_2 - 1e-3 {
                            continue;
                        }
                        let cos_a = theta.cos();
                        let p = eye_d / (eye_d + drum_r * (1.0 - cos_a));
                        let ty = drum_r * theta.sin();
                        let alpha = cos_a.max(0.0).powf(FADE_POW);
                        let sx = p;
                        let sy = (p * cos_a).max(0.01);
                        let row_r = Rect {
                            x: col_rect.x,
                            y: cy - ROW_H * 0.5,
                            width: col_rect.width,
                            height: ROW_H,
                        };
                        inner.push_transform([col_rect.x + col_rect.width * 0.5, cy], [0.0, ty], [sx, sy], 0.0);
                        inner.styled_text(
                            row_r,
                            &(spec.fmt)(spec.value_at(i)),
                            drum_ink.opacity(alpha),
                            TextStyle {
                                size: 18.0,
                                weight: 400,
                                align: 1,
                                ..TextStyle::default()
                            },
                        );
                        inner.pop_transform();
                    }
                });

                // Pass 2: Sharp center band lens (clipped to `center_band` height = 36px).
                let lens_clip = Rect {
                    x: col_rect.x,
                    y: center_band.y,
                    width: col_rect.width,
                    height: center_band.height,
                };
                self.within_rounded_layer(lens_clip, 0.0, |inner| {
                    for k in -2..=2 {
                        let i = base_idx + k;
                        if !spec.cyclic && (i < 0 || i >= spec.count) {
                            continue;
                        }
                        let off = i as f32 - display_pos;
                        let theta = off * STEP_RAD;
                        if theta.abs() >= std::f32::consts::FRAC_PI_2 - 1e-3 {
                            continue;
                        }
                        let cos_a = theta.cos();
                        let p = eye_d / (eye_d + drum_r * (1.0 - cos_a));
                        let ty = drum_r * theta.sin();
                        let sx = p;
                        let sy = (p * cos_a).max(0.01);
                        let row_r = Rect {
                            x: col_rect.x,
                            y: cy - ROW_H * 0.5,
                            width: col_rect.width,
                            height: ROW_H,
                        };
                        inner.push_transform([col_rect.x + col_rect.width * 0.5, cy], [0.0, ty], [sx, sy], 0.0);
                        inner.styled_text(
                            row_r,
                            &(spec.fmt)(spec.value_at(i)),
                            lens_ink,
                            TextStyle {
                                size: 18.0,
                                weight: 500,
                                align: 1,
                                ..TextStyle::default()
                            },
                        );
                        inner.pop_transform();
                    }
                });

                if reveal_alpha < 0.999 {
                    self.pop_layer();
                }
            }

            self.semantic(
                resp,
                Role::Slider,
                spec.label,
                false,
                None,
                Some(committed_vals[order] as f32),
                Some([spec.min_v as f32, (spec.min_v + (spec.count - 1) * spec.step) as f32]),
            );
        }

        if any_moving && !reduced {
            self.request_animation();
        }

        if changed {
            let mut idx = 0usize;
            if matches!(options.mode, GlassDateReelMode::Date | GlassDateReelMode::DateTime) {
                state.month = committed_vals[idx] as u8;
                state.day = committed_vals[idx + 1] as u8;
                state.year = committed_vals[idx + 2];
                idx += 3;
            }
            if matches!(options.mode, GlassDateReelMode::Time | GlassDateReelMode::DateTime) {
                let new_h12 = committed_vals[idx];
                let new_min = committed_vals[idx + 1] as u8;
                let new_ampm = committed_vals[idx + 2];
                state.hour = ((new_h12 % 12) + if new_ampm == 1 { 12 } else { 0 }) as u8;
                state.minute = new_min;
            }
            state.clamp_day();
        }

        changed
    }
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

fn fmt_month(m: i32) -> String {
    const NAMES: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    NAMES[(m.clamp(1, 12) - 1) as usize].to_string()
}

fn fmt_plain(v: i32) -> String {
    format!("{v}")
}

fn fmt_min2(v: i32) -> String {
    format!("{:02}", v.clamp(0, 59))
}

fn fmt_ampm(v: i32) -> String {
    if v == 0 { "AM".into() } else { "PM".into() }
}

fn fmt_year(y: i32) -> String {
    format!("{y}")
}
