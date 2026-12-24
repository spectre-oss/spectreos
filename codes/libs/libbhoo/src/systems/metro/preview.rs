//! File Explorer to photo viewer, multiple_recording.mp4, 289.8–291.73 s.
//! Release is sample 3, Back is sample 16. The viewer covers the status
//! area but leaves the navigation strip in place.
use super::{StatusOffsets, motion::Pose};

const HZ_MS: f32 = 0.015;
const OPEN: f32 = 10.;
const CLOSE: f32 = 13.;

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub list: Pose,
    pub black: Pose,
    pub picture: bool,
    pub immersive: bool,
    pub status: Option<StatusOffsets>,
}

fn interpolate(t: f32, values: &[(f32, f32)]) -> (f32, f32) {
    let t = t.clamp(0., (values.len() - 1) as f32);
    let i = (t as usize).min(values.len() - 2);
    let (a, b) = values[i];
    let (c, d) = values[i + 1];
    let f = t - i as f32;
    (a + (c - a) * f, b + (d - b) * f)
}
fn sample(t: f32, values: &[(f32, f32)]) -> Pose {
    let (scale, alpha) = interpolate(t, values);
    Pose::zoom(scale, alpha)
}

// Projection bounds are centered at (230,402) on the 450 x 800 recording.
fn viewer(mut pose: Pose) -> Pose {
    // Register the last few pixels with the full viewport.
    let inset = ((1. - pose.scale) / 0.013).clamp(0., 1.);
    pose.x = 4. * inset;
    pose.y = 1.6 * inset;
    pose
}

// The no-SIM glyph stays in place. The clock exits ahead of the battery.
fn indicators(t: f32, values: &[(f32, f32)]) -> StatusOffsets {
    let (battery, time) = interpolate(t, values);
    StatusOffsets {
        sim: 0.,
        battery: battery * 0.8,
        time: time * 0.8,
    }
}

impl Frame {
    pub fn opening(ms: f32) -> Self {
        let t = ms * HZ_MS;
        Self {
            list: sample(t, &[(1., 1.), (1.43, 0.64), (1.68, 0.12), (1.72, 0.)]),
            black: viewer(sample(
                t - 5.,
                &[
                    (0.8, 0.),
                    (0.8667, 0.52),
                    (0.9333, 0.84),
                    (0.965, 1.),
                    (0.9867, 1.),
                    (1., 1.),
                ],
            )),
            status: Some(indicators(
                t - 6.,
                &[
                    (0., 0.),
                    (0., -1.),
                    (-1., -2.),
                    (-2., -6.),
                    (-7., -20.),
                    (-17., -26.),
                    (-26., -26.),
                ],
            )),
            picture: t >= OPEN,
            immersive: t >= OPEN,
        }
    }
    pub fn closing(ms: f32) -> Self {
        let t = ms * HZ_MS;
        Self {
            list: sample(
                t - 4.,
                &[
                    (1.72, 0.),
                    (1.61, 0.12),
                    (1.41, 0.56),
                    (1.22, 0.9),
                    (1.12, 1.),
                    (1.07, 1.),
                    (1.045, 1.),
                    (1.02, 1.),
                    (1.01, 1.),
                    (1., 1.),
                ],
            ),
            black: viewer(sample(t - 2., &[(1., 1.), (0.858, 0.55), (0.8, 0.)])),
            status: (t >= 3.).then(|| {
                indicators(
                    t - 8.,
                    &[(-26., -26.), (-6., -16.), (0., -11.), (2., 2.), (0., 0.)],
                )
            }),
            picture: false,
            immersive: t < 3.,
        }
    }
}

/// Keep early Back continuous by retracing only the elapsed opening samples.
#[derive(Default)]
pub struct Transition {
    opened: Option<f64>,
    closing: Option<(f64, f32)>,
}
impl Transition {
    pub fn open(&mut self, now: f64, reduced: bool) {
        self.opened = Some(if reduced { f64::NEG_INFINITY } else { now });
        self.closing = None;
    }
    pub fn close(&mut self, now: f64, reduced: bool) {
        if let Some(start) = self.opened.take() {
            let age = (now - start).max(0.) as f32;
            self.closing = (!reduced).then_some((now, age));
        }
    }
    pub fn finish(&mut self) {
        self.closing = None;
        self.opened = self.opened.map(|_| f64::NEG_INFINITY);
    }
    pub fn frame(&self, now: f64) -> Option<Frame> {
        if let Some(start) = self.opened {
            return Some(Frame::opening((now - start) as f32));
        }
        let (start, age) = self.closing?;
        let elapsed = (now - start) as f32;
        if age * HZ_MS < OPEN {
            (elapsed < age).then(|| Frame::opening(age - elapsed))
        } else {
            (elapsed * HZ_MS < CLOSE).then(|| Frame::closing(elapsed))
        }
    }
    pub fn active(&self, now: f64) -> bool {
        self.frame(now).is_some_and(|frame| !frame.picture)
    }
}
