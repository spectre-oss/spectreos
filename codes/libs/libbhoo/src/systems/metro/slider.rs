//! Phone sliders. The finger moves a continuous preview, while the
//! formatted value and release position use the nearest valid step.
use super::*;
use motion::{MOVE, SETTLE, Track};

#[derive(Clone, Copy, Debug)]
pub struct Scale {
    pub min: i32,
    pub max: i32,
    pub step: i32,
}
impl Scale {
    pub fn writable(self) -> bool {
        self.max > self.min && self.step > 0
    }
    pub fn nearest(self, raw: f32) -> i32 {
        if !self.writable() {
            return self.min;
        }
        if raw >= self.max as f32 {
            return self.max;
        }
        let steps = ((raw - self.min as f32) / self.step as f32).round();
        (self.min as f32 + steps * self.step as f32).clamp(self.min as f32, self.max as f32) as i32
    }
    pub fn fraction(self, value: i32) -> f32 {
        if !self.writable() {
            return 0.;
        }
        (value.clamp(self.min, self.max) as f32 - self.min as f32)
            / (self.max as f32 - self.min as f32)
    }
    pub fn value(self, fraction: f32) -> i32 {
        self.nearest(self.min as f32 + fraction.clamp(0., 1.) * (self.max as f32 - self.min as f32))
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Rail {
    pub left: f32,
    pub right: f32,
    pub y: f32,
}
impl Rail {
    pub fn bounds(self) -> Rect {
        rect(
            self.left.min(self.right) - 8.,
            self.y - 24.,
            (self.right - self.left).abs() + 16.,
            48.,
        )
    }
    pub fn x(self, fraction: f32) -> f32 {
        self.left + (self.right - self.left) * fraction.clamp(0., 1.)
    }
    pub fn fraction(self, x: f32) -> f32 {
        if self.left == self.right {
            return 0.;
        }
        ((x - self.left) / (self.right - self.left)).clamp(0., 1.)
    }
}
#[derive(Debug)]
pub struct Slider {
    scale: Scale,
    value: i32,
    position: Track,
    held: Option<f32>,
    touch_hint: bool,
    hint: Track,
    hide_at: Option<f64>,
}
impl Slider {
    pub fn new(scale: Scale, value: i32) -> Self {
        let value = scale.nearest(value as f32);
        let mut position = Track::default();
        position.snap(scale.fraction(value));
        Self {
            scale,
            value,
            position,
            held: None,
            touch_hint: false,
            hint: Track::default(),
            hide_at: None,
        }
    }
    pub fn committed(&self) -> i32 {
        self.value
    }
    pub fn preview(&self, now: f64) -> i32 {
        if self.held.is_some() {
            self.scale.value(self.position.value(now))
        } else {
            self.value
        }
    }
    pub fn held(&self) -> bool {
        self.held.is_some()
    }
    pub fn position(&self, now: f64) -> f32 {
        self.position.value(now)
    }
    pub fn set(&mut self, value: i32, now: f64, reduced: bool) {
        self.held = None;
        self.value = self.scale.nearest(value as f32);
        self.position.to(
            self.scale.fraction(self.value),
            now,
            if reduced { 0. } else { SETTLE },
            MOVE,
        );
    }
    /// Focus arriving with the Display page, before any touch input.
    pub fn focus_hint(&mut self, now: f64, reduced: bool) {
        self.touch_hint = false;
        self.hint.to(
            1.,
            now,
            if reduced { 0. } else { 800. },
            crate::timing::Easing::Linear,
        );
        self.hide_at = Some(now + 1000.);
    }
    pub fn show(&mut self, now: f64, reduced: bool) {
        self.touch_hint = self.held();
        self.hint.to(1., now, if reduced { 0. } else { 200. }, MOVE);
        self.hide_at = Some(now + 900.);
    }
    pub fn dismiss(&mut self, now: f64, reduced: bool) {
        self.hide_at = None;
        self.hint.to(
            0.,
            now,
            if reduced { 0. } else { 400. },
            crate::timing::Easing::Linear,
        );
    }
    pub fn begin(&mut self, rail: Rail, x: f32, now: f64, reduced: bool) {
        if !self.scale.writable() || rail.left == rail.right {
            return;
        }
        let delta = x - rail.x(self.position(now));
        self.held = Some(if delta.abs() < 9. { delta } else { 0. });
        self.drag(rail, x);
        self.show(now, reduced);
        self.hide_at = None;
    }
    pub fn drag(&mut self, rail: Rail, x: f32) {
        if let Some(grab) = self.held {
            self.position.snap(rail.fraction(x - grab))
        }
    }
    /// Returns exactly one commit per completed gesture.
    pub fn end(&mut self, cancel: bool, now: f64, reduced: bool) -> Option<i32> {
        self.held?;
        if cancel {
            self.set(self.value, now, reduced);
            self.dismiss(now, reduced);
            return None;
        }
        // The first released frame at 125.067 s is already at 350%.
        // Only the value hint continues to animate after the snap.
        let goal = self.preview(now);
        self.held = None;
        self.value = goal;
        self.position.snap(self.scale.fraction(goal));
        self.hide_at = Some(now + 100.);
        Some(goal)
    }
    pub fn tick(&mut self, now: f64, reduced: bool) {
        if let Some(deadline) = self.hide_at
            && now >= deadline
        {
            self.dismiss(deadline, reduced)
        }
        if reduced {
            if !self.held() {
                self.position.snap(self.scale.fraction(self.value))
            }
            self.hint.snap(if self.held() || self.hide_at.is_some() {
                1.
            } else {
                0.
            });
        }
    }
    pub fn active(&self, now: f64) -> bool {
        self.position.active(now) || self.hint.active(now) || self.hide_at.is_some()
    }
}
impl<A> Phone<A> {
    pub fn slider(
        &mut self,
        rail: Rail,
        slider: &Slider,
        now: f64,
        light: bool,
        label: &str,
        action: A,
    ) {
        let x = rail.x(slider.position(now));
        self.line([rail.left, rail.y], [rail.right, rail.y], 2., MUTED);
        self.line([rail.left, rail.y], [x, rail.y], 2., self.accent);
        self.commands.push(D::RoundedRect {
            bounds: rect(x - 4., rail.y - 12., 8., 24.),
            radius: 4.,
            color: if slider.held() {
                if light {
                    Color(203, 206, 203, 255)
                } else {
                    WHITE
                }
            } else {
                self.accent
            },
        });
        if slider.scale.writable() && rail.left != rail.right {
            self.target(rail.bounds(), label, action);
        }
    }
    pub fn slider_hint(
        &mut self,
        rail: Rail,
        slider: &Slider,
        now: f64,
        light: bool,
        formatted: &str,
    ) {
        let alpha = slider.hint.value(now);
        if alpha <= 0. {
            return;
        }
        let w = 18. + formatted.chars().count() as f32 * 9.;
        let x = rail.x(slider.position(now));
        let y = rail.y - if slider.touch_hint { 72. } else { 40. };
        let r = rect((x - w / 2.).max(0.), y - 15., w, 30.);
        self.begin_pose(r, motion::Pose::fade(alpha));
        self.fill(
            r,
            if light {
                Color(239, 239, 239, 255)
            } else {
                SURFACE
            },
        );
        self.stroke(r, MUTED, 1.);
        self.text(r, formatted, 15., if light { BLACK } else { WHITE }, 1);
        self.end_pose();
    }
}

impl<A> Phone<A> {
    /// Compact switch below a multi-line label, with its own 48-unit target.
    pub fn standalone_switch(
        &mut self,
        area: Rect,
        label: &str,
        on: bool,
        t: f32,
        light: bool,
        action: A,
    ) {
        let ink = if light { BLACK } else { WHITE };
        let t = t.clamp(0., 1.);
        let track = rect(area.x, area.y + area.height / 2. - 10., 44., 20.);
        self.commands.push(D::RoundedRect {
            bounds: track,
            radius: 10.,
            color: self.accent.opacity(t),
        });
        self.commands.push(D::Outline {
            bounds: track,
            radius: 10.,
            width: 1.6,
            color: ink.mix(self.accent, t),
        });
        self.commands.push(D::Ellipse {
            bounds: rect(track.x + 4. + 24. * t, track.y + 4., 12., 12.),
            color: ink.mix(WHITE, t),
        });
        let state = if on { "On" } else { "Off" };
        self.text(
            rect(area.x + 56., area.y, 60., area.height),
            state,
            15.,
            ink,
            0,
        );
        self.target(area, &format!("{label}, {state}"), action);
    }
}
