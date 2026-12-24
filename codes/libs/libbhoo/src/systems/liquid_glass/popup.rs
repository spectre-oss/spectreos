//! Shared `GlassPopup` surface primitive (`Stretch`, `Morph`, `Grow`).
//! Ported line-by-line from bilalgursen/liquid-glass (`glass-popup.tsx`, `engine.ts`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, DrawCommand, Frame, GlassBlobMaterial, Key, Rect, Role, Spring, rubber_band,
    systems::liquid_glass::{
        layer::GlassSurface,
        tokens::{GlassMaterial, GlassTempo},
    },
};

/// How a `GlassPopup` emerges from its anchor trigger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassPopupOpening {
    /// Swells out on a gooey stretching neck (`GlassSelect`, `GlassDropdownMenu`).
    #[default]
    Stretch,
    /// Unfolds right over the trigger (`GlassPopover`).
    Morph,
    /// Grows directionally from the trigger edge (`GlassMenu`).
    Grow,
}

/// Side of the anchor where a popup opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassPopupSide {
    Top,
    #[default]
    Bottom,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Default)]
struct SpringVal {
    x: f32,
    v: f32,
}

/// Exact closed-form damped spring step matching `stepSpring` in `engine.ts`.
fn step_spring(s: &mut SpringVal, target: f32, omega: f32, zeta: f32, dt: f32) -> bool {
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
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[derive(Clone, Copy, Debug, Default)]
struct StretchFrameRec {
    t: f32,
    open: f32,
    bridge: f32,
    rc: f32,
    reveal: f32,
    snapped: bool,
}

/// Internal stretch-physics & rewind state stored inside `GlassPopupState` (zero-alloc, `Copy`).
#[derive(Clone, Copy, Debug)]
struct StretchEngine {
    last_time: f64,
    open: SpringVal,
    bridge: SpringVal,
    recoil: SpringVal,
    sw_press: SpringVal,
    sw_x: SpringVal,
    sw_y: SpringVal,
    sw_scale: SpringVal,
    pull_x: SpringVal,
    pull_y: SpringVal,
    glow: SpringVal,
    glow_spread: SpringVal,
    glow_at: [f32; 2],
    glow_hold: f32,
    glow_level: f32,
    glow_wide: bool,
    glow_list: bool,
    // Universal press light (`LIGHT` in engine.ts: per-view `triggerView` vs `panelView`!).
    // Joined (`!parted`), `panelView` takes `lightOf = triggerView` so `panel_light` never leaks onto the joined body.
    trig_light: SpringVal,
    trig_light_at: [f32; 2],
    trig_light_held: bool,
    panel_light: SpringVal,
    panel_light_at: [f32; 2],
    panel_light_held: bool,
    pressed_trigger: bool,
    was_shut: bool,
    settle: f32,
    pushed: bool,
    snapped: bool,
    joined: bool,
    was_joined: bool,
    reveal: f32,
    list_out: f32,
    rewind: Option<f32>,
    rec_t: f32,
    rec_len: u16,
    rec: [StretchFrameRec; 128],
}

impl Default for StretchEngine {
    fn default() -> Self {
        Self {
            last_time: -1.0,
            open: SpringVal::default(),
            bridge: SpringVal::default(),
            recoil: SpringVal::default(),
            sw_press: SpringVal::default(),
            sw_x: SpringVal::default(),
            sw_y: SpringVal::default(),
            sw_scale: SpringVal { x: 1.0, v: 0.0 },
            pull_x: SpringVal::default(),
            pull_y: SpringVal::default(),
            glow: SpringVal::default(),
            glow_spread: SpringVal::default(),
            glow_at: [0.0; 2],
            glow_hold: 0.0,
            glow_level: 0.0,
            glow_wide: false,
            glow_list: false,
            trig_light: SpringVal::default(),
            trig_light_at: [0.0; 2],
            trig_light_held: false,
            panel_light: SpringVal::default(),
            panel_light_at: [0.0; 2],
            panel_light_held: false,
            pressed_trigger: false,
            was_shut: true,
            settle: 0.0,
            pushed: false,
            snapped: false,
            joined: false,
            was_joined: false,
            reveal: 0.0,
            list_out: 0.0,
            rewind: None,
            rec_t: 0.0,
            rec_len: 0,
            rec: [StretchFrameRec::default(); 128],
        }
    }
}

impl StretchEngine {
    fn light_at(&mut self, anchor: Rect, pt: Option<[f32; 2]>, gain: f32, in_list: bool, wide: bool) {
        if self.glow.x < 0.08 {
            self.glow_spread = SpringVal::default();
        }
        let acx = anchor.x + anchor.width * 0.5;
        let acy = anchor.y + anchor.height * 0.5;
        if let Some(p) = pt {
            if in_list {
                self.glow_at = [p[0] - acx, p[1] - acy];
            } else {
                self.glow_at = [
                    (p[0] - acx).clamp(-anchor.width * 0.5, anchor.width * 0.5),
                    (p[1] - acy).clamp(-anchor.height * 0.5, anchor.height * 0.5),
                ];
            }
        } else {
            self.glow_at = [0.0, 0.0];
        }
        // GLOW constants (engine.ts): select = 0.45, stack = 3.0, hold = 0.2.
        let add = gain * if in_list { 0.45 } else { 1.0 };
        self.glow_level = (self.glow.x.max(0.0) + add).min(3.0);
        self.glow_wide = wide;
        self.glow_list = in_list;
        self.glow_hold = 0.2;
    }

    fn shine_trigger(&mut self, anchor: Rect, pt: Option<[f32; 2]>, held: bool) {
        let acx = anchor.x + anchor.width * 0.5;
        let acy = anchor.y + anchor.height * 0.5;
        self.trig_light_at = pt.map_or([0.0, 0.0], |p| [p[0] - acx, p[1] - acy]);
        self.trig_light_held = held;
    }

    fn shine_panel(&mut self, anchor: Rect, pt: Option<[f32; 2]>, held: bool) {
        let acx = anchor.x + anchor.width * 0.5;
        let acy = anchor.y + anchor.height * 0.5;
        self.panel_light_at = pt.map_or([0.0, 0.0], |p| [p[0] - acx, p[1] - acy]);
        self.panel_light_held = held;
    }
}

/// Alignment of a growing `GlassPopup` (`GlassMenu`) relative to its anchor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassPopupAlign {
    #[default]
    Start,
    Center,
    End,
}

/// Live content state passed to `glass_popup_grow` (`GlassMenu`).
#[derive(Clone, Copy, Debug)]
pub struct GlassGrowContentState {
    /// Final target menu bounds where menu rows are laid out (clipped by the growing glass!).
    pub bounds: Rect,
    /// Current growing glass silhouette bounds.
    pub visual_bounds: Rect,
    /// Current corner radius of the growing glass silhouette.
    pub radius: f32,
    /// Content opacity (`0..=1`, eases in over `0.40..0.90` on open, fades in `0.12s` on close).
    pub alpha: f32,
    /// Whether the surface tone is light (dark text `#171717`, red `#dc2626`) vs dark (white text).
    pub is_light: bool,
}

/// Option interaction event returned from `glass_popup_stretch`'s list callback.
#[derive(Clone, Copy, Debug)]
pub enum GlassStretchPick {
    /// Pointer pressed down on an option (fires `LIGHT` + `GLOW.select` immediately!).
    Pressed([f32; 2]),
    /// Pointer released / clicked on an option (commits selection and begins rewind close).
    Clicked([f32; 2]),
}

/// Internal morph-physics state (`MORPH` + `MORPH_GLOW`, `glass-popup.tsx` + `engine.ts`).
#[derive(Clone, Copy, Debug)]
struct MorphEngine {
    last_time: f64,
    open: SpringVal,
    cross: SpringVal,
    calm: SpringVal,
    drop: SpringVal,
    recoil: SpringVal,
    sw_press: SpringVal,
    sw_x: SpringVal,
    sw_y: SpringVal,
    pull_x: SpringVal,
    pull_y: SpringVal,
    glow: SpringVal,
    glow_spread: SpringVal,
    glow_at: [f32; 2],
    glow_hold: f32,
    glow_level: f32,
    glow_wide: bool,
    light: SpringVal,
    light_at: [f32; 2],
    light_held: bool,
    pushed: bool,
    waited: f32,
    content_out: f32,
    prev_pressed: bool,
    open_pointer: Option<[f32; 2]>,
    pointer_moved_since_open: bool,
    was_morphed: bool,
    label_in_t: f32,
}

impl Default for MorphEngine {
    fn default() -> Self {
        Self {
            last_time: f64::NAN,
            open: SpringVal::default(),
            cross: SpringVal::default(),
            calm: SpringVal::default(),
            drop: SpringVal::default(),
            recoil: SpringVal::default(),
            sw_press: SpringVal::default(),
            sw_x: SpringVal::default(),
            sw_y: SpringVal::default(),
            pull_x: SpringVal::default(),
            pull_y: SpringVal::default(),
            glow: SpringVal::default(),
            glow_spread: SpringVal::default(),
            glow_at: [0.0; 2],
            glow_hold: 0.0,
            glow_level: 0.0,
            glow_wide: false,
            light: SpringVal::default(),
            light_at: [0.0; 2],
            light_held: false,
            pushed: false,
            waited: 0.0,
            content_out: 0.0,
            prev_pressed: false,
            open_pointer: None,
            pointer_moved_since_open: false,
            was_morphed: false,
            label_in_t: 10.0,
        }
    }
}

impl MorphEngine {
    fn trigger_glow(&mut self, anchor: Rect, pt: Option<[f32; 2]>, gain: f32, wide: bool) {
        if self.glow.x < 0.08 {
            self.glow_spread = SpringVal::default();
        }
        let acx = anchor.x + anchor.width * 0.5;
        let acy = anchor.y + anchor.height * 0.5;
        if let Some(p) = pt {
            self.glow_at = [
                (p[0] - acx).clamp(-anchor.width * 0.5, anchor.width * 0.5),
                (p[1] - acy).clamp(-anchor.height * 0.5, anchor.height * 0.5),
            ];
        } else {
            self.glow_at = [0.0, 0.0];
        }
        // MORPH_GLOW constants: peak during open morph (#05-#07), fade cleanly by #10-#11.
        self.glow_level = (self.glow.x.max(0.0) + gain).min(2.2);
        self.glow_wide = wide;
        self.glow_hold = if wide { 0.22 } else { 0.14 };
    }
}

/// Caller-owned state for any `GlassPopup`-backed control.
#[derive(Clone, Copy, Debug)]
pub struct GlassPopupState {
    pub open: bool,
    pub highlighted: Option<usize>,
    stretch: StretchEngine,
    morph: MorphEngine,
}

impl Default for GlassPopupState {
    fn default() -> Self {
        Self {
            open: false,
            highlighted: None,
            stretch: StretchEngine::default(),
            morph: MorphEngine::default(),
        }
    }
}

impl PartialEq for GlassPopupState {
    fn eq(&self, other: &Self) -> bool {
        self.open == other.open
    }
}
impl Eq for GlassPopupState {}

impl GlassPopupState {
    pub fn opened() -> Self {
        Self {
            open: true,
            highlighted: None,
            stretch: StretchEngine::default(),
            morph: MorphEngine::default(),
        }
    }
    pub fn toggle(&mut self) {
        self.open = !self.open;
    }
    pub fn close(&mut self) {
        self.open = false;
    }

    /// Elapsed seconds of the `<GlassPopupText>` letter-by-letter reveal after a morphing popup closes,
    /// or `None` when settled at rest (`LETTER = { duration: 0.40s, gap: 0.01s, blur: 10px }`).
    pub fn label_reveal_elapsed(&self) -> Option<f32> {
        if self.morph.label_in_t < 0.70 {
            Some(self.morph.label_in_t)
        } else {
            None
        }
    }
}

