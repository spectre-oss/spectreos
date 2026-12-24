//! Bounded, deterministic motion state. No threads, timers, dependencies or disk caches.
//!
//! Standard effects spring parameters are taken from AndroidX StandardMotionTokens,
//! Copyright 2024 The Android Open Source Project, Apache-2.0. See
//! docs/implementation-progress.md and reference-licenses/compose-material3/LICENSE.txt.
//! The analytic oscillator implementation below is independently written for Bhoo.
use crate::fast_hash::FastHashMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MotionPreference {
    #[default]
    Full,
    Reduced,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MotionScheme {
    #[default]
    Standard,
    Expressive,
}
impl MotionScheme {
    pub fn spatial(self) -> Spring {
        match self {
            Self::Standard => Spring::SPATIAL,
            Self::Expressive => Spring {
                stiffness: 380.0,
                damping: 0.8,
            },
        }
    }
    pub fn fast_spatial(self) -> Spring {
        match self {
            Self::Standard => Spring {
                stiffness: 1400.0,
                damping: 0.9,
            },
            Self::Expressive => Spring {
                stiffness: 800.0,
                damping: 0.6,
            },
        }
    }
    pub fn slow_spatial(self) -> Spring {
        match self {
            Self::Standard => Spring {
                stiffness: 300.0,
                damping: 0.9,
            },
            Self::Expressive => Spring {
                stiffness: 200.0,
                damping: 0.8,
            },
        }
    }
}

/// Standard Material springs: critical effects and slightly underdamped spatial motion,
/// plus unclamped Liquid Glass spring presets (MIT, Bilal Abdullah Gürşen).
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    stiffness: f64,
    damping: f64,
}

impl Spring {
    pub const PROGRESS: Self = Self {
        stiffness: 50.0,
        damping: 1.0,
    };
    pub const EFFECTS: Self = Self {
        stiffness: 1600.0,
        damping: 1.0,
    };
    /// AndroidX StandardMotionTokens default spatial profile.
    pub const SPATIAL: Self = Self {
        stiffness: 700.0,
        damping: 0.9,
    };
    pub const FAST_EFFECTS: Self = Self {
        stiffness: 3800.0,
        damping: 1.0,
    };
    /// Liquid Glass press lens spring (`omega = 16`, `zeta = 0.6`).
    pub const LIQUID_PRESS: Self = Self {
        stiffness: 256.0,
        damping: 0.6,
    };
    /// Liquid Glass horizontal hover wobble (`omega = 17`, `zeta = 0.42`).
    pub const LIQUID_HOVER_X: Self = Self {
        stiffness: 289.0,
        damping: 0.42,
    };
    /// Liquid Glass vertical hover wobble (`omega = 12`, `zeta = 0.34`), out of phase with X.
    pub const LIQUID_HOVER_Y: Self = Self {
        stiffness: 144.0,
        damping: 0.34,
    };

    /// Construct a spring from stiffness (`omega^2`) and damping ratio (`zeta`).
    pub fn new(stiffness: f64, damping: f64) -> Self {
        Self {
            stiffness: stiffness.max(1.0),
            damping: damping.clamp(0.05, 4.0),
        }
    }

    /// Construct a spring from angular frequency `omega` (rad/s) and damping ratio `zeta`.
    pub fn from_omega_zeta(omega: f64, zeta: f64) -> Self {
        let omega = omega.max(1.0);
        Self {
            stiffness: omega * omega,
            damping: zeta.clamp(0.05, 4.0),
        }
    }

    /// Convert raw physical `(stiffness, damping, mass)` parameters to `(omega^2, zeta)`.
    pub fn from_stiffness_damping(stiffness: f64, damping: f64, mass: f64) -> Self {
        let k = stiffness.max(1.0);
        let m = mass.max(0.05);
        let omega = (k / m).sqrt();
        let zeta = (damping / (2.0 * (k * m).sqrt())).clamp(0.05, 4.0);
        Self::from_omega_zeta(omega, zeta)
    }

