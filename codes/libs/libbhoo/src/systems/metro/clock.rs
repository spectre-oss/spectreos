//! Compact clock pivots and command bar measured in alarms-clock.mp4.
//! Coordinates use the 360 unit phone layout at 1.25 projection pixels per unit.
use super::*;

pub const BAR: Color = Color(22, 27, 23, 255);
const LEFT: f32 = 53.6;
const STEP: f32 = 65.6;
pub fn indicator(index: f32) -> Rect {
    rect(LEFT + STEP * index.clamp(0., 3.), 88.4, 64.8, 4.)
}
impl<A> Phone<A> {
    fn clock_dot(&mut self, x: f32, y: f32, r: f32, c: Color) {
        self.commands.push(D::Ellipse {
            bounds: rect(x - r, y - r, 2. * r, 2. * r),
            color: c,
        });
    }
    fn clock_ring(&mut self, x: f32, y: f32, r: f32, c: Color) {
        self.clock_dot(x, y, r, c);
        self.clock_dot(x, y, r - 1.1, BAR);
    }
    fn clock_glyph(&mut self, tab: usize, x: f32, c: Color) {
        let y = 52.;
        match tab {
            0 => {
                for sign in [-1., 1.] {
                    self.clock_dot(x + sign * 4.7, y - 4.9, 3.2, c);
                }
                self.clock_dot(x, y + 0.5, 7.6, BAR);
                self.clock_ring(x, y + 0.5, 7., c);
                self.line([x - 3.5, y - 2.], [x, y + 0.5], 0.8, c);
                self.line([x, y + 0.5], [x + 3.7, y - 3.], 0.8, c);
            }
            1 => {
                self.clock_ring(x - 3., y - 3., 5., c);
                self.line([x - 3., y - 6.], [x - 3., y - 3.], 1., c);
                self.line([x - 3., y - 3.], [x - 1., y - 3.], 1., c);
                self.clock_dot(x + 3., y + 3., 6., BAR);
                self.clock_ring(x + 3., y + 3., 5., c);
                for d in [1.5, 4.5] {
                    self.line([x + d, y - 1.], [x + d, y + 7.], 0.8, c);
                    self.line([x - 1., y + d], [x + 7., y + d], 0.8, c);
                }
            }
            _ => {
                self.clock_ring(x, y + 0.8, 7.2, c);
                self.line([x - 2., y - 8.], [x + 2., y - 8.], 1., c);
                self.line([x, y - 8.], [x, y - 6.], 1., c);
                self.line([x + 4.5, y - 4.5], [x + 6.5, y - 6.5], 1., c);
                self.line([x, y - 4.], [x, y + 0.8], 1., c);
                self.line([x, y + 0.8], [x + 4., y + 0.8], 1., c);
                if tab == 2 {
                    for i in 0..15 {
                        let point = |j: f32| {
                            let (s, t) = (j * std::f32::consts::PI / 10.).sin_cos();
                            [x + 4.5 * t, y + 0.8 + 4.5 * s]
                        };
                        self.line(point(i as f32), point((i + 1) as f32), 0.9, c);
                    }
                }
            }
        }
    }
    pub fn clock_pivots(&mut self, width: f32, index: Option<f32>, action: impl Fn(usize) -> A) {
        self.fill(rect(4., 25., width - 4., 67.4), BAR);
        for (i, title) in ["Alarm", "World Clock", "Timer", "Stopwatch"]
            .into_iter()
            .enumerate()
        {
            let left = LEFT + STEP * i as f32;
            let c = MUTED.mix(self.accent, index.map_or(0., |v| 1. - (v - i as f32).abs()));
            self.clock_glyph(i, left + 32.4, c);
            self.text(rect(left, 64.4, STEP, 18.), title, 12., c, 1);
            self.target(rect(left, 27., STEP, 65.4), title, action(i));
        }
        if let Some(position) = index {
            self.fill(indicator(position), self.accent)
        }
    }

    pub fn alarm_commands(&mut self, y: f32, actions: [A; 3]) {
        for (i, (a, label)) in actions
            .into_iter()
            .zip(["Set alarm", "Edit", "Settings"])
            .enumerate()
        {
            let (left, w, cx) = [(180., 68., 214.), (248., 68., 282.), (316., 44., 340.)][i];
            let r = rect(left, y, w, 49.);
            self.with_press(r, |u, down| {
                if down {
                    u.fill(r, WHITE);
                }
                let c = if down { BLACK } else { WHITE };
                let cy = y + 24.5;
                match i {
                    0 => {
                        u.line([cx - 10., cy], [cx + 10., cy], 1.2, c);
                        u.line([cx, cy - 10.], [cx, cy + 10.], 1.2, c);
                    }
                    1 => {
                        for d in [-5., -1., 3., 7.] {
                            u.line([cx - 3., cy + d], [cx + 9., cy + d], 1.1, c);
                        }
                        for d in [-5., 3.] {
                            u.line([cx - 10., cy + d], [cx - 8., cy + d + 2.], 1., c);
                            u.line([cx - 8., cy + d + 2.], [cx - 5., cy + d - 2.], 1., c);
                        }
                    }
                    _ => {
                        for d in [-6., 0., 6.] {
                            u.clock_dot(cx + d, cy, 1.3, c);
                        }
                    }
                }
                u.target(r, label, a);
            });
        }
    }
}