/// Result of laying out and painting a `GlassPopup` surface.
#[derive(Clone, Copy, Debug)]
pub struct GlassPopupFrame {
    pub bounds: Rect,
    pub progress: f32,
    pub visible: bool,
    pub dismissed: bool,
}

/// Live item-reveal timing passed to `GlassSelect` / `GlassDropdownMenu` list callbacks.
#[derive(Clone, Copy, Debug)]
pub struct GlassStretchListState {
    /// Final target panel bounds (where items sit while riding `ride_y`).
    pub bounds: Rect,
    /// Visual glass panel bounds (for hit-testing & clipping).
    pub visual_bounds: Rect,
    /// Panel corner radius (`24px` settled, rounder while attached).
    pub radius: f32,
    /// List master opacity (`0..=1`, fades out in `0.07s` on close).
    pub out: f32,
    /// Seconds since `open.x > 0.85` (`GOOEY.itemsAt`), drives per-item stagger (`--glass-items`).
    pub reveal: f32,
    /// Vertical recoil ride offset in px (`--glass-ride-y`).
    pub ride_y: f32,
}

impl GlassStretchListState {
    /// Per-item arrival factor `(opacity_factor, translate_y_px)` matching `glass-popup.tsx` CSS:
    /// `--glass-in = clamp(0, (reveal - i * 0.06) / 0.22, 1)`, `translateY = (1 - in) * 6px`.
    pub fn item_arrival(&self, index: usize) -> (f32, f32) {
        let item_in = ((self.reveal - index as f32 * 0.06) / 0.22).clamp(0.0, 1.0);
        (item_in * self.out, (1.0 - item_in) * 6.0)
    }
}