    /// Scale angular frequency by `factor` (e.g. for `Quick` tempo profiles).
    pub fn scaled_omega(self, factor: f64) -> Self {
        let factor = factor.max(0.1);
        Self {
            stiffness: (self.stiffness * factor * factor).max(1.0),
            damping: self.damping,
        }
    }
}

/// Sampled state of an unclamped spring track.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpringSample {
    pub value: f32,
    pub velocity: f32,
    pub moving: bool,
}

/// Hyperbolic rubber-band resistance for overdrag past a limit.
pub fn rubber_band(offset: f32, limit: f32, stiffness: f32) -> f32 {
    if !offset.is_finite() || limit <= 0.0 {
        return 0.0;
    }
    let s = stiffness.max(0.05);
    let abs = offset.abs();
    offset.signum() * (abs * limit) / (abs + limit * s)
}

/// Polynomial smooth minimum (Inigo Quilez), used for gooey droplet/neck SDF blending.
pub fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.0001 {
        return a.min(b);
    }
    let h = ((k - (a - b).abs()).max(0.0)) / k;
    a.min(b) - h * h * k * 0.25
}

/// Normalized `[0, 1]` gooey bridge cohesion strength between two shapes separated by `gap`.
pub fn cohesion_bridge(gap: f32, radius: f32, softness: f32) -> f32 {
    if softness <= 0.0001 {
        return if gap <= 0.0 { 1.0 } else { 0.0 };
    }
    let reach = (radius * 0.5 + softness).max(1.0);
    let t = (1.0 - (gap.max(0.0) / reach)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Copy, Debug)]
struct Track {
    value: f64,
    velocity: f64,
    target: f64,
    time: f64,
    seen: u64,
    spring: Spring,
}

impl Track {
    #[inline]
    fn advance(&mut self, time: f64, spring: Spring) {
        let dt = (time - self.time).max(0.0);
        self.time = time;
        if dt == 0.0 || (self.value == self.target && self.velocity == 0.0) {
            return;
        }
        // Effects are critically damped. Exact solution avoids frame-rate-dependent
        // Euler instability and catches up after long suspension without stepping a backlog.
        let omega = spring.stiffness.max(1.0).sqrt();
        let displacement = self.value - self.target;
        if spring.damping < 0.9995 {
            let rate = spring.damping * omega;
            let frequency = omega * (1.0 - spring.damping * spring.damping).sqrt();
            let c = (self.velocity + rate * displacement) / frequency;
            let phase = frequency * dt;
            let (sin_p, cos_p) = phase.sin_cos();
            let wave = displacement * cos_p + c * sin_p;
            let decay = (-rate * dt).exp();
            self.value = self.target + wave * decay;
            self.velocity =
                (frequency * (-displacement * sin_p + c * cos_p) - rate * wave) * decay;
        } else if spring.damping > 1.0005 {
            let root = (spring.damping * spring.damping - 1.0).sqrt();
            let r1 = -omega * (spring.damping - root);
            let r2 = -omega * (spring.damping + root);
            let c1 = (self.velocity - r2 * displacement) / (r1 - r2);
            let c2 = displacement - c1;
            let e1 = (r1 * dt).exp();
            let e2 = (r2 * dt).exp();
            self.value = self.target + c1 * e1 + c2 * e2;
            self.velocity = c1 * r1 * e1 + c2 * r2 * e2;
        } else {
            let c = self.velocity + omega * displacement;
            let decay = (-omega * dt).exp();
            self.value = self.target + (displacement + c * dt) * decay;
            self.velocity = (self.velocity - omega * c * dt) * decay;
        }
        let scale = self.target.abs().max(1.0);
        if (self.value - self.target).abs() < 0.0005 * scale && self.velocity.abs() < 0.01 * scale {
            self.value = self.target;
            self.velocity = 0.0;
        }
    }
    fn moving(self) -> bool {
        self.value != self.target || self.velocity != 0.0
    }
}

