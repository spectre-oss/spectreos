//! Left overlay pane in phone Search. At 303.13 s the surface reaches
//! x=228 before its contents arrive. The footer stays outside the clip.
use super::{Rect, motion::Track, rect};
use crate::timing::Easing;

pub const WIDTH: f32 = 260.;
pub const OPEN_MS: f32 = 7000. / 15.;
pub const CLOSE_MS: f32 = 1000. / 15.;
#[derive(Default)]
pub struct Pane {
    pub open: bool,
    progress: Track,
}
impl Pane {
    pub fn set(&mut self, open: bool, now: f64, reduced: bool) {
        self.open = open;
        let target = if open { 1. } else { 0. };
        let distance = (target - self.progress.value(now)).abs();
        self.progress.to(
            target,
            now,
            if reduced {
                0.
            } else if open {
                distance * OPEN_MS
            } else {
                distance * CLOSE_MS
            },
            Easing::Linear,
        );
    }
    pub fn finish(&mut self) {
        self.progress.finish();
    }
    pub fn active(&self, now: f64) -> bool {
        self.progress.active(now)
    }
    pub fn frame(&self, now: f64, bottom: f32) -> Frame {
        Frame::at(self.progress.value(now), bottom)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub clip: Rect,
    pub x: f32,
    pub y: f32,
    pub alpha: f32,
}
impl Frame {
    pub fn at(progress: f32, bottom: f32) -> Self {
        let f = progress.clamp(0., 1.) * 7.;
        let i = (f as usize).min(6);
        let sample = |v: [f32; 8]| v[i] + (v[i + 1] - v[i]) * (f - i as f32);
        let width = sample([0., 228., 274., 304., 316., 320., 322., 325.]) * 0.8;
        Self {
            clip: rect(0., 0., width, bottom),
            x: width - WIDTH,
            y: sample([18., 15., 8., 4., 2., 2., 0., 0.]) * 0.8,
            alpha: (f - 1.).clamp(0., 1.),
        }
    }
}

impl<A> super::Phone<A> {
    pub fn pane_item(
        &mut self,
        y: f32,
        label: &str,
        icon: super::Symbol,
        ink: crate::Color,
        selected: bool,
        action: A,
    ) {
        let bounds = rect(4., y, WIDTH - 4., 48.);
        self.with_press(bounds, |u, down| {
            if selected || down {
                u.fill(bounds, u.accent.opacity(if down { 0.65 } else { 0.42 }));
            }
            u.symbol(rect(16., y + 15., 18., 18.), icon, ink);
            u.text(rect(52., y, WIDTH - 56., 48.), label, 16., ink, 0);
        });
        self.target(bounds, label, action);
    }
}

/// File Explorer overlay, sampled at 15 Hz on Lumia 950. Unlike Search,
/// the hamburger stays fixed and the pane covers the bottom command bar.
#[derive(Default)]
pub struct ExplorerPane {
    pub open: bool,
    start: f64,
    width: f32,
    initial: bool,
    grid: bool,
    settled: bool,
}
impl ExplorerPane {
    pub fn launch(&mut self, now: f64, reduced: bool) {
        *self = Self {
            open: true,
            start: now,
            initial: true,
            grid: false,
            settled: reduced,
            width: 0.,
        };
    }
    pub fn set(&mut self, open: bool, now: f64, reduced: bool) {
        self.set_over_grid(open, now, reduced, false)
    }
    pub fn set_over_grid(&mut self, open: bool, now: f64, reduced: bool, grid: bool) {
        self.width = self.frame(now, 0.).clip.width;
        self.grid = grid;
        self.open = open;
        self.start = now;
        self.initial = false;
        self.settled = reduced;
    }
    pub fn finish(&mut self) {
        self.settled = true;
    }
    pub fn active(&self, now: f64) -> bool {
        !self.settled
            && now
                < self.start
                    + if self.open && self.grid {
                        800.
                    } else if self.open {
                        600.
                    } else {
                        4000. / 15.
                    }
    }
    pub fn frame(&self, now: f64, bottom: f32) -> Frame {
        let f = if self.settled {
            12.
        } else {
            ((now - self.start) * 0.015).max(0.) as f32
        };
        let sample = |values: &[f32]| {
            let i = (f as usize).min(values.len() - 2);
            values[i] + (values[i + 1] - values[i]) * (f - i as f32).clamp(0., 1.)
        };
        // 286.133 s launch, 289.20 s dismissal, 292.0 s menu tap.
        let width = if self.initial {
            0.8 * sample(&[286., 302., 313., 318., 320., 324., 324., 326.])
        } else if self.open && self.grid {
            self.width
                + (260.8 - self.width)
                    * sample(&[
                        0., 186., 254., 274., 288., 296., 310., 316., 320., 322., 324., 326.,
                    ])
                    / 326.
        } else if self.open {
            self.width
                + (260.8 - self.width)
                    * sample(&[0., 254., 286., 303., 308., 316., 320., 322., 324., 326.])
                    / 326.
        } else {
            self.width * sample(&[326., 46., 12., 8., 0.]) / 326.
        };
        let y = if self.initial {
            sample(&[20., 12., 8., 6., 4., 2., 2., 0.]) * 0.8
        } else {
            0.
        };
        Frame {
            clip: rect(0., 25. + y, width, (bottom - 25. - y).max(0.)),
            x: width - 260.8,
            y,
            alpha: if self.initial {
                sample(&[0.53, 0.68, 0.77, 0.83, 0.87, 0.89, 0.92, 0.96, 1.])
            } else {
                1.
            },
        }
    }
}