impl Frame<'_> {
    /// Exact `SURFACE_CARD` (`glass-popup.tsx`) dark/light material parameters.
    fn surface_card_material(&self, tint: Option<Color>) -> (Color, Color, f32, f32, bool) {
        let bg = self.ui.theme.background;
        let is_light = (0.2126 * bg.0 as f32 + 0.7152 * bg.1 as f32 + 0.0722 * bg.2 as f32) > 128.0;
        let card_tint = tint.unwrap_or(if is_light {
            Color(255, 255, 255, 255)
        } else {
            Color(0, 0, 0, 255)
        });
        let border_col = if is_light {
            Color(0, 0, 0, 255)
        } else {
            Color(255, 255, 255, 255)
        };
        let border_alpha = if is_light { 0.08 } else { 0.79 };
        let cover = if tint.is_some() { 0.92 } else { 0.60 };
        (card_tint, border_col, border_alpha, cover, is_light)
    }

    /// Unified `GlassPopupAnchor` + `GlassPopupSurface` (`opening: 'stretch'`) engine matching
    /// `glass-popup.tsx` verbatim:
    /// - Closed: trigger acts as a clear-glass button (hover wobble, press scale 1.08, pull, press-release gate).
    /// - Opening / Joined: ONE melted two-material SDF lens (trigger clear glass + `SURFACE_CARD` blob + thinning `uBlobNeck` + widening `GLOW` flash).
    /// - Parted: trigger clear glass + separate `SURFACE_CARD` panel (`strength=0`, `0.3px` 79% white hairline, `10.25px` frost blur, `0 22px 55px` shadow, staggered list reveal).
    /// - Closing: fast `0.07s` list fade + exact reverse-rewind playback at `26/11` speed + `0.16s` settle greeting swell!
    #[allow(clippy::too_many_arguments)]
    pub fn glass_popup_stretch(
        &mut self,
        id: u64,
        anchor: Rect,
        target_size: [f32; 2],
        item_count: usize,
        state: &mut GlassPopupState,
        side: GlassPopupSide,
        tint: Option<Color>,
        enabled: bool,
        panel_pick_enabled: bool,
        tempo: GlassTempo,
        trigger_label: &str,
        paint_trigger_content: impl FnOnce(&mut Self, Rect, [f32; 3]),
        paint_list: impl FnOnce(&mut Self, GlassStretchListState) -> Option<GlassStretchPick>,
    ) -> GlassPopupFrame {
        let now = self.time();
        let dt_raw = if state.stretch.last_time >= 0.0 {
            ((now - state.stretch.last_time) as f32).clamp(0.0, 1.0 / 30.0)
        } else {
            1.0 / 60.0
        };
        state.stretch.last_time = now;
        let reduced = self.motion_preference() == crate::MotionPreference::Reduced;
        let quick = matches!(tempo, GlassTempo::Quick);

        let dir: f32 = if matches!(side, GlassPopupSide::Top) { -1.0 } else { 1.0 };
        let side_offset = 12.0_f32; // `sideOffset={12}` in glass-select.tsx
        let panel_w = target_size[0];
        let panel_h = target_size[1];
        let panel_rect = Rect {
            x: anchor.x + (anchor.width - panel_w) * 0.5,
            y: if dir > 0.0 {
                anchor.y + anchor.height + side_offset
            } else {
                anchor.y - panel_h - side_offset
            },
            width: panel_w,
            height: panel_h,
        };

        // 1. Trigger pointer gate (`onGate` / `onRelease` in glass-popup.tsx):
        //    Closed: press down swells & lights trigger; release on trigger opens popup.
        //    Open: press down on trigger closes popup; press outside trigger & panel closes popup.
        let trig_resp = self.interact(id, anchor, enabled);
        let ptr = self.input.pointer;
        let ptr_in_anchor = ptr.is_some_and(|p| anchor.contains(p));
        let ptr_in_panel = state.open && ptr.is_some_and(|p| panel_rect.contains(p));
        let mut dismissed = false;

        let mut new_trig_light: Option<Option<[f32; 2]>> = None;
        let mut new_panel_light: Option<Option<[f32; 2]>> = None;

        if enabled {
            if self.input.pressed && ptr_in_anchor {
                if state.open {
                    // Press on open trigger closes immediately and lights trigger alone.
                    state.open = false;
                    dismissed = true;
                    state.stretch.pressed_trigger = false;
                    state.stretch.light_at(anchor, ptr, 1.0, false, false);
                    new_trig_light = Some(ptr);
                } else {
                    // Press on closed trigger: hold & swell, open on release!
                    state.stretch.pressed_trigger = true;
                    state.stretch.light_at(anchor, ptr, 1.0, false, true);
                    new_trig_light = Some(ptr);
                }
            }
            if self.input.pressed && ptr_in_panel && panel_pick_enabled {
                // Fire choice GLOW.select on frame 0; latch panel LIGHT for next frame (engine.ts:2833->2679).
                state.stretch.light_at(anchor, ptr, 1.0, true, false);
                new_panel_light = Some(ptr);
            }
            if self.input.released {
                state.stretch.trig_light_held = false;
                state.stretch.panel_light_held = false;
                if state.stretch.pressed_trigger {
                    state.stretch.pressed_trigger = false;
                    if ptr_in_anchor && !state.open {
                        state.open = true;
                    }
                }
            }
            if self.input.cancelled {
                state.stretch.pressed_trigger = false;
                state.stretch.trig_light_held = false;
                state.stretch.panel_light_held = false;
            }
        } else {
            state.stretch.pressed_trigger = false;
            state.stretch.trig_light_held = false;
            state.stretch.panel_light_held = false;
        }

        if state.open {
            if let Some(key) = self.input.key {
                if key.pressed && key.key == Key::Escape {
                    state.open = false;
                    dismissed = true;
                    self.key_consumed = true;
                }
            }
            if !dismissed && self.input.pressed && !ptr_in_anchor && !ptr_in_panel {
                state.open = false;
                dismissed = true;
            }
        }

        // 2. Advance GOOEY Stretch springs + exact opening recorder / reverse-rewind closing.
        let goal = if state.open { 1.0_f32 } else { 0.0_f32 };
        let dt_anim = if quick {
            dt_raw * if state.open { 2.0 } else { 1.6 }
        } else {
            dt_raw
        };
        let mut moving = false;

        if reduced {
            state.stretch.open = SpringVal { x: goal, v: 0.0 };
            state.stretch.bridge = SpringVal::default();
            state.stretch.recoil = SpringVal::default();
            state.stretch.reveal = if state.open { 99.0 } else { 0.0 };
            state.stretch.list_out = goal;
            state.stretch.rewind = None;
            state.stretch.rec_len = 0;
        } else if dt_anim > 0.0 {
            let st = &mut state.stretch;
            if state.open && st.open.x == 0.0 && !st.pushed {
                if !st.pressed_trigger && st.glow_hold <= 0.0 && st.glow.x < 0.08 {
                    st.light_at(anchor, None, 1.0, false, true);
                }
                st.rec_len = 0;
                st.rec_t = 0.0;
            }

            // Start reverse rewind on close (`glass-popup.tsx` lines 1097-1106).
            if !state.open && st.rewind.is_none() && st.rec_len > 1 && st.open.x > 0.004 {
                let shown = item_count as f32 * 0.06 + 0.22;
                let mut i = (st.rec_len as usize) - 1;
                while i > 0 {
                    let f = st.rec[i];
                    if f.open >= 0.995 && f.bridge <= 0.02 && f.reveal >= shown {
                        i -= 1;
                    } else {
                        break;
                    }
                }
                let pick = (i + 1).min((st.rec_len as usize) - 1);
                st.rewind = Some(st.rec[pick].t);
            }

            // Reopened mid-rewind: continue opening from current frame.
            if state.open {
                if let Some(at) = st.rewind.take() {
                    let mut keep = 0usize;
                    while keep < st.rec_len as usize && st.rec[keep].t <= at {
                        keep += 1;
                    }
                    st.rec_len = keep as u16;
                    st.rec_t = at;
                    st.open.v = 0.0;
                    st.bridge.v = 0.0;
                    st.recoil.v = 0.0;
                    st.pushed = st.open.x > 0.02;
                }
            }

            if let Some(mut rw) = st.rewind {
                // Rewind at `closeSpeed / openSpeed = 26 / 11`!
                rw -= dt_anim * (26.0 / 11.0);
                if rw <= 0.0 {
                    st.rewind = None;
                    st.rec_len = 0;
                    st.open = SpringVal::default();
                    st.bridge = SpringVal::default();
                    st.recoil = SpringVal::default();
                    st.pushed = false;
                    st.snapped = false;
                    st.was_joined = false;
                    st.reveal = 0.0;
                    st.list_out = 0.0;
                } else {
                    st.rewind = Some(rw);
                    let len = st.rec_len as usize;
                    let mut j = len.saturating_sub(2);
                    while j > 0 && st.rec[j].t > rw {
                        j -= 1;
                    }
                    let f0 = st.rec[j];
                    let f1 = st.rec[(j + 1).min(len - 1)];
                    let u = ((rw - f0.t) / (f1.t - f0.t).max(1e-4)).clamp(0.0, 1.0);
                    st.open.x = lerp(f0.open, f1.open, u);
                    st.bridge.x = lerp(f0.bridge, f1.bridge, u);
                    st.recoil.x = lerp(f0.rc, f1.rc, u);
                    st.open.v = 0.0;
                    st.bridge.v = 0.0;
                    st.recoil.v = 0.0;
                    st.snapped = f0.snapped;
                    st.was_joined = st.joined;
                    st.reveal = lerp(f0.reveal, f1.reveal, u);
                    st.list_out = (st.list_out - dt_anim / 0.07).max(0.0); // LIST_OUT = 0.07s
                    moving = true;
                }
            } else {
                // Forward GOOEY opening (or fallback close if no recording).
                let weight = 6.0_f32;
                let kick = 6.0 / weight;
                let m1 = if state.open {
                    step_spring(&mut st.open, 1.0, 11.0, 1.0, dt_anim)
                } else {
                    step_spring(&mut st.open, 0.0, 26.0, 0.7, dt_anim)
                };
                let live = state.open || st.open.x > 0.004;
                let attached = live && (!state.open || st.open.x < 0.1);
                let (b_omega, b_zeta) = if attached || !state.open {
                    (28.0, 1.0) // ATTACH
                } else if st.snapped {
                    (16.0, 1.0) // LET_GO
                } else {
                    (5.6, 1.0) // snapSpeed
                };
                let m2 = step_spring(
                    &mut st.bridge,
                    if attached { 1.0 } else { 0.0 },
                    b_omega,
                    b_zeta,
                    dt_anim,
                );
                if state.open && !st.pushed && st.open.x > 0.02 {
                    st.pushed = true;
                    st.recoil.v += kick * 0.5;
                }
                if !state.open {
                    st.pushed = false;
                    st.snapped = false;
                }
                if st.was_joined && !st.joined && state.open && !st.snapped {
                    st.snapped = true;
                    st.recoil.v += kick;
                }
                if !st.was_joined && st.joined && !state.open {
                    st.recoil.v += kick * 0.5;
                }
                st.was_joined = st.joined;
                let mut m3 = step_spring(
                    &mut st.recoil,
                    0.0,
                    4.0 / weight.sqrt(),
                    0.999,
                    dt_anim,
                );
                if m3 && st.recoil.x.abs() < 0.006 && st.recoil.v.abs() < 0.02 {
                    st.recoil = SpringVal::default();
                    m3 = false;
                }
                // Item arrival (`stepItems` in glass-popup.tsx):
                let m4 = if state.open {
                    st.list_out = 1.0;
                    if st.open.x > 0.85 {
                        st.reveal = (st.reveal + dt_anim).min(99.0);
                    }
                    st.reveal < item_count as f32 * 0.06 + 0.22
                } else {
                    st.list_out = (st.list_out - dt_anim / 0.07).max(0.0);
                    if st.list_out <= 0.0 {
                        st.reveal = 0.0;
                    }
                    st.list_out > 0.0
                };
                moving = m1 || m2 || m3 || m4;
                if state.open && moving {
                    st.rec_t += dt_anim;
                    let idx = st.rec_len as usize;
                    let should_push = idx == 0
                        || (idx < st.rec.len() && (st.rec_t - st.rec[idx - 1].t) >= 0.012);
                    if should_push {
                        st.rec[idx] = StretchFrameRec {
                            t: st.rec_t,
                            open: st.open.x,
                            bridge: st.bridge.x,
                            rc: st.recoil.x,
                            reveal: st.reveal,
                            snapped: st.snapped,
                        };
                        st.rec_len += 1;
                    }
                }
            }
        } else if state.open && state.stretch.open.x < 0.999 {
            moving = true;
        }

        // 3. Step trigger swell, pull, and press-glow (`stepSwell` & `stepGlow` in glass-popup.tsx).
        let shut = !state.open && state.stretch.open.x < 0.004;
        if !reduced && dt_raw > 0.0 {
            let st = &mut state.stretch;
            if shut && !st.was_shut {
                st.settle = 0.16; // SETTLE greeting swell when popup returns
            }
            st.was_shut = shut;
            let greeting = st.settle > 0.0;
            st.settle = (st.settle - dt_raw).max(0.0);
            let hov = if (trig_resp.hovered || greeting) && shut { 1.0 } else { 0.0 };
            let down = st.pressed_trigger && shut;
            let max_scale = 1.0 + (2.0 * 6.0) / anchor.width.max(1.0); // MAX_GROW_PX = 6
            let target_scale = if down {
                1.08_f32.min(max_scale)
            } else if hov > 0.5 {
                1.04_f32.min(max_scale)
            } else {
                1.0
            };
            let a = step_spring(&mut st.sw_press, if down { 1.0 } else { 0.0 }, 16.0, 0.6, dt_raw);
            let b = step_spring(&mut st.sw_x, hov, 17.0, 0.42, dt_raw);
            let c = step_spring(&mut st.sw_y, hov, 12.0, 0.34, dt_raw);
            let d = step_spring(&mut st.sw_scale, target_scale, 16.0, 0.6, dt_raw);

            let (px_t, py_t) = if down {
                if let Some(p) = ptr {
                    let acx = anchor.x + anchor.width * 0.5;
                    let acy = anchor.y + anchor.height * 0.5;
                    (
                        rubber_band((p[0] - acx) * 0.25, 10.0, 0.55),
                        rubber_band((p[1] - acy) * 0.25, 6.0, 0.55),
                    )
                } else {
                    (0.0, 0.0)
                }
            } else {
                (0.0, 0.0)
            };
            let p1 = step_spring(&mut st.pull_x, px_t, 16.0, 0.6, dt_raw);
            let p2 = step_spring(&mut st.pull_y, py_t, 16.0, 0.6, dt_raw);

            // `stepGlow` (engine.ts GLOW):
            let opening_glow = st.glow_wide && state.open;
            let glow_on = if opening_glow {
                st.open.x < 0.1 // GLOW.coverUntil = 0.1
            } else {
                st.pressed_trigger || st.glow_hold > 0.0
            };
            st.glow_hold = (st.glow_hold - dt_raw).max(0.0);
            let g_omega = if glow_on {
                60.0 // riseSpeed
            } else if opening_glow {
                10.0 // coverFadeSpeed
            } else {
                5.5 // fadeSpeed
            };
            let g1 = step_spring(&mut st.glow, if glow_on { st.glow_level } else { 0.0 }, g_omega, 1.0, dt_raw);
            let g2 = step_spring(&mut st.glow_spread, if glow_on || st.glow.x > 0.004 { 1.0 } else { 0.0 }, 5.0, 1.0, dt_raw);
            // `stepLight` (engine.ts LIGHT: rise=0.24 bounce=0.2, fade=0.42 zeta=1) runs per-view BEFORE
            // latching any newly pressed pointer (matching engine.ts:2833 stepLight -> 2679 draw press latch).
            let (tl_omega, tl_zeta) = if st.trig_light_held {
                (std::f32::consts::TAU / 0.24, 0.8)
            } else {
                (std::f32::consts::TAU / 0.42, 1.0)
            };
            let tl1 = step_spring(
                &mut st.trig_light,
                if st.trig_light_held { 1.0 } else { 0.0 },
                tl_omega,
                tl_zeta,
                dt_raw,
            );
            let (pl_omega, pl_zeta) = if st.panel_light_held {
                (std::f32::consts::TAU / 0.24, 0.8)
            } else {
                (std::f32::consts::TAU / 0.42, 1.0)
            };
            let pl1 = step_spring(
                &mut st.panel_light,
                if st.panel_light_held { 1.0 } else { 0.0 },
                pl_omega,
                pl_zeta,
                dt_raw,
            );
            let mut relit = false;
            if let Some(pt) = new_trig_light {
                st.shine_trigger(anchor, pt, true);
                relit = true;
            }
            if let Some(pt) = new_panel_light {
                st.shine_panel(anchor, pt, true);
                relit = true;
            }
            if a || b || c || d || p1 || p2 || st.glow_hold > 0.0 || g1 || (g2 && st.glow.x > 0.004) || tl1 || pl1 || relit || greeting {
                moving = true;
            }
        } else if reduced {
            state.stretch.sw_press = SpringVal::default();
            state.stretch.sw_x = SpringVal::default();
            state.stretch.sw_y = SpringVal::default();
            state.stretch.sw_scale = SpringVal { x: 1.0, v: 0.0 };
            state.stretch.pull_x = SpringVal::default();
            state.stretch.pull_y = SpringVal::default();
            state.stretch.glow = SpringVal::default();
            state.stretch.glow_spread = SpringVal::default();
            state.stretch.glow_hold = 0.0;
            state.stretch.trig_light = SpringVal::default();
            state.stretch.trig_light_held = false;
            state.stretch.panel_light = SpringVal::default();
            state.stretch.panel_light_held = false;
        }

        let still_animating = moving
            || state.stretch.pressed_trigger
            || state.stretch.trig_light_held
            || state.stretch.trig_light.x > 0.004
            || state.stretch.panel_light_held
            || state.stretch.panel_light.x > 0.004
            || state.stretch.glow_hold > 0.0
            || state.stretch.glow.x > 0.004
            || state.stretch.settle > 0.0
            || (state.open && state.stretch.open.x < 0.999)
            || (!state.open && state.stretch.open.x > 0.004)
            || state.stretch.rewind.is_some();
        if still_animating {
            self.request_animation();
        } else {
            // Reset `last_time` when resting so the first wake frame always steps `dt = 1/60` (engine.ts:2801 & 2873)!
            state.stretch.last_time = -1.0;
        }

        // 4. Exact `measure()` geometry from `glass-popup.tsx` lines 559-623.
        let st = &mut state.stretch;
        let max_scale = 1.0 + 12.0 / anchor.width.max(1.0);
        let sk = lerp(1.0, 1.08_f32.min(max_scale), st.sw_press.x.clamp(-0.12, 1.15));
        let grow = anchor.height * 0.08; // HOVER_GROW = 0.08
        let b = st.bridge.x.clamp(0.0, 1.1);
        let rc = (st.recoil.x * 128.0).round() / 128.0;
        let show_panel = state.open || st.open.x > 0.004;
        let hold = if show_panel {
            b * smooth(0.0, 0.6, st.open.x.clamp(0.0, 1.0))
        } else {
            0.0
        };

        let acx = anchor.x + anchor.width * 0.5 + st.pull_x.x;
        let acy = anchor.y + anchor.height * 0.5 + st.pull_y.x;
        let body_cx = acx;
        let body_cy = acy + dir * (6.0 * hold); // triggerSag = 6, triggerJolt = 0
        let body_hx = ((anchor.width * 0.5) * sk + grow * st.sw_x.x - 1.5 * hold + 3.2 * rc).max(2.0);
        let body_hy = ((anchor.height * 0.5) * sk + grow * st.sw_y.x + hold - 2.0 * rc).max(2.0);
        let body_rect = Rect {
            x: body_cx - body_hx,
            y: body_cy - body_hy,
            width: body_hx * 2.0,
            height: body_hy * 2.0,
        };
        let sway = [
            body_cy - (anchor.y + anchor.height * 0.5),
            1.0 + (3.2 * rc - 1.5 * hold) / (anchor.width * 0.5).max(1.0),
            1.0 + (hold - 2.0 * rc) / (anchor.height * 0.5).max(1.0),
        ];

        let (card_tint, border_col, border_alpha, card_cover, is_light) = self.surface_card_material(tint);
        let trig_tint = if is_light {
            Color(255, 255, 255, 255)
        } else {
            Color(0, 0, 0, 255)
        };
        let t_open = st.open.x.clamp(0.0, 1.0);
        let sc = st.sw_scale.x.max(0.5);

        let mut blob_info: Option<(f32, f32, f32, f32, f32, f32, f32, f32)> = None; // (x,y,hx,hy,r,k,neck_w,out_reach)
        let mut parted = false;
        st.joined = false;

        if show_panel {
            let y = st.open.x.clamp(-0.04, 1.08);
            let t = y.clamp(0.0, 1.0);
            let edge = if dir < 0.0 { anchor.y } else { anchor.y + anchor.height };
            let panel_near = if dir < 0.0 { panel_rect.y + panel_rect.height } else { panel_rect.y };
            let panel_far = if dir < 0.0 { panel_rect.y } else { panel_rect.y + panel_rect.height };
            let near = lerp(edge - dir * 6.0, panel_near - dir * 11.0 * b, smooth(0.0, 0.3, t));
            let far = lerp(edge - dir, panel_far, y);
            let bhx = (lerp(anchor.width * 0.3, panel_rect.width * 0.5, y) * (1.0 - 0.012 * rc)).max(2.0);
            let bhy = ((far - near).abs() * 0.5).max(0.5);
            let out_reach = smooth(0.0, 48.0, dir * (far - edge));
            let small = 1.0 - smooth(2.0, 2.4, anchor.width / anchor.height.max(1.0));
            let k = (lerp(50.0, 14.0, small) * b * smooth(0.0, 90.0, dir * (far - edge))).max(0.05);
            let gap_now = (dir * (near - (body_cy + dir * body_hy))).max(0.0);
            st.joined = k > 2.0 * gap_now;
            let panel_radius = 24.0_f32; // rounded-3xl
            let br = lerp(panel_radius, panel_radius * 1.8, b).min(bhx).min(bhy);
            let neck_w = (anchor.width * lerp(0.2, 0.6, b.clamp(0.0, 1.0)))
                .max(small * anchor.height * lerp(0.6, 1.2, b.clamp(0.0, 1.0)));
            let bx_rel = lerp(body_cx, panel_rect.x + panel_rect.width * 0.5, t) - body_cx;
            let by_rel = (near + far) * 0.5 - body_cy;
            blob_info = Some((bx_rel, by_rel, bhx, bhy, br, k, neck_w, out_reach));
            // Exact `glass-popup.tsx:699 & 742`: `card = (1 - smooth(0, 0.35, clamp(b))) * smooth(0.35, 0.8, t)`, `parted = card > 0 && !joined`.
            let card = (1.0 - smooth(0.0, 0.35, b.clamp(0.0, 1.0))) * smooth(0.35, 0.8, t);
            parted = card > 0.0 && !st.joined;
        }

        // Compute press-glow uniforms (`lit` in glass-popup.tsx lines 710-728).
        let glow_active = st.glow.x > 0.004;
        let wide_mix = if st.glow_wide && blob_info.is_some() {
            smooth(0.0, 1.0, t_open)
        } else {
            0.0
        };
        let spreading = st.glow_spread.x.clamp(0.0, 1.0);
        let base_reach = anchor.height
            * sc
            * if st.glow_list {
                1.6 + 1.2 * spreading
            } else {
                1.65 + 3.0 * spreading
            };
        let (glow_vec, glow_halo, glow_for_blob) = if glow_active {
            let (bx, by, bhx, bhy, out_reach) = blob_info
                .map(|v| (v.0, v.1, v.2, v.3, v.7))
                .unwrap_or((0.0, 0.0, 0.0, 0.0, 0.0));
            let gx = lerp(st.glow_at[0], bx, wide_mix);
            let gy = lerp(st.glow_at[1] - sway[0], by, wide_mix);
            let gr = lerp(
                base_reach,
                base_reach.max(2.0 * 0.9 * bhx.hypot(bhy)),
                wide_mix,
            );
            let leave_fade = if st.glow_list {
                smooth(0.5, 1.0, t_open)
            } else {
                1.0
            };
            let gamt = st.glow.x.max(0.0) * 3.55 * leave_fade;
            let on_blob = st.glow_wide || st.glow_list;
            let halo = if blob_info.is_some() && !parted && on_blob {
                [2.0, out_reach * 0.35] // GLOW.halo = 0.35
            } else {
                [0.0, 0.0]
            };
            ([gx, gy, gr, gamt], halo, on_blob)
        } else {
            ([0.0; 4], [0.0; 2], false)
        };

        // Compute per-view press light (`shineOf` in engine.ts: additive white veil!).
        // Joined (`!parted`), `panelView` takes `lightOf = triggerView`, so only `trig_light` illuminates the joined body.
        let bg = self.ui.theme.background;
        let page_l = (0.2126 * bg.0 as f32 + 0.7152 * bg.1 as f32 + 0.0722 * bg.2 as f32) / 255.0;
        let light_strength = lerp(0.16, 0.30, smooth(0.25, 0.6, page_l));
        let trig_light_shine = st.trig_light.x.clamp(0.0, 1.0);
        let trig_light_vec = if trig_light_shine > 0.002 {
            let span = (0.9 * 2.0 * body_hx.max(body_hy)).clamp(36.0, 180.0);
            [
                st.trig_light_at[0],
                st.trig_light_at[1] - sway[0],
                span,
                trig_light_shine * light_strength,
            ]
        } else {
            [0.0; 4]
        };
        let panel_light_shine = st.panel_light.x.clamp(0.0, 1.0);
        let panel_light_vec = if panel_light_shine > 0.002 {
            let side_half = blob_info.map_or(body_hx.max(body_hy), |v| v.2.max(v.3));
            let span = (0.9 * 2.0 * side_half).clamp(36.0, 180.0);
            [
                st.panel_light_at[0],
                st.panel_light_at[1] - sway[0],
                span,
                panel_light_shine * light_strength,
            ]
        } else {
            [0.0; 4]
        };

        let small = 1.0 - smooth(2.0, 2.4, anchor.width / anchor.height.max(1.0));
        let card_blob_mat = GlassBlobMaterial {
            frost: card_cover,
            blur: 10.25,
            bend_curve: 12.0,
            bend_depth: 0.7,
            border_width: 0.3,
            border_alpha,
            border_shade: if is_light { 0.0 } else { 1.0 },
            color: card_tint,
            saturation: 1.5,
            fade_amount: small,
            fade_reach: 0.5,
        };

        // 5. Paint Trigger (+ Joined Blob when bridged) or Trigger + Separate Panel when parted!
        let mut trig_lens = self.build_glass_lens(
            body_rect,
            GlassSurface {
                material: GlassMaterial::Clear,
                tint: Some(trig_tint),
                radius: 999.0,
                frost: 0.60, // TINT = 0.6 in glass-popup.tsx
                strength: 1.0,
                elevation: 0.85 + 0.85 * t_open,
                pointer_glow: None,
                glow_amount: 0.0,
                enabled,
            },
        );
        trig_lens.refract = 44.0;
        trig_lens.dispersion = 0.12;
        trig_lens.bevel = 50.4; // DESIGN_HEIGHT * 0.42
        trig_lens.frost_mix = 0.89;
        trig_lens.frost_edge = 1.15;
        trig_lens.border_alpha = 0.0;
        trig_lens.edge_clear = 0.2;
        trig_lens.shadow = 0.12 * lerp(0.55, 1.0, t_open);
        trig_lens.shadow_softness = 34.0 * lerp(0.6, 1.0, t_open);
        trig_lens.shadow_offset = 22.0 * lerp(0.5, 1.0, t_open);
        trig_lens.glow = glow_vec;
        trig_lens.glow_halo = glow_halo;
        trig_lens.glow_blob = if glow_for_blob { 1.0 } else { 0.0 };
        if trig_light_shine > 0.002 {
            trig_lens.pointer_light = trig_light_vec;
        }

        if let Some((bx, by, bhx, bhy, br, k, neck_w, _)) = blob_info {
            if !parted {
                // Joined: ONE continuous two-material melted glass body (trigger clear + panel SURFACE_CARD)!
                trig_lens.blob = [bx, by, bhx, bhy, br, k];
                trig_lens.blob_neck = [0.0, neck_w];
                trig_lens.blob_material = Some(card_blob_mat);
            }
        }
        self.paint_glass_lens(trig_lens);

        // Paint trigger content riding the sag/squash (`--glass-sway-y/sx/sy`).
        paint_trigger_content(self, body_rect, sway);
        self.semantic(trig_resp, Role::Button, trigger_label, state.open, None, None, None);

        // Paint parted SURFACE_CARD panel + clipped staggered list!
        let mut visual_panel = panel_rect;
        let mut pick_event: Option<GlassStretchPick> = None;
        if let Some((bx, by, bhx, bhy, br, _, _, out_reach)) = blob_info {
            visual_panel = Rect {
                x: body_cx + bx - bhx,
                y: body_cy + by - bhy,
                width: bhx * 2.0,
                height: bhy * 2.0,
            };
            if parted {
                // Soft CSS shadow behind the parted card (`0 22px 55px oklch(0 0 0 / .34)` dark).
                let sh_alpha = ((if is_light { 27.0 } else { 87.0 }) * out_reach).round() as u8;
                if sh_alpha > 0 {
                    self.commands.push(DrawCommand::Shadow {
                        bounds: visual_panel,
                        radius: br,
                        offset: [0.0, if is_light { 20.0 } else { 22.0 }],
                        blur: if is_light { 48.0 } else { 55.0 },
                        spread: 0.0,
                        color: Color(0, 0, 0, sh_alpha),
                    });
                }
                // Match upstream `unit = anchor.height / 120` on the taller panel by scaling design-unit fields!
                let panel_short = visual_panel.width.min(visual_panel.height).max(1.0);
                let unit_scale = (anchor.height * sc) / panel_short;
                let mut panel_lens = self.build_glass_lens(
                    visual_panel,
                    GlassSurface {
                        material: GlassMaterial::Clear,
                        tint: Some(card_tint),
                        radius: br,
                        frost: card_cover,
                        strength: 0.0, // card = 1 => strength = 1 - card = 0 (ZERO rim/caustic/inner/refl!)
                        elevation: 1.0,
                        pointer_glow: None,
                        glow_amount: 0.0,
                        enabled: true,
                    },
                );
                panel_lens.fresnel = 0.0;
                panel_lens.rim = 0.0;
                panel_lens.caustic = 0.0;
                panel_lens.inner = 0.0;
                panel_lens.reflection = 0.0;
                panel_lens.shadow = 0.0;
                panel_lens.dispersion = 0.0;
                panel_lens.refract = 44.0 * unit_scale;
                panel_lens.bevel = 50.4 * unit_scale;
                panel_lens.frost = card_cover;
                panel_lens.frost_blur = 10.25;
                panel_lens.frost_mix = 0.89;
                panel_lens.frost_edge = 1.15;
                panel_lens.saturation = 1.5;
                panel_lens.bend_curve = 12.0;
                panel_lens.bend_depth = 0.7;
                panel_lens.radial_bend = false;
                panel_lens.border = border_col;
                panel_lens.border_width = 0.3;
                panel_lens.border_alpha = border_alpha;
                if glow_active && glow_for_blob {
                    panel_lens.glow = [
                        glow_vec[0] - bx,
                        glow_vec[1] - by,
                        glow_vec[2],
                        glow_vec[3],
                    ];
                    panel_lens.glow_halo = [1.0, out_reach * 0.35];
                }
                if panel_light_shine > 0.002 {
                    panel_lens.pointer_light = [
                        panel_light_vec[0] - bx,
                        panel_light_vec[1] - by,
                        panel_light_vec[2],
                        panel_light_vec[3],
                    ];
                }
                self.paint_glass_lens(panel_lens);
            }

            let list_out = state.stretch.list_out;
            let reveal = state.stretch.reveal;
            if list_out > 0.01 && reveal > 0.001 {
                let list_state = GlassStretchListState {
                    bounds: panel_rect,
                    visual_bounds: visual_panel,
                    radius: br,
                    out: list_out,
                    reveal,
                    ride_y: 0.0,
                };
                self.within_rounded_layer(visual_panel.inset(4.0), (br - 6.0).max(4.0), |f| {
                    pick_event = paint_list(f, list_state);
                });
            }
        }

        if let Some(ev) = pick_event {
            match ev {
                GlassStretchPick::Pressed(_) => {}
                GlassStretchPick::Clicked(pt) => {
                    if state.stretch.glow.x < 0.08 {
                        state.stretch.light_at(anchor, Some(pt), 1.0, true, false);
                    }
                    state.stretch.panel_light_held = false;
                    state.open = false;
                    self.request_animation();
                }
            }
        }

        GlassPopupFrame {
            bounds: visual_panel,
            progress: t_open,
            visible: show_panel,
            dismissed,
        }
    }

    /// Unified `GlassPopupAnchor` + `GlassPopupSurface` (`opening: 'grow'`) engine matching
    /// `glass-popup.tsx` + `engine.ts` `MENU` verbatim:
    /// - Closed: trigger acts as a clear or filled-tint glass button (`GLOW_SMALL`, `LIGHT`, hover wobble, press swell, press-release gate).
    /// - Open/Closing: ONE continuous rounded glass body pouring directionally (`lead=1.6`, `follow=1.4`)
    ///   from the trigger pill into the target menu box (`MENU.open=0.94s bounce=0.18`, `MENU.close=0.56s bounce=0.10`),
    ///   fading out the trigger icon (`0.02..0.30`) and revealing the menu items (`0.40..0.90`, `closeFade=0.12s`) clipped to the growing shape.
    #[allow(clippy::too_many_arguments)]
    pub fn glass_popup_grow(
        &mut self,
        id: u64,
        anchor: Rect,
        target_size: [f32; 2],
        side_offset: f32,
        align_offset: f32,
        align: GlassPopupAlign,
        state: &mut GlassPopupState,
        side: GlassPopupSide,
        anchor_fill: Option<Color>,
        enabled: bool,
        tempo: GlassTempo,
        trigger_label: &str,
        paint_trigger_content: impl FnOnce(&mut Self, Rect, f32),
        paint_content: impl FnOnce(&mut Self, GlassGrowContentState) -> bool,
    ) -> GlassPopupFrame {
        let now = self.time();
        let dt_raw = if state.stretch.last_time >= 0.0 {
            ((now - state.stretch.last_time) as f32).clamp(0.0, 1.0 / 30.0)
        } else {
            1.0 / 60.0
        };
        let reduced = self.motion_preference() == crate::MotionPreference::Reduced;
        let quick = matches!(tempo, GlassTempo::Quick);

        let panel_w = target_size[0];
        let panel_h = target_size[1];
        let aligned_x = match align {
            GlassPopupAlign::Start => anchor.x + align_offset,
            GlassPopupAlign::Center => anchor.x + (anchor.width - panel_w) * 0.5 + align_offset,
            GlassPopupAlign::End => anchor.x + anchor.width - panel_w + align_offset,
        };
        let aligned_y = match align {
            GlassPopupAlign::Start => anchor.y + align_offset,
            GlassPopupAlign::Center => anchor.y + (anchor.height - panel_h) * 0.5 + align_offset,
            GlassPopupAlign::End => anchor.y + anchor.height - panel_h + align_offset,
        };
        let panel_rect = match side {
            GlassPopupSide::Bottom => Rect {
                x: aligned_x,
                y: anchor.y + anchor.height + side_offset,
                width: panel_w,
                height: panel_h,
            },
            GlassPopupSide::Top => Rect {
                x: aligned_x,
                y: anchor.y - panel_h - side_offset,
                width: panel_w,
                height: panel_h,
            },
            GlassPopupSide::Right => Rect {
                x: anchor.x + anchor.width + side_offset,
                y: aligned_y,
                width: panel_w,
                height: panel_h,
            },
            GlassPopupSide::Left => Rect {
                x: anchor.x - panel_w - side_offset,
                y: aligned_y,
                width: panel_w,
                height: panel_h,
            },
        };

        // 1. Trigger press-release gate (`onGate`/`onRelease` in glass-popup.tsx).
        let trig_resp = self.interact(id, anchor, enabled);
        let ptr = self.input.pointer;
        let ptr_in_anchor = ptr.is_some_and(|p| anchor.contains(p));
        let ptr_in_panel = state.open && ptr.is_some_and(|p| panel_rect.contains(p));
        let mut dismissed = false;
        let mut new_trig_light: Option<Option<[f32; 2]>> = None;

        if enabled {
            if self.input.pressed && ptr_in_anchor {
                if state.open {
                    state.open = false;
                    dismissed = true;
                    state.stretch.pressed_trigger = false;
                    state.stretch.light_at(anchor, ptr, 1.0, false, false);
                    new_trig_light = Some(ptr);
                } else {
                    state.stretch.pressed_trigger = true;
                    state.stretch.light_at(anchor, ptr, 1.0, false, false);
                    new_trig_light = Some(ptr);
                }
            }
            if self.input.released {
                state.stretch.trig_light_held = false;
                if state.stretch.pressed_trigger {
                    state.stretch.pressed_trigger = false;
                    if ptr_in_anchor && !state.open {
                        state.open = true;
                    }
                }
            }
            if self.input.cancelled {
                state.stretch.pressed_trigger = false;
                state.stretch.trig_light_held = false;
            }
        } else {
            state.stretch.pressed_trigger = false;
            state.stretch.trig_light_held = false;
        }

        if state.open {
            if let Some(key) = self.input.key {
                if key.pressed && key.key == Key::Escape {
                    state.open = false;
                    dismissed = true;
                    self.key_consumed = true;
                }
            }
            if !dismissed && self.input.pressed && !ptr_in_anchor && !ptr_in_panel {
                state.open = false;
                dismissed = true;
            }
        }

        // 2. Advance MENU single-spring (`glass-popup.tsx:1060-1082` + `engine.ts:833-869`).
        let goal = if state.open { 1.0_f32 } else { 0.0_f32 };
        let mut moving = false;
        if reduced {
            state.stretch.open = SpringVal { x: goal, v: 0.0 };
            state.stretch.list_out = goal;
        } else if dt_raw > 0.0 {
            let st = &mut state.stretch;
            let (period, bounce) = if state.open {
                (if quick { 0.38 } else { 0.94 }, 0.18)
            } else {
                (if quick { 0.30 } else { 0.56 }, 0.10)
            };
            let omega = std::f32::consts::TAU / period;
            let zeta = 1.0 - bounce;
            moving = step_spring(&mut st.open, goal, omega, zeta, dt_raw);
            let follows = smooth(0.40, 0.90, st.open.x.clamp(0.0, 1.0));
            if state.open {
                st.list_out = follows;
            } else {
                st.list_out = follows.min((st.list_out - dt_raw / 0.12).max(0.0));
            }
            if !state.open && st.open.x <= 0.012 && st.open.v.abs() <= 0.15 {
                st.open = SpringVal::default();
                st.list_out = 0.0;
                moving = false;
            }
        }

        // 3. Step trigger hover/press swell & small-control GLOW / LIGHT.
        let shut = !state.open && state.stretch.open.x < 0.004;
        if !reduced && dt_raw > 0.0 {
            let st = &mut state.stretch;
            if shut && !st.was_shut {
                st.settle = 0.16;
            }
            st.was_shut = shut;
            let greeting = st.settle > 0.0;
            st.settle = (st.settle - dt_raw).max(0.0);
            let hov = if (trig_resp.hovered || greeting) && shut { 1.0 } else { 0.0 };
            let down = st.pressed_trigger && shut;
            let max_scale = 1.0 + 12.0 / anchor.width.max(1.0);
            let target_scale = if down {
                1.08_f32.min(max_scale)
            } else if hov > 0.5 {
                1.04_f32.min(max_scale)
            } else {
                1.0
            };
            let a = step_spring(&mut st.sw_press, if down { 1.0 } else { 0.0 }, 16.0, 0.6, dt_raw);
            let b = step_spring(&mut st.sw_x, hov, 17.0, 0.42, dt_raw);
            let c = step_spring(&mut st.sw_y, hov, 12.0, 0.34, dt_raw);
            let d = step_spring(&mut st.sw_scale, target_scale, 16.0, 0.6, dt_raw);

            let small = 1.0 - smooth(2.0, 2.4, anchor.width / anchor.height.max(1.0));
            let rise_speed = lerp(60.0, 24.0, small);
            let glow_on = st.pressed_trigger || st.glow_hold > 0.0;
            st.glow_hold = (st.glow_hold - dt_raw).max(0.0);
            let g1 = step_spring(
                &mut st.glow,
                if glow_on { st.glow_level } else { 0.0 },
                if glow_on { rise_speed } else { 5.5 },
                1.0,
                dt_raw,
            );
            let g2 = step_spring(
                &mut st.glow_spread,
                if glow_on || st.glow.x > 0.004 { 1.0 } else { 0.0 },
                5.0,
                1.0,
                dt_raw,
            );
            let (tl_omega, tl_zeta) = if st.trig_light_held {
                (std::f32::consts::TAU / 0.24, 0.8)
            } else {
                (std::f32::consts::TAU / 0.42, 1.0)
            };
            let tl1 = step_spring(
                &mut st.trig_light,
                if st.trig_light_held { 1.0 } else { 0.0 },
                tl_omega,
                tl_zeta,
                dt_raw,
            );
            let mut relit = false;
            if let Some(pt) = new_trig_light {
                st.shine_trigger(anchor, pt, true);
                relit = true;
            }
            if a || b || c || d || st.glow_hold > 0.0 || g1 || (g2 && st.glow.x > 0.004) || tl1 || relit || greeting {
                moving = true;
            }
        }

        let still_animating = moving
            || state.stretch.pressed_trigger
            || state.stretch.trig_light_held
            || state.stretch.trig_light.x > 0.004
            || state.stretch.glow_hold > 0.0
            || state.stretch.glow.x > 0.004
            || state.stretch.settle > 0.0
            || (state.open && state.stretch.open.x < 0.999)
            || (!state.open && state.stretch.open.x > 0.004);
        if still_animating {
            state.stretch.last_time = now;
            self.request_animation();
        } else {
            state.stretch.last_time = -1.0;
        }

        // 4. Compute growing single-body silhouette (`glass-popup.tsx:667-695`).
        let st = &state.stretch;
        let max_scale = 1.0 + 12.0 / anchor.width.max(1.0);
        let sk = lerp(1.0, 1.08_f32.min(max_scale), st.sw_press.x.clamp(-0.12, 1.15));
        let grow = anchor.height * 0.08;
        let body_cx = anchor.x + anchor.width * 0.5;
        let body_cy = anchor.y + anchor.height * 0.5;
        let body_hx = ((anchor.width * 0.5) * sk + grow * st.sw_x.x).max(2.0);
        let body_hy = ((anchor.height * 0.5) * sk + grow * st.sw_y.x).max(2.0);

        let p = st.open.x;
        let t = p.clamp(0.0, 1.0);
        let show_panel = state.open || t > 0.004;
        let along_y = matches!(side, GlassPopupSide::Bottom | GlassPopupSide::Top);
        let ease = |leads: bool| -> f32 {
            if p >= 1.0 {
                p
            } else if leads {
                1.0 - (1.0 - p.max(0.0)).powf(1.6)
            } else {
                p.max(0.0).powf(1.4)
            }
        };
        let px = if show_panel { ease(!along_y) } else { 0.0 };
        let py = if show_panel { ease(along_y) } else { 0.0 };
        let hx = lerp(body_hx, panel_rect.width * 0.5, px).max(1.0);
        let hy = lerp(body_hy, panel_rect.height * 0.5, py).max(1.0);
        let cx = lerp(body_cx, panel_rect.x + panel_rect.width * 0.5, px);
        let cy = lerp(body_cy, panel_rect.y + panel_rect.height * 0.5, py);
        let half = hx.min(hy);
        let own = lerp(body_hx.min(body_hy), 24.0_f32.min(half), t);
        let round_r = half.min(own.max(2.0 * 0.34 * half));
        let radius = if show_panel {
            half.min(lerp(own, round_r, 1.0 - smooth(0.35, 0.80, t)))
        } else {
            half
        };
        let visual_bounds = Rect {
            x: cx - hx,
            y: cy - hy,
            width: hx * 2.0,
            height: hy * 2.0,
        };
        let out_reach = smooth(0.0, 48.0, 2.0 * (hx - body_hx).max(hy - body_hy));
        let card = if show_panel { smooth(0.0, 0.30, t) } else { 0.0 };

        // 5. Material & optics (`glass-popup.tsx:835-866, 992-1017`).
        let (card_tint, border_col, border_alpha, cover, card_cover, is_light) = if let Some(fill) = anchor_fill {
            let luma = 0.2126 * fill.0 as f32 + 0.7152 * fill.1 as f32 + 0.0722 * fill.2 as f32;
            let light = luma > 128.0;
            let border = if light { Color(0, 0, 0, 255) } else { Color(255, 255, 255, 255) };
            let ba = if light { 0.08 } else { 0.79 };
            (fill, border, ba, 1.0_f32, 0.92_f32, light)
        } else {
            let (ct, bc, ba, cc, light) = self.surface_card_material(None);
            (ct, bc, ba, 0.60_f32, cc, light)
        };
        let trig_tint = anchor_fill.unwrap_or(if is_light { Color(255, 255, 255, 255) } else { Color(0, 0, 0, 255) });

        // Soft CSS shadow behind the growing card (`0 20px 48px oklch(0 0 0 / .105)` light, `.34` dark).
        if out_reach > 0.01 {
            let sh_alpha = ((if is_light { 27.0 } else { 87.0 }) * out_reach).round() as u8;
            if sh_alpha > 0 {
                self.commands.push(DrawCommand::Shadow {
                    bounds: visual_bounds,
                    radius,
                    offset: [0.0, if is_light { 20.0 } else { 22.0 }],
                    blur: if is_light { 48.0 } else { 55.0 },
                    spread: 0.0,
                    color: Color(0, 0, 0, sh_alpha),
                });
            }
        }

        let small = 1.0 - smooth(2.0, 2.4, anchor.width / anchor.height.max(1.0));
        let reach_base = lerp(1.65, 0.7, small);
        let spread_base = lerp(3.0, 0.7, small);
        let glow_vec = if st.glow.x > 0.004 {
            let r = anchor.height * st.sw_scale.x.max(0.5) * (reach_base + spread_base * st.glow_spread.x.clamp(0.0, 1.0));
            [st.glow_at[0] + (body_cx - cx), st.glow_at[1] + (body_cy - cy), r, st.glow.x.max(0.0) * 3.55]
        } else {
            [0.0; 4]
        };
        let bg = self.ui.theme.background;
        let page_l = (0.2126 * bg.0 as f32 + 0.7152 * bg.1 as f32 + 0.0722 * bg.2 as f32) / 255.0;
        let light_strength = lerp(0.16, 0.30, smooth(0.25, 0.6, page_l));
        let shine = st.trig_light.x.clamp(0.0, 1.0);
        let light_vec = if shine > 0.002 {
            let span = (0.9 * (hx * 2.0).max(hy * 2.0)).clamp(36.0, 180.0);
            [st.trig_light_at[0] + (body_cx - cx), st.trig_light_at[1] + (body_cy - cy), span, shine * light_strength]
        } else {
            [0.0; 4]
        };

        // Match upstream `unit = anchor.height * sc / 120` when panel grows taller than anchor.
        let panel_short = visual_bounds.width.min(visual_bounds.height).max(1.0);
        let unit_scale = (anchor.height * st.sw_scale.x.max(0.5)) / panel_short;
        let strength = 1.0 - card;
        let lens_color = Color(
            lerp(trig_tint.0 as f32, card_tint.0 as f32, card).round() as u8,
            lerp(trig_tint.1 as f32, card_tint.1 as f32, card).round() as u8,
            lerp(trig_tint.2 as f32, card_tint.2 as f32, card).round() as u8,
            255,
        );
        let mut lens = self.build_glass_lens(
            visual_bounds,
            GlassSurface {
                // `glass-popup.tsx:866, 1011`: always textured (`refraction`) with `frost = lerp(cover, cardCover, card)`.
                // For `data-glass-fill` (`cover = 1.0`), `mix(glass, color, 1.0)` runs AFTER `topDim`, preserving pure white brightness!
                material: GlassMaterial::Clear,
                tint: Some(lens_color),
                radius,
                frost: lerp(cover, card_cover, card),
                strength,
                elevation: 0.85 + 0.85 * t,
                pointer_glow: None,
                glow_amount: 0.0,
                enabled,
            },
        );
        lens.fresnel = strength;
        lens.refract = if lens.textured { 44.0 * unit_scale } else { 0.0 };
        lens.dispersion = if lens.textured { lerp(0.12, 0.0, card) } else { 0.0 };
        lens.bevel = 50.4 * unit_scale;
        lens.frost_blur = 10.25 * card;
        lens.frost_mix = 0.89;
        lens.frost_edge = 1.15;
        lens.saturation = lerp(1.0, 1.5, card);
        lens.bend_curve = lerp(1.6, 12.0, card);
        lens.bend_depth = lerp(1.0, 0.7, card);
        lens.border = border_col;
        lens.border_width = 0.3;
        lens.border_alpha = card * border_alpha;
        lens.shadow = 0.12 * lerp(0.55, 1.0, t);
        lens.shadow_softness = 34.0 * lerp(0.6, 1.0, t);
        lens.shadow_offset = 22.0 * lerp(0.5, 1.0, t);
        lens.glow = glow_vec;
        lens.pointer_light = light_vec;
        self.paint_glass_lens(lens);

        // 6. Trigger label (`...`) fades out over `0.02..0.30`.
        let label_alpha = if show_panel { 1.0 - smooth(0.02, 0.30, t) } else { 1.0 };
        if label_alpha > 0.01 {
            let trig_rect = Rect {
                x: body_cx - body_hx,
                y: body_cy - body_hy,
                width: body_hx * 2.0,
                height: body_hy * 2.0,
            };
            paint_trigger_content(self, trig_rect, label_alpha);
        }
        self.semantic(trig_resp, Role::Button, trigger_label, state.open, None, None, None);

        // 7. Menu content (`0.40..0.90`) clipped cleanly to the growing rounded glass body.
        let content_alpha = state.stretch.list_out;
        if show_panel && content_alpha > 0.01 {
            let cstate = GlassGrowContentState {
                bounds: panel_rect,
                visual_bounds,
                radius,
                alpha: content_alpha,
                is_light,
            };
            let mut close_requested = false;
            self.within_rounded_layer(visual_bounds, radius, |f| {
                close_requested = paint_content(f, cstate);
            });
            if close_requested {
                state.open = false;
                self.request_animation();
            }
        }

        GlassPopupFrame {
            bounds: visual_bounds,
            progress: t,
            visible: show_panel,
            dismissed,
        }
    }

    /// Animate and paint a `GlassPopup` surface emerging from `anchor` (`Morph`, `Grow`, or legacy `Stretch`).
    #[allow(clippy::too_many_arguments)]
    pub fn glass_popup_surface(
        &mut self,
        id: u64,
        anchor: Rect,
        target_size: [f32; 2],
        state: &mut GlassPopupState,
        opening: GlassPopupOpening,
        side: GlassPopupSide,
        material: GlassMaterial,
        tint: Option<Color>,
        tempo: GlassTempo,
        content: impl FnOnce(&mut Self, Rect, f32),
    ) -> GlassPopupFrame {
        let target = if state.open { 1.0 } else { 0.0 };
        let pace = if state.open { 1.0 } else { 1.7 }; // MORPH.closePace = 1.7
        let (main_t, cross_t, calm_t) = match opening {
            GlassPopupOpening::Morph => {
                let main_s = tempo.spring(Spring::from_omega_zeta(30.0 * pace, 1.0));
                let cross_s = tempo.spring(Spring::from_omega_zeta(16.0 * pace, 0.58));
                let calm_s = tempo.spring(Spring::from_omega_zeta(12.0 * pace, 1.0));
                let m = self.animate_spring(id, 220, target, target, main_s).value;
                let c = self.animate_spring(id, 221, target, target, cross_s).value;
                let k = self.animate_spring(id, 222, target, target, calm_s).value;
                (m, c, k)
            }
            GlassPopupOpening::Stretch => {
                let s = tempo.spring(Spring::from_omega_zeta(if state.open { 11.0 } else { 26.0 }, if state.open { 1.0 } else { 0.7 }));
                let p = self.animate_spring(id, 220, target, target, s).value;
                (p, p, p.clamp(0.0, 1.0))
            }
            GlassPopupOpening::Grow => {
                let main_s = tempo.spring(Spring::from_omega_zeta(26.0 * pace, 0.82));
                let cross_s = tempo.spring(Spring::from_omega_zeta(18.0 * pace, 0.74));
                let m = self.animate_spring(id, 220, target, target, main_s).value;
                let c = self.animate_spring(id, 221, target, target, cross_s).value;
                (m, c, m.clamp(0.0, 1.0))
            }
        };
        let alpha = calm_t.clamp(0.0, 1.0);
        let content_alpha = (calm_t / 0.75).clamp(0.0, 1.0);

        if !state.open && main_t <= 0.01 && cross_t <= 0.01 && alpha <= 0.01 {
            return GlassPopupFrame {
                bounds: anchor,
                progress: 0.0,
                visible: false,
                dismissed: false,
            };
        }

        let gap = match opening {
            GlassPopupOpening::Stretch => 12.0 * main_t.clamp(0.0, 1.15),
            GlassPopupOpening::Morph => 0.0,
            GlassPopupOpening::Grow => 6.0 * main_t.clamp(0.0, 1.15),
        };

        let final_rect = match (opening, side) {
            (GlassPopupOpening::Morph, _) => Rect {
                x: anchor.x + (anchor.width - target_size[0]) * 0.5,
                y: anchor.y + (anchor.height - target_size[1]) * 0.5,
                width: target_size[0],
                height: target_size[1],
            },
            (_, GlassPopupSide::Bottom) => Rect {
                x: anchor.x + (anchor.width - target_size[0]) * 0.5,
                y: anchor.y + anchor.height + gap,
                width: target_size[0],
                height: target_size[1],
            },
            (_, GlassPopupSide::Top) => Rect {
                x: anchor.x + (anchor.width - target_size[0]) * 0.5,
                y: anchor.y - target_size[1] - gap,
                width: target_size[0],
                height: target_size[1],
            },
            (_, GlassPopupSide::Right) => Rect {
                x: anchor.x + anchor.width + gap,
                y: anchor.y,
                width: target_size[0],
                height: target_size[1],
            },
            (_, GlassPopupSide::Left) => Rect {
                x: anchor.x - target_size[0] - gap,
                y: anchor.y,
                width: target_size[0],
                height: target_size[1],
            },
        };

        let w = lerp(anchor.width, final_rect.width, cross_t).max(4.0);
        let h = lerp(anchor.height, final_rect.height, main_t).max(4.0);
        let cx = lerp(anchor.x + anchor.width * 0.5, final_rect.x + final_rect.width * 0.5, cross_t.clamp(0.0, 1.0));
        let cy = lerp(anchor.y + anchor.height * 0.5, final_rect.y + final_rect.height * 0.5, main_t.clamp(0.0, 1.0));
        let bounds = Rect {
            x: cx - w * 0.5,
            y: cy - h * 0.5,
            width: w,
            height: h,
        };

        let mut dismissed = false;
        if state.open {
            if let Some(key) = self.input.key {
                if key.pressed && key.key == Key::Escape {
                    state.open = false;
                    dismissed = true;
                    self.key_consumed = true;
                }
            }
            if !dismissed && self.input.pressed {
                if let Some(ptr) = self.input.pointer {
                    if !bounds.contains(ptr) && !anchor.contains(ptr) {
                        state.open = false;
                        dismissed = true;
                    }
                }
            }
        }

        // Exact SURFACE_CARD optics from glass-popup.tsx.
        let (card_tint, border_col, border_alpha, card_cover, is_light) = self.surface_card_material(tint);
        let corner_r = lerp(anchor.height * 0.5, 24.0, alpha);
        let sh_alpha = ((if is_light { 27.0 } else { 87.0 }) * alpha).round() as u8;
        if sh_alpha > 0 {
            self.commands.push(DrawCommand::Shadow {
                bounds,
                radius: corner_r,
                offset: [0.0, if is_light { 20.0 } else { 22.0 }],
                blur: if is_light { 48.0 } else { 55.0 },
                spread: 0.0,
                color: Color(0, 0, 0, sh_alpha),
            });
        }
        let panel_short = bounds.width.min(bounds.height).max(1.0);
        let unit_scale = (anchor.height / panel_short).clamp(0.15, 1.0);
        let mut lens = self.build_glass_lens(
            bounds,
            GlassSurface {
                material: if matches!(material, GlassMaterial::Tinted) { GlassMaterial::Tinted } else { GlassMaterial::Clear },
                tint: Some(card_tint),
                radius: corner_r,
                frost: card_cover,
                strength: 1.0 - alpha,
                elevation: 0.9 + 0.6 * alpha,
                pointer_glow: None,
                glow_amount: 0.0,
                enabled: true,
            },
        );
        lens.fresnel = 1.0 - alpha;
        lens.refract = 44.0 * unit_scale;
        lens.bevel = 50.4 * unit_scale;
        lens.dispersion = 0.12 * (1.0 - alpha);
        lens.frost = card_cover;
        lens.frost_blur = 10.25 * alpha;
        lens.frost_mix = 0.89;
        lens.frost_edge = 1.15;
        lens.saturation = 1.5;
        lens.bend_curve = 12.0;
        lens.bend_depth = 0.7;
        lens.radial_bend = false;
        lens.border = border_col;
        lens.border_alpha = border_alpha * alpha;
        lens.border_width = 0.3;
        lens.shadow = 0.0;
        self.paint_glass_lens(lens);

        if content_alpha > 0.03 {
            self.within_rounded_layer(bounds, corner_r, |f| {
                content(f, bounds, content_alpha);
            });
        }

        GlassPopupFrame {
            bounds,
            progress: alpha,
            visible: true,
            dismissed,
        }
    }

    /// Morph (`opening: 'morph'`, `glass-popup.tsx` + `MORPH` in `engine.ts`):
    /// the control itself unfolds centered over `anchor` into a `SURFACE_CARD` panel,
    /// staying round (`cornersFrom: 0.3`) while expanding (`openSpeed=30/1.0`, `crossSpeed=16/0.58`,
    /// Morph (`opening: 'morph'`, `glass-popup.tsx` + `MORPH` / `MORPH_GLOW` in `engine.ts`):
    /// unified trigger + morphing surface. On open, throws the control down (`kick=8, weight=8, throw=80`),
    /// waits `openDelay=0.10s`, unfolds round (`open=30/1.0`, `cross=16/0.58`, `calm=12/1.0`, `cornersFrom=0.3`)
    /// carried `drop=60px` above its final position, then lowers gently after `dropDelay=0.20s` (`dropSpeed=9/1.0`)
    /// while scaling content (`zoomX/zoomY`) and flashing `MORPH_GLOW`.
    /// On close (`closeSoft=1`), content fades ahead in `closeFade=0.12s` and the glass glides back into the pill
    /// on one critically-damped soft spring (`closeSpeed=14/1.0`, zero bounce, zero flood glow).
    #[allow(clippy::too_many_arguments)]
    pub fn glass_popup_morph_with_trigger(
        &mut self,
        id: u64,
        anchor: Rect,
        trigger_label: &str,
        panel_size: [f32; 2],
        state: &mut GlassPopupState,
        tint: Option<Color>,
        tempo: GlassTempo,
        paint_trigger: impl FnOnce(&mut Self, Rect, f32),
        content: impl FnOnce(&mut Self, Rect, f32, bool),
    ) -> GlassPopupFrame {
        let now = self.input.time;
        let reduced = self.reduced_motion();
        let pace = if matches!(tempo, GlassTempo::Quick) { 1.35 } else { 1.0 };

        let mut st = state.morph;
        let dt = if st.last_time.is_nan() {
            0.0
        } else {
            ((now - st.last_time) as f32).clamp(0.0, 0.05) * pace
        };
        st.last_time = now;

        // 1. Trigger interaction (when closed or settling back).
        let is_morphing = state.open || st.open.x > 0.004 || st.cross.x > 0.004 || st.calm.x > 0.004;
        let trig_resp = self.interact(id, anchor, !state.open);
        let ptr = self.input.pointer;
        let pressed_now = trig_resp.pressed;
        if pressed_now && !st.prev_pressed {
            st.trigger_glow(anchor, ptr, 1.0, false);
            st.light_at = ptr.map_or([0.0, 0.0], |p| [p[0] - (anchor.x + anchor.width * 0.5), p[1] - (anchor.y + anchor.height * 0.5)]);
            st.light_held = true;
        }
        if !pressed_now && st.prev_pressed {
            st.light_held = false;
        }
        st.prev_pressed = pressed_now;

        if trig_resp.clicked && !state.open {
            state.open = true;
            st.trigger_glow(anchor, ptr, 1.0, true);
            st.open_pointer = ptr;
            st.pointer_moved_since_open = false;
        }
        if state.open {
            if let (Some(p0), Some(p1)) = (st.open_pointer, ptr) {
                if (p1[0] - p0[0]).hypot(p1[1] - p0[1]) > 4.0 {
                    st.pointer_moved_since_open = true;
                }
            }
        }

        // 2. Step hover / press / pull springs on the trigger.
        let mut moving = false;
        let hover_t = if !state.open && trig_resp.hovered { 1.0 } else { 0.0 };
        let press_t = if !state.open && pressed_now { 1.0 } else { 0.0 };
        let (target_px, target_py) = if !state.open && pressed_now {
            if let Some(p) = ptr {
                let dx = p[0] - (anchor.x + anchor.width * 0.5);
                let dy = p[1] - (anchor.y + anchor.height * 0.5);
                (rubber_band(dx * 0.22, 10.0, 0.55), rubber_band(dy * 0.22, 10.0, 0.55))
            } else {
                (0.0, 0.0)
            }
        } else {
            (0.0, 0.0)
        };
        if dt > 0.0 && !reduced {
            moving |= step_spring(&mut st.sw_x, hover_t, 17.0, 0.42, dt);
            moving |= step_spring(&mut st.sw_y, hover_t, 12.0, 0.34, dt);
            moving |= step_spring(&mut st.sw_press, press_t, 16.0, 0.60, dt);
            moving |= step_spring(&mut st.pull_x, target_px, 14.0, 0.65, dt);
            moving |= step_spring(&mut st.pull_y, target_py, 14.0, 0.65, dt);
        } else if reduced {
            st.sw_x.x = hover_t;
            st.sw_y.x = hover_t;
            st.sw_press.x = press_t;
            st.pull_x.x = 0.0;
            st.pull_y.x = 0.0;
        }

        // 3. Step MORPH_GLOW & LIGHT (engine.ts: hold=0.5, riseSpeed=32, fadeSpeed=4.2, spreadSpeed=7).
        if dt > 0.0 && !reduced {
            let holding = st.glow_hold > 0.0;
            if holding {
                st.glow_hold = (st.glow_hold - dt).max(0.0);
                moving = true;
            }
            let g_target = if holding { st.glow_level } else { 0.0 };
            let g_omega = if g_target > st.glow.x { 32.0 } else { 9.5 };
            moving |= step_spring(&mut st.glow, g_target, g_omega, 1.0, dt);
            if st.glow.x > 0.005 {
                let s_target = if st.glow_wide && state.open { 1.0 } else { 0.35 };
                moving |= step_spring(&mut st.glow_spread, s_target, 7.0, 1.0, dt);
            } else {
                st.glow_spread = SpringVal::default();
                st.glow_wide = false;
            }
            let l_target = if st.light_held { 1.0 } else { 0.0 };
            let l_omega = if st.light_held { 32.0 } else { 8.0 };
            moving |= step_spring(&mut st.light, l_target, l_omega, 1.0, dt);
        } else if reduced {
            st.glow = SpringVal::default();
            st.light = SpringVal::default();
        }

        // 4. Step verbatim MORPH open / close physics (glass-popup.tsx lines 1147-1200).
        let goal = if state.open { 1.0_f32 } else { 0.0_f32 };
        if reduced {
            st.open.x = goal;
            st.cross.x = goal;
            st.calm.x = goal;
            st.drop.x = goal;
            st.recoil = SpringVal::default();
            st.content_out = goal;
            st.pushed = state.open;
        } else {
            let heavy = 8.0_f32; // MORPH.weight = 8
            if state.open && !st.pushed {
                st.pushed = true;
                if st.open.x > 0.02 {
                    st.waited = 0.20; // reopen mid-close: skip throw & wait
                } else {
                    st.waited = 0.0;
                    st.recoil.v += 8.0 / heavy; // MORPH.kick / heavy = 1.0
                }
                moving = true;
            }
            if !state.open {
                st.pushed = false;
                st.glow_wide = false; // surface on its way back in is never lit whole
            }
            if dt > 0.0 {
                let held = state.open && st.waited < 0.10; // MORPH.openDelay = 0.10s
                if state.open {
                    st.waited += dt;
                }
                let back_omega = 14.0_f32; // MORPH.closeSpeed = 14, closeSoft = 1
                let m1 = held || step_spring(&mut st.open, goal, if state.open { 30.0 } else { back_omega }, 1.0, dt);
                let m2 = held || step_spring(&mut st.cross, goal, if state.open { 16.0 } else { back_omega }, if state.open { 0.58 } else { 1.0 }, dt);
                let m3 = held || step_spring(&mut st.calm, goal, if state.open { 12.0 } else { back_omega }, 1.0, dt);
                let falls = state.open && st.waited >= 0.20; // MORPH.dropDelay = 0.20s
                let m5 = (state.open && !falls) || step_spring(&mut st.drop, if falls { 1.0 } else { goal }, if state.open { 9.0 } else { back_omega }, 1.0, dt);
                let swing_omega = if state.open { 17.5 / heavy.sqrt() } else { back_omega };
                let swing_zeta = if state.open { 0.6 } else { 1.0 };
                let mut m4 = step_spring(&mut st.recoil, 0.0, swing_omega, swing_zeta, dt);
                if m4 && st.recoil.x.abs() < 0.006 && st.recoil.v.abs() < 0.02 {
                    st.recoil = SpringVal::default();
                    m4 = false;
                }
                // Content alpha: opens with `smooth(0, 0.75, calm)`, closes ahead in `closeFade=0.12s`.
                let follows = smooth(0.0, 0.75, st.calm.x.clamp(0.0, 1.0));
                if !state.open {
                    st.content_out = (st.content_out - dt / 0.12).max(0.0).min(follows);
                } else {
                    st.content_out = follows;
                }
                if !state.open && st.open.x.max(st.cross.x).max(st.calm.x) < 0.004 {
                    st.open = SpringVal::default();
                    st.cross = SpringVal::default();
                    st.calm = SpringVal::default();
                    st.drop = SpringVal::default();
                    st.recoil = SpringVal::default();
                    st.content_out = 0.0;
                } else {
                    moving |= m1 || m2 || m3 || m4 || m5 || st.content_out > 0.004;
                }
            } else if state.open || is_morphing {
                moving = true;
            }
        }

        if moving {
            self.request_animation();
        }

        // 5. Compute exact body & morph geometry (glass-popup.tsx lines 576, 629-662).
        let anchor_cx = anchor.x + anchor.width * 0.5;
        let anchor_cy = anchor.y + anchor.height * 0.5;
        let press_k = lerp(1.0, 1.08, st.sw_press.x.clamp(-0.12, 1.15));
        let grow = (anchor.height * 0.08).min(6.0);
        let body_hx = (anchor.width * 0.5 * press_k + grow * st.sw_x.x).max(4.0);
        let body_hy = (anchor.height * 0.5 * press_k + grow * st.sw_y.x).max(4.0);
        let body_cx = anchor_cx + st.pull_x.x;
        let body_cy = anchor_cy + st.pull_y.x + 80.0 * st.recoil.x; // way=+1, MORPH.throw=80

        let tall = (panel_size[1] - anchor.height).abs() >= (panel_size[0] - anchor.width).abs();
        let lead = st.open.x;
        let follow = st.cross.x;
        let hx = lerp(body_hx, panel_size[0] * 0.5, if tall { follow } else { lead }).max(1.0);
        let hy = lerp(body_hy, panel_size[1] * 0.5, if tall { lead } else { follow }).max(1.0);
        let cx = lerp(body_cx, anchor_cx, if tall { follow } else { lead });
        let lead_c = lead.clamp(0.0, 1.0);
        // Carried MORPH.drop=60px above final place while growing, then lowers on `drop` spring!
        let cy = lerp(body_cy, anchor_cy, if tall { lead } else { follow })
            - 60.0 * (lead_c - st.drop.x.min(lead_c));
        let bounds = Rect {
            x: cx - hx,
            y: cy - hy,
            width: hx * 2.0,
            height: hy * 2.0,
        };

        // Escape / outside-click dismissal (when open).
        let mut dismissed = false;
        if state.open {
            if let Some(key) = self.input.key {
                if key.pressed && key.key == Key::Escape {
                    state.open = false;
                    dismissed = true;
                    self.key_consumed = true;
                }
            }
            if !dismissed && self.input.pressed {
                if let Some(p) = ptr {
                    if !bounds.contains(p) && !anchor.contains(p) {
                        state.open = false;
                        dismissed = true;
                    }
                }
            }
        }

        // 6. Paint unified glass lens (seamless transition from Clear button glass to SURFACE_CARD!).
        let calm_c = st.calm.x.clamp(0.0, 1.0);
        let card = smooth(0.0, 0.05, calm_c); // MORPH.frostFrom=0, frostTo=0.05
        let corner_t = smooth(0.3, 1.0, calm_c); // MORPH.cornersFrom=0.3
        let round_r = hx.min(hy);
        let corner_r = lerp(round_r, 24.0_f32.min(round_r), corner_t).min(hx).min(hy);

        let (card_tint, border_col, border_alpha, card_cover, is_light) = self.surface_card_material(tint);
        let out_shadow = smooth(0.0, 48.0, 2.0 * (hx - body_hx).max(hy - body_hy));
        let sh_alpha = ((if is_light { 27.0 } else { 87.0 }) * out_shadow).round() as u8;
        if sh_alpha > 0 {
            self.commands.push(DrawCommand::Shadow {
                bounds,
                radius: corner_r,
                offset: [0.0, if is_light { 20.0 } else { 22.0 }],
                blur: if is_light { 48.0 } else { 55.0 },
                spread: 0.0,
                color: Color(0, 0, 0, sh_alpha),
            });
        }

        let panel_short = bounds.width.min(bounds.height).max(1.0);
        let unit_scale = (anchor.height / panel_short).clamp(0.18, 1.0);
        let mut lens = self.build_glass_lens(
            bounds,
            GlassSurface {
                material: GlassMaterial::Clear,
                tint: Some(card_tint),
                radius: corner_r,
                frost: card_cover,
                strength: (1.0 - card).max(0.0),
                elevation: lerp(0.85, 1.5, calm_c),
                pointer_glow: None,
                glow_amount: 0.0,
                enabled: true,
            },
        );
        lens.fresnel = 1.0 - card;
        lens.refract = 44.0 * unit_scale;
        lens.bevel = 50.4 * unit_scale;
        lens.dispersion = 0.12 * (1.0 - card);
        lens.frost = card_cover;
        lens.frost_blur = 10.25 * card;
        lens.frost_mix = 0.89;
        lens.frost_edge = 1.15;
        lens.saturation = 1.5;
        lens.bend_curve = 12.0;
        lens.bend_depth = 0.7;
        lens.radial_bend = false;
        lens.edge_clear = 0.2 * (1.0 - card);
        lens.border = border_col;
        lens.border_alpha = border_alpha * card;
        lens.border_width = 0.3;
        lens.shadow = 0.12 * 0.55 * (1.0 - card);
        lens.shadow_softness = 34.0 * 0.6;
        lens.shadow_offset = 22.0 * 0.5;

        // Exact MORPH_GLOW widening INSIDE the morphing circle/card (no outer square halo!).
        let glow_shine = st.glow.x.clamp(0.0, 2.5);
        if glow_shine > 0.004 {
            let wide_r = 2.0 * 1.15 * hx.hypot(hy);
            let trig_r = (anchor.height * 1.5).max(48.0);
            let spread = st.glow_spread.x.clamp(0.0, 1.0);
            let r = lerp(trig_r, wide_r, if st.glow_wide && state.open { spread } else { 0.0 });
            let gx = lerp(st.glow_at[0], 0.0, if st.glow_wide && state.open { spread } else { 0.0 });
            let gy = lerp(st.glow_at[1], 0.0, if st.glow_wide && state.open { spread } else { 0.0 });
            lens.glow = [gx, gy, r, (glow_shine * 1.25).min(2.4)];
            lens.glow_halo = [0.0, 0.0];
        }
        let light_shine = st.light.x.clamp(0.0, 1.0);
        if light_shine > 0.004 && card < 0.5 {
            let span = (0.9 * 2.0 * body_hx.max(body_hy)).clamp(36.0, 180.0);
            lens.pointer_light = [st.light_at[0], st.light_at[1], span, light_shine * 0.28];
        }
        self.paint_glass_lens(lens);

        // 7. Paint trigger label (fades out at MORPH.labelOut=0.02; on close, triggers `<GlassPopupText>`
        //    letter-by-letter reveal out of blur & dark: `duration=0.40s, gap=0.01s, blur=10px`).
        if lead_c > 0.05 {
            st.was_morphed = true;
            st.label_in_t = 10.0;
        } else if !state.open && lead_c <= 0.02 && st.was_morphed {
            st.was_morphed = false;
            st.label_in_t = if reduced { 10.0 } else { 0.0 };
        } else if st.label_in_t < 0.70 {
            st.label_in_t += dt;
            if st.label_in_t < 0.70 && !reduced {
                self.request_animation();
            }
        }
        state.morph.was_morphed = st.was_morphed;
        state.morph.label_in_t = st.label_in_t;

        let label_alpha = 1.0 - smooth(0.0, 0.02, lead_c);
        if label_alpha > 0.02 {
            let body_rect = Rect {
                x: body_cx - body_hx,
                y: body_cy - body_hy,
                width: body_hx * 2.0,
                height: body_hy * 2.0,
            };
            paint_trigger(self, body_rect, label_alpha);
        }
        self.semantic(trig_resp, Role::Button, trigger_label, state.open, None, None, None);

        // 8. Paint zoomed + clipped panel content (`zoomX`, `zoomY`, `content_out`).
        let content_alpha = st.content_out.clamp(0.0, 1.0);
        if content_alpha > 0.02 {
            let fx = (hx / (panel_size[0] * 0.5).max(1.0)).max(0.05);
            let fy = (hy / (panel_size[1] * 0.5).max(1.0)).max(0.05);
            let even = (fx * fy).sqrt().max(0.05);
            let zoom_x = (even * (fx / even).clamp(1.0 / 1.06, 1.06)).clamp(0.1, 1.5);
            let zoom_y = (even * (fy / even).clamp(1.0 / 1.06, 1.06)).clamp(0.1, 1.5);
            let final_rect = Rect {
                x: cx - panel_size[0] * 0.5,
                y: cy - panel_size[1] * 0.5,
                width: panel_size[0],
                height: panel_size[1],
            };
            let allow_hover = st.pointer_moved_since_open;
            self.within_rounded_layer(bounds, corner_r, |f| {
                f.push_transform([cx, cy], [0.0, 0.0], [zoom_x, zoom_y], 0.0);
                content(f, final_rect, content_alpha, allow_hover);
                f.pop_transform();
            });
        }

        state.morph = st;
        GlassPopupFrame {
            bounds,
            progress: calm_c,
            visible: is_morphing,
            dismissed,
        }
    }

    /// Compute `(opacity, brightness)` for glyph `index` during `<GlassPopupText>` closing reveal
    /// (`LETTER = { duration: 0.40s, gap: 0.01s }`, `ease-out`).
    pub fn glass_popup_glyph_reveal(index: usize, reveal_elapsed: Option<f32>) -> (f32, f32) {
        let Some(t) = reveal_elapsed else {
            return (1.0, 1.0);
        };
        let raw = ((t - index as f32 * 0.01) / 0.40).clamp(0.0, 1.0);
        let p = crate::timing::Easing::Cubic([0.0, 0.0, 0.58, 1.0]).sample(raw);
        (p, p)
    }

    /// Paint trigger text with verbatim `<GlassPopupText>` letter-by-letter reveal out of blur & dark
    /// when a morphing popup closes (`duration = 0.40s`, `gap = 0.01s`, `blur = 10px -> 0`).
    pub fn glass_popup_text(
        &mut self,
        rect: Rect,
        text: &str,
        color: Color,
        style: crate::TextStyle,
        alpha: f32,
        reveal_elapsed: Option<f32>,
    ) {
        let Some(t) = reveal_elapsed else {
            self.styled_text(rect, text, color.opacity(alpha), style);
            return;
        };
        let mut x = rect.x;
        let char_style = crate::TextStyle { align: 0, padding: 0.0, ..style };
        if style.align == 1 {
            let total_w = self.text_width(text, char_style);
            x = rect.x + (rect.width - total_w) * 0.5;
        }
        for (idx, ch) in text.chars().enumerate() {
            let s = ch.to_string();
            let cw = self.text_width(&s, char_style);
            let (p, bright) = Self::glass_popup_glyph_reveal(idx, Some(t));
            let a = p * alpha;
            if a > 0.01 {
                let lit = Color(
                    (color.0 as f32 * bright).round() as u8,
                    (color.1 as f32 * bright).round() as u8,
                    (color.2 as f32 * bright).round() as u8,
                    (color.3 as f32 * a).round() as u8,
                );
                let blur = (1.0 - p) * 10.0;
                if blur > 0.8 {
                    let spread = blur * 0.35;
                    let halo = Color(lit.0, lit.1, lit.2, (lit.3 as f32 * 0.28 * (1.0 - p)).round() as u8);
                    self.styled_text(Rect { x: x - spread, y: rect.y, width: cw + 4.0, height: rect.height }, &s, halo, char_style);
                    self.styled_text(Rect { x: x + spread, y: rect.y, width: cw + 4.0, height: rect.height }, &s, halo, char_style);
                }
                self.styled_text(Rect { x, y: rect.y, width: cw + 4.0, height: rect.height }, &s, lit, char_style);
            }
            x += cw;
        }
    }

    /// Compatibility wrapper for `glass_popup_morph` without a trigger callback.
    #[allow(clippy::too_many_arguments)]
    pub fn glass_popup_morph(
        &mut self,
        id: u64,
        anchor: Rect,
        panel_size: [f32; 2],
        state: &mut GlassPopupState,
        tint: Option<Color>,
        tempo: GlassTempo,
        content: impl FnOnce(&mut Self, Rect, f32),
    ) -> GlassPopupFrame {
        self.glass_popup_morph_with_trigger(
            id,
            anchor,
            "",
            panel_size,
            state,
            tint,
            tempo,
            |_, _, _| {},
            |f, r, a, _| content(f, r, a),
        )
    }
}