/// Retains only properties referenced during the current frame, up to `capacity`.
/// Targets are normalized [0,1] effects, not arbitrary geometry.
pub struct Motion {
    tracks: FastHashMap<(u64, u8), Track>,
    tweens: FastHashMap<(u64, u8), (crate::timing::Tween, u64)>,
    clocks: FastHashMap<(u64, u8), (f64, u64)>,
    capacity: usize,
    epoch: u64,
    time: f64,
    preference: MotionPreference,
    frame_requested: bool,
}

impl Default for Motion {
    fn default() -> Self {
        Self::new(4096)
    }
}

impl Motion {
    pub fn new(capacity: usize) -> Self {
        Self {
            tracks: FastHashMap::default(),
            tweens: FastHashMap::default(),
            clocks: FastHashMap::default(),
            capacity,
            epoch: 0,
            time: 0.0,
            preference: MotionPreference::Full,
            frame_requested: false,
        }
    }
    pub fn begin(&mut self, time: f64, preference: MotionPreference) {
        if time.is_finite() {
            self.time = time.max(self.time);
        }
        self.preference = preference;
        self.epoch = self.epoch.wrapping_add(1);
        self.frame_requested = false;
    }
    /// Request at least one more animation frame (for custom per-component springs/simulations).
    pub fn request_frame(&mut self) {
        self.frame_requested = true;
    }
    /// First encounter initializes at `initial`; use target for no entrance effect.
    /// Retargeting preserves the sampled presentation and velocity.
    pub fn effect(
        &mut self,
        id: u64,
        property: u8,
        target: f32,
        initial: f32,
        spring: Spring,
    ) -> f32 {
        let target = if target.is_finite() {
            target.clamp(0.0, 1.0) as f64
        } else {
            0.0
        };
        let initial = if initial.is_finite() {
            initial.clamp(0.0, 1.0) as f64
        } else {
            target
        };
        let key = (id, property);
        let track = if let Some(track) = self.tracks.get_mut(&key) {
            track
        } else {
            if self.tracks.len() + self.tweens.len() + self.clocks.len() >= self.capacity {
                return target as f32;
            }
            self.tracks.entry(key).or_insert(Track {
                value: initial,
                velocity: 0.0,
                target: initial,
                time: self.time,
                seen: self.epoch,
                spring,
            })
        };
        track.advance(self.time, track.spring);
        track.spring = spring;
        track.target = target;
        track.seen = self.epoch;
        // Effects are critical; standard spatial geometry is slightly underdamped.
        // Bound normalized presentation values; reduced motion reconciles immediately.
        if self.preference == MotionPreference::Reduced {
            track.value = target;
            track.velocity = 0.0;
        }
        track.value.clamp(0.0, 1.0) as f32
    }
    /// Unclamped analytic spring for spatial geometry, overshoot, wobble, and momentum.
    /// Returns value, velocity, and whether the track is still moving.
    pub fn spring(
        &mut self,
        id: u64,
        property: u8,
        target: f32,
        initial: f32,
        spring: Spring,
    ) -> SpringSample {
        let target = if target.is_finite() { target as f64 } else { 0.0 };
        let initial = if initial.is_finite() {
            initial as f64
        } else {
            target
        };
        let key = (id, property);
        let track = if let Some(track) = self.tracks.get_mut(&key) {
            track
        } else {
            if self.tracks.len() + self.tweens.len() + self.clocks.len() >= self.capacity {
                return SpringSample {
                    value: target as f32,
                    velocity: 0.0,
                    moving: false,
                };
            }
            self.tracks.entry(key).or_insert(Track {
                value: initial,
                velocity: 0.0,
                target: initial,
                time: self.time,
                seen: self.epoch,
                spring,
            })
        };
        track.advance(self.time, track.spring);
        track.spring = spring;
        track.target = target;
        track.seen = self.epoch;
        if self.preference == MotionPreference::Reduced {
            track.value = target;
            track.velocity = 0.0;
        }
        SpringSample {
            value: track.value as f32,
            velocity: track.velocity as f32,
            moving: track.moving(),
        }
    }
    /// Inject an instantaneous velocity impulse into an existing or newly created spring track.
    pub fn spring_impulse(&mut self, id: u64, property: u8, impulse: f32) {
        if self.preference == MotionPreference::Reduced || !impulse.is_finite() {
            return;
        }
        let key = (id, property);
        if let Some(track) = self.tracks.get_mut(&key) {
            track.velocity += impulse as f64;
            track.seen = self.epoch;
        }
    }
    /// Damped sinusoidal shake offset (e.g. validation error shake), settling cleanly to `0.0`.
    pub fn shake(
        &mut self,
        id: u64,
        property: u8,
        trigger: bool,
        amplitude: f32,
        frequency_hz: f32,
        decay: f32,
    ) -> f32 {
        if self.preference == MotionPreference::Reduced || amplitude <= 0.0 {
            return 0.0;
        }
        let key = (id, property);
        if trigger {
            if self.tracks.contains_key(&key) || self.retained_properties() < self.capacity {
                let omega = (std::f64::consts::TAU * frequency_hz.max(1.0) as f64).max(1.0);
                let zeta = (decay.max(0.5) as f64 / omega).clamp(0.08, 0.95);
                self.tracks.insert(
                    key,
                    Track {
                        value: 0.0,
                        velocity: (amplitude as f64) * omega,
                        target: 0.0,
                        time: self.time,
                        seen: self.epoch,
                        spring: Spring::from_omega_zeta(omega, zeta),
                    },
                );
            }
        }
        if let Some(track) = self.tracks.get_mut(&key) {
            track.advance(self.time, track.spring);
            track.seen = self.epoch;
            if !track.moving() {
                return 0.0;
            }
            track.value as f32
        } else {
            0.0
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn tween(
        &mut self,
        id: u64,
        property: u8,
        target: f32,
        initial: f32,
        enter: crate::timing::TweenSpec,
        exit: crate::timing::TweenSpec,
    ) -> f32 {
        self.tween_inner(id, property, target, initial, enter, exit, false)
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn css_tween(
        &mut self,
        id: u64,
        property: u8,
        target: f32,
        initial: f32,
        enter: crate::timing::TweenSpec,
        exit: crate::timing::TweenSpec,
    ) -> f32 {
        self.tween_inner(id, property, target, initial, enter, exit, true)
    }
    #[allow(clippy::too_many_arguments)]
    fn tween_inner(
        &mut self,
        id: u64,
        property: u8,
        target: f32,
        initial: f32,
        enter: crate::timing::TweenSpec,
        exit: crate::timing::TweenSpec,
        css: bool,
    ) -> f32 {
        let key = (id, property);
        let target = if target.is_finite() {
            target.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (track, seen) = if let Some(entry) = self.tweens.get_mut(&key) {
            entry
        } else {
            if self.tracks.len() + self.tweens.len() + self.clocks.len() >= self.capacity {
                return target;
            }
            self.tweens.entry(key).or_insert((
                crate::timing::Tween::at(if initial.is_finite() {
                    initial.clamp(0.0, 1.0)
                } else {
                    target
                }),
                self.epoch,
            ))
        };
        *seen = self.epoch;
        let sample = if css {
            crate::timing::Tween::sample_css
        } else {
            crate::timing::Tween::sample
        };
        sample(
            track,
            self.time,
            target,
            enter,
            exit,
            self.preference == MotionPreference::Reduced,
        )
    }
    pub fn elapsed(&mut self, id: u64, property: u8) -> f64 {
        let key = (id, property);
        let (start, seen) = if let Some(entry) = self.clocks.get_mut(&key) {
            entry
        } else {
            if self.retained_properties() >= self.capacity {
                return self.time;
            }
            self.clocks.entry(key).or_insert((self.time, self.epoch))
        };
        *seen = self.epoch;
        (self.time - *start).max(0.0)
    }
    pub fn pause_clocks(&mut self) {
        self.clocks.clear();
    }
    pub fn finish(&mut self) {
        let epoch = self.epoch;
        if !self.tracks.is_empty() {
            self.tracks.retain(|_, track| track.seen == epoch);
        }
        if !self.tweens.is_empty() {
            self.tweens.retain(|_, (_, seen)| *seen == epoch);
        }
        if !self.clocks.is_empty() {
            self.clocks.retain(|_, (_, seen)| *seen == epoch);
        }
    }
    pub fn is_animating(&self) -> bool {
        self.frame_requested
            || self.tracks.values().any(|track| track.moving())
            || self.tweens.values().any(|(track, _)| track.moving())
    }
    pub fn retained_properties(&self) -> usize {
        self.tracks.len() + self.tweens.len() + self.clocks.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn standard_spatial_spring_is_animated_stable_and_frame_independent() {
        fn run(times: &[f64]) -> f32 {
            let mut m = Motion::default();
            m.begin(0.0, MotionPreference::Full);
            m.effect(1, 0, 1.0, 0.0, Spring::SPATIAL);
            let mut value = 0.0;
            for &time in times {
                m.begin(time, MotionPreference::Full);
                value = m.effect(1, 0, 1.0, 0.0, Spring::SPATIAL);
            }
            value
        }
        let a = run(&[0.1]);
        let b = run(&[0.02, 0.04, 0.06, 0.08, 0.1]);
        assert!(a > 0.0 && a < 1.0);
        assert!((a - b).abs() < 0.00001);
        assert_eq!(run(&[3.0]), 1.0);
    }
    #[test]
    fn springs_tweens_and_clocks_share_one_bound_and_removed_tracks_are_pruned() {
        let mut m = Motion::new(4);
        m.begin(0.0, MotionPreference::Full);
        let s = crate::timing::TweenSpec::new(0.5, crate::timing::Easing::Linear);
        for i in 0..20 {
            m.tween(i, 1, 1.0, 0.0, s, s);
            m.elapsed(i, 2);
            m.effect(i, 3, 1.0, 0.0, Spring::EFFECTS);
        }
        assert_eq!(m.retained_properties(), 4);
        m.finish();
        m.begin(1.0, MotionPreference::Full);
        m.finish();
        assert_eq!(m.retained_properties(), 0);
        assert!(!m.is_animating());
    }
    fn sample(motion: &mut Motion, time: f64, target: f32, preference: MotionPreference) -> f32 {
        motion.begin(time, preference);
        let value = motion.effect(1, 0, target, 0.0, Spring::EFFECTS);
        motion.finish();
        value
    }
    #[test]
    fn settles_exactly_and_stops_scheduling() {
        let mut motion = Motion::default();
        assert_eq!(sample(&mut motion, 0.0, 1.0, MotionPreference::Full), 0.0);
        assert!(motion.is_animating());
        let mid = sample(&mut motion, 0.05, 1.0, MotionPreference::Full);
        assert!(mid > 0.0 && mid < 1.0);
        assert_eq!(sample(&mut motion, 2.0, 1.0, MotionPreference::Full), 1.0);
        assert!(!motion.is_animating());
    }
    #[test]
    fn reversal_has_no_position_jump_and_eventually_settles() {
        let mut m = Motion::default();
        sample(&mut m, 0.0, 1.0, MotionPreference::Full);
        let before = sample(&mut m, 0.06, 1.0, MotionPreference::Full);
        assert_eq!(sample(&mut m, 0.06, 0.0, MotionPreference::Full), before);
        assert_eq!(sample(&mut m, 2.0, 0.0, MotionPreference::Full), 0.0);
        assert!(!m.is_animating());
    }
    #[test]
    fn analytic_sampling_is_independent_of_frame_count() {
        let mut a = Motion::default();
        let mut b = Motion::default();
        sample(&mut a, 0.0, 1.0, MotionPreference::Full);
        sample(&mut b, 0.0, 1.0, MotionPreference::Full);
        for i in 1..6 {
            sample(&mut a, i as f64 * 0.01, 1.0, MotionPreference::Full);
        }
        assert!(
            (sample(&mut a, 0.06, 1.0, MotionPreference::Full)
                - sample(&mut b, 0.06, 1.0, MotionPreference::Full))
            .abs()
                < 0.00001
        );
    }
    #[test]
    fn reduced_motion_finishes_in_flight_effects() {
        let mut m = Motion::default();
        sample(&mut m, 0.0, 1.0, MotionPreference::Full);
        assert_eq!(sample(&mut m, 0.01, 1.0, MotionPreference::Reduced), 1.0);
        assert!(!m.is_animating());
    }
    #[test]
    fn removed_properties_are_reclaimed_and_cache_is_bounded() {
        let mut m = Motion::new(2);
        m.begin(0.0, MotionPreference::Full);
        for id in 0..100 {
            m.effect(id, 0, 1.0, 0.0, Spring::EFFECTS);
        }
        m.finish();
        assert_eq!(m.retained_properties(), 2);
        m.begin(1.0, MotionPreference::Full);
        m.finish();
        assert_eq!(m.retained_properties(), 0);
        assert!(!m.is_animating());
    }
    #[test]
    fn nonfinite_and_backwards_time_does_not_corrupt_values() {
        let mut m = Motion::default();
        sample(&mut m, 1.0, 1.0, MotionPreference::Full);
        for t in [f64::NAN, -1.0, f64::INFINITY, 1e20] {
            let value = sample(&mut m, t, 1.0, MotionPreference::Full);
            assert!(value.is_finite() && (0.0..=1.0).contains(&value));
        }
    }
    #[test]
    fn unclamped_liquid_spring_overshoots_and_settles() {
        let mut m = Motion::default();
        m.begin(0.0, MotionPreference::Full);
        let s0 = m.spring(42, 0, 100.0, 0.0, Spring::LIQUID_HOVER_Y);
        assert_eq!(s0.value, 0.0);
        assert!(s0.moving);
        let mut max_val = 0.0f32;
        for step in 1..=60 {
            m.begin(step as f64 * 0.016, MotionPreference::Full);
            let s = m.spring(42, 0, 100.0, 0.0, Spring::LIQUID_HOVER_Y);
            max_val = max_val.max(s.value);
        }
        assert!(max_val > 105.0, "underdamped hover spring must overshoot target, got {max_val}");
        m.begin(5.0, MotionPreference::Full);
        let settled = m.spring(42, 0, 100.0, 0.0, Spring::LIQUID_HOVER_Y);
        assert_eq!(settled.value, 100.0);
        assert!(!settled.moving);
    }
    #[test]
    fn overdamped_spring_and_shake_settle_cleanly() {
        let mut m = Motion::default();
        let over = Spring::from_omega_zeta(17.5, 1.18);
        m.begin(0.0, MotionPreference::Full);
        m.spring(7, 1, 50.0, 0.0, over);
        m.begin(0.1, MotionPreference::Full);
        let mid = m.spring(7, 1, 50.0, 0.0, over);
        assert!(mid.value > 0.0 && mid.value <= 50.0);
        m.begin(4.0, MotionPreference::Full);
        let end = m.spring(7, 1, 50.0, 0.0, over);
        assert_eq!(end.value, 50.0);
        assert!(!end.moving);

        let mut s = Motion::default();
        s.begin(0.0, MotionPreference::Full);
        let _ = s.shake(8, 0, true, 12.0, 5.0, 8.0);
        s.begin(0.05, MotionPreference::Full);
        let peak = s.shake(8, 0, false, 12.0, 5.0, 8.0);
        assert!(peak.abs() > 1.0);
        s.begin(4.0, MotionPreference::Full);
        let done = s.shake(8, 0, false, 12.0, 5.0, 8.0);
        assert_eq!(done, 0.0);
        assert!(!s.is_animating());
    }
    #[test]
    fn rubber_band_and_cohesion_helpers_are_bounded() {
        let rb = rubber_band(1000.0, 32.0, 0.55);
        assert!(rb > 0.0 && rb < 32.0);
        assert_eq!(rubber_band(0.0, 32.0, 0.55), 0.0);
        assert!(cohesion_bridge(0.0, 20.0, 12.0) == 1.0);
        assert!(cohesion_bridge(100.0, 20.0, 12.0) == 0.0);
        let mid = cohesion_bridge(10.0, 20.0, 12.0);
        assert!(mid > 0.0 && mid < 1.0);
        assert!(smooth_min(1.0, 1.0, 4.0) < 1.0);
    }
}
