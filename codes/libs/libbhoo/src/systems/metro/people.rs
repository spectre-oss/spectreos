//! People live tile. The middle strip moves by two diameters, then
//! the right column descends by one. Both move over a fixed wallpaper.
use super::*;

#[derive(Default)]
pub struct Mosaic {
    elapsed: f64,
    since: Option<f64>,
}
#[derive(Default, Debug, Clone, Copy)]
pub struct Frame {
    pub travel: f32,
    pub repeated: bool,
    /// Downward displacement in disc diameters, independent of the middle strip.
    pub drop: f32,
    pub moving: bool,
    pub wake_after: Option<f64>,
}
// About 17 s of visible Start time separate the two movements.
const INTERVAL: f64 = 256.;
impl Mosaic {
    /// Remaining visible milliseconds to the next downward sweep.
    pub fn until_drop(&self) -> f64 {
        ((INTERVAL + 14.) - self.elapsed * 0.015).rem_euclid(3. * INTERVAL) / 0.015
    }
    pub fn pause(&mut self, now: f64) {
        if let Some(t) = self.since.take() {
            self.elapsed += (now - t).max(0.);
        }
    }
    pub fn sample(&mut self, now: f64, running: bool) -> Frame {
        self.pause(now);
        self.since = running.then_some(now);
        let mut frame = Frame::at(self.elapsed);
        if !running {
            frame.moving = false;
            frame.wake_after = None;
        }
        frame
    }
}
impl Frame {
    /// 193–198 s in multiple_recording.mp4. Distances are in the
    /// original 450 px projection. Elapsed time excludes hidden intervals.
    pub fn at(ms: f64) -> Self {
        const TRACK: &[f32] = &[
            0., 0.5, 1., 1.5, 3.5, 5., 9., 19.25, 23.75, 38., 43., 47.5, 59.5, 63.25, 67., 75.5,
            78.5, 81.25, 86., 88.25, 92.5, 94.25, 98., 102.5, 104.25, 105.5, 109.5, 110.75, 111.75,
            114.5, 115.5, 117.25, 119.75, 120.75, 121.75, 121.75, 122.75, 123.75, 124.75, 126.75,
            127.75, 128.75, 130.75, 131.75, 131.75, 132.75, 133.75, 134.75, 134.75, 135.75, 136.75,
            137.75, 138.25, 139., 139.25, 139.75, 139.75, 140., 140.75, 141., 141.5, 141.5, 142.,
            142.5, 143., 144.,
        ];
        // Fitted right-disc centers relative to the moving edit tile from
        // 232.0 s. The shrunken tile spans 119 px. Its right arc travels
        // 59.5 px. Account for the grid drift before interpolating.
        const DOWN: &[f32] = &[
            0., 1., 3., 5.5, 7., 10., 12.5, 14.5, 15.5, 16.5, 17.5, 20.5, 21.5, 23.5, 24.5, 29.5,
            30.5, 32.5, 33.5, 35.5, 35.5, 37.5, 38.5, 40., 41., 43., 45., 45., 46., 47., 47.5,
            47.5, 48.5, 49.5, 50., 50.5, 52., 52.5, 52.5, 53., 53., 53.5, 54., 54.5, 55., 55., 55.,
            55.5, 55.5, 55.5, 56., 57., 57., 57., 57.5, 57.5, 57.5, 57.5, 57.5, 58.5, 58.5, 58.5,
            58.5, 59., 59., 59.5,
        ];
        // The next pass is inferred. Bring the column back up before
        // restarting the horizontal strip to avoid a discontinuous wrap.
        let ticks = ms.max(0.) * 0.015;
        let f = ticks.rem_euclid(3. * INTERVAL);
        let pass = (f / INTERVAL) as usize;
        let local = f - pass as f64 * INTERVAL - 14.;
        let track = if pass == 0 { TRACK } else { DOWN };
        let end = track.len() - 1;
        let t = local.clamp(0., end as f64);
        let i = (t as usize).min(end - 1);
        let distance = track[i] + (track[i + 1] - track[i]) * (t - i as f64) as f32;
        let p = distance / track[end];
        let moving = (0. ..end as f64).contains(&local);
        let next = if local < 0. { -local } else { INTERVAL - local };
        Self {
            travel: if pass == 0 { p } else { 1. },
            repeated: ticks >= 80.,
            drop: match pass {
                0 => 0.,
                1 => p,
                _ => 1. - p,
            },
            moving,
            wake_after: (!moving).then_some(next / 0.015),
        }
    }
}
impl<A> Phone<A> {
    pub fn people_tile(&mut self, r: Rect, frame: Frame, action: A) {
        self.paint_people(r, frame, None);
        self.target(r, "People", action);
    }

    /// Paint a resting contact mosaic without registering a launch action.
    /// Each row specifies the light circles from left to right. The first
    /// and last columns are centered on the edges of a square tile.
    pub fn people_thumbnail(&mut self, r: Rect, lights: [[bool; 3]; 3]) {
        self.paint_people(r, Frame::default(), Some(lights));
    }

    fn paint_people(&mut self, r: Rect, frame: Frame, lights: Option<[[bool; 3]; 3]>) {
        self.commands.push(D::PushClip(r));
        let d = r.height * 0.5;
        let step = d;
        let right = (r.width / step).round();
        for row in 0..3 {
            let shift = if row == 1 { frame.travel * 2. } else { 0. };
            for col in 0..=(r.width / step).ceil() as usize + 2 {
                let x = r.x + (col as f32 - shift) * step;
                if x + d * 0.5 <= r.x || x - d * 0.5 >= r.x + r.width {
                    continue;
                }
                if frame.drop > 0. && (x - r.x - right * step).abs() < 0.01 {
                    continue;
                }
                // The leftmost dark disc exits once. The repeating pair
                // then has the same colors on both sides of the wrap.
                let bright = if let Some(matrix) = lights {
                    matrix[row][col % 3]
                } else if row == 1 {
                    col % 2 == 0 && (col != 0 || frame.repeated)
                } else {
                    col == 0
                };
                let color = if bright {
                    WHITE.opacity(0.20)
                } else {
                    BLACK.opacity(0.20)
                };
                self.commands.push(D::Ellipse {
                    bounds: rect(x - d * 0.5, r.y + (row as f32 - 0.5) * step, d, d),
                    color,
                });
            }
        }
        if frame.drop > 0. {
            // At rest the disc entering from above is tangent to the
            // top edge. Clip it and the departing bottom disc together.
            for row in -1..=2 {
                let x = r.x + right * step;
                let y = r.y + (row as f32 + frame.drop) * step;
                let ink = if row == 1 { WHITE } else { BLACK };
                self.commands.push(D::Ellipse {
                    bounds: rect(x - d * 0.5, y - d * 0.5, d, d),
                    color: ink.opacity(0.20),
                });
            }
        }
        if r.height >= 80. {
            let scale = (r.height / (356. / 3. - 4.)).min(1.);
            self.text(
                rect(
                    r.x + 7. * scale,
                    r.y + r.height - 20. * scale,
                    r.width - 12. * scale,
                    21. * scale,
                ),
                "People",
                11.4 * scale,
                WHITE,
                0,
            );
        }
        self.commands.push(D::PopClip);
    }
}

/// 15 Hz projection. The first moving row at 205.4 s follows release
/// by one sample. Contacts first appears at 206.067 s.
pub const CLEAR_MS: f32 = 8000. / 15.;
pub const ENTRY_MS: f32 = 10000. / 15.;
pub const SETTLED_MS: f32 = 1400.;

/// The small tiles in the first two half-rows separate before Weather.
/// Other columns correspond to medium rows. The selected tile lags
/// behind its neighbors, then clears with the last row.
pub fn departure(ms: f32, row: f32, selected: bool) -> motion::Pose {
    const S: (u16, u8) = (1000, 100);
    const H: (u16, u8) = (1800, 0);
    // Shared row sampler counts 60 Hz ticks.
    const ROWS: &[(f32, [(u16, u8); 6])] = &[
        (0., [S; 6]),
        (4., [(1030, 100), (1015, 100), S, S, S, S]),
        (8., [(1060, 100), (1030, 100), (1010, 100), S, S, S]),
        (
            12.,
            [(1150, 100), (1090, 100), (1055, 100), (1010, 100), S, S],
        ),
        (
            16.,
            [
                (1400, 83),
                (1290, 100),
                (1210, 100),
                (1085, 100),
                (1025, 100),
                (1007, 100),
            ],
        ),
        (
            20.,
            [
                (1680, 63),
                (1510, 78),
                (1390, 84),
                (1190, 100),
                (1080, 100),
                (1035, 100),
            ],
        ),
        (
            24.,
            [
                H,
                (1670, 45),
                (1520, 58),
                (1260, 100),
                (1120, 100),
                (1070, 100),
            ],
        ),
        (28., [H, H, H, (1660, 33), (1360, 89), (1270, 100)]),
        (32., [H; 6]),
    ];
    if selected {
        const FRONT: &[(f32, [(u16, u8); 2])] = &[
            (12., [S; 2]),
            (16., [(1032, 100); 2]),
            (20., [(1098, 100); 2]),
            (24., [(1148, 100); 2]),
            (28., [(1395, 74); 2]),
            (32., [H; 2]),
        ];
        return motion::sample_columns(FRONT, ms, 0., 1000.);
    }
    let depth = motion::row_depth(row);
    let col = (2. * depth).min(1. + depth).min(5.);
    motion::sample_columns(ROWS, ms, col, 1000.)
}

/// The field broadens from 384 to 420 projection pixels as it rises.
/// Y offsets exclude the vertical displacement due to scaling around
/// the center of the application viewport.
pub fn entrance(ms: f32) -> motion::Pose {
    const SAMPLES: &[(f32, f32, f32)] = &[
        (0.88, 33., 0.),
        (0.914, 26., 0.21),
        (0.957, 15.5, 0.64),
        (0.986, 8., 0.84),
        (0.995, 5., 0.99),
        (1., 3., 1.),
        (1., 2., 1.),
        (1., 1., 1.),
        (1., 1., 1.),
        (1., 0.6, 1.),
        (1., 0.2, 1.),
        (1., 0., 1.),
    ];
    let f = (ms * 0.015 - 10.).clamp(0., (SAMPLES.len() - 1) as f32);
    let i = (f as usize).min(SAMPLES.len() - 2);
    let (a, b, c) = SAMPLES[i];
    let (x, y, z) = SAMPLES[i + 1];
    let t = f - i as f32;
    motion::Pose {
        y: (b + (y - b) * t) * 0.8,
        ..motion::Pose::zoom(a + (x - a) * t, c + (z - c) * t)
    }
}

/// 218.933 s. The preference sheet expands around the screen center.
/// The Start grid first appears seven samples after release.
pub fn exit(ms: f32) -> motion::Pose {
    let t = (ms * 0.015).clamp(0., 3.);
    let i = (t as usize).min(2);
    let at = |v: [f32; 4]| v[i] + (v[i + 1] - v[i]) * (t - i as f32);
    motion::Pose::zoom(at([1., 1.34, 1.66, 1.8]), at([1., 0.73, 0.08, 0.]))
}

pub fn return_wave(ms: f32, row: f32) -> motion::Pose {
    const H: (u16, u8) = (780, 0);
    const E: (u16, u8) = (1000, 100);
    let keys = &[
        (24., [H; 5]),
        (28., [H, H, H, H, (817, 18)]),
        (32., [H, H, (804, 1), (853, 28), (902, 57)]),
        (36., [H, (802, 13), (887, 42), (920, 60), (942, 88)]),
        (40., [(801, 11), (845, 26), (902, 55), (930, 68), (951, 92)]),
        (
            44.,
            [(913, 68), (929, 78), (952, 94), (967, 100), (978, 100)],
        ),
        (
            48.,
            [(950, 95), (960, 98), (971, 100), (980, 100), (988, 100)],
        ),
        (
            52.,
            [(962, 100), (970, 100), (977, 100), (985, 100), (992, 100)],
        ),
        (
            56.,
            [(968, 100), (975, 100), (981, 100), (988, 100), (993, 100)],
        ),
        (
            60.,
            [(974, 100), (980, 100), (985, 100), (991, 100), (995, 100)],
        ),
        (
            64.,
            [(982, 100), (987, 100), (990, 100), (994, 100), (997, 100)],
        ),
        (
            68.,
            [(989, 100), (992, 100), (994, 100), (997, 100), (999, 100)],
        ),
        (80., [(997, 100), (999, 100), E, E, E]),
        (88., [E; 5]),
    ];
    motion::sample_rows(keys, ms, row)
}

/// Overflow in the People hub, 216.933–218.067 s. The command icons
/// lift first, revealing their labels before the menu finishes rising.
#[derive(Default)]
pub struct Overflow {
    pub open: bool,
    progress: motion::Track,
}
impl Overflow {
    pub fn set(&mut self, open: bool, now: f64, reduced: bool) {
        self.open = open;
        let to = if open { 1. } else { 0. };
        let distance = (self.progress.value(now) - to).abs();
        self.progress.to(
            to,
            now,
            if reduced {
                0.
            } else if open {
                distance * 16000. / 15.
            } else {
                distance * 160.
            },
            crate::timing::Easing::Linear,
        );
    }
    pub fn active(&self, now: f64) -> bool {
        self.progress.active(now)
    }
    pub fn finish(&mut self) {
        self.progress.finish()
    }
    pub fn heights(&self, now: f64) -> [f32; 2] {
        let t = self.progress.value(now) * 16.;
        let i = (t as usize).min(15);
        let at = |s: [f32; 17]| 0.8 * (s[i] + (s[i + 1] - s[i]) * (t - i as f32));
        [
            at([
                60., 62., 69., 71., 72., 72., 72., 73., 73., 73., 73., 73., 74., 74., 74., 74., 75.,
            ]),
            at([
                60., 84., 121., 131., 134., 137., 139., 143., 145., 145., 146., 146., 147., 147.,
                147., 147., 149.,
            ]),
        ]
    }
}
/// People settings enters from below the hub at 218.133 s.
pub fn settings_entry(ms: f32) -> motion::Pose {
    let t = (ms * 0.015).clamp(0., 9.);
    let i = (t as usize).min(8);
    let at = |s: [f32; 10]| s[i] + (s[i + 1] - s[i]) * (t - i as f32);
    motion::Pose {
        y: 0.8 * at([36., 22., 10., 7., 4., 3., 2., 2., 1., 0.]),
        ..motion::Pose::fade(at([0., 0.4, 0.76, 0.85, 0.98, 1., 1., 1., 1., 1.]))
    }
}

/// Body-only transition. The pivot strip and command bar stay in place.
/// Projected at 15 Hz in multiple_recording.mp4, 207.13–215.8 s.
#[derive(Clone, Copy, Debug)]
pub struct PivotFrame {
    pub tab: usize,
    pub body: motion::Pose,
    pub finished: bool,
}
impl PivotFrame {
    pub fn drag(tab: usize, x: f32) -> Self {
        Self {
            tab,
            body: motion::Pose::slide(x, 0.),
            finished: false,
        }
    }
    /// Release from a tab heading (zero displacement), a committed pan,
    /// or a cancelled pan. Swipe exits continue from the finger position.
    pub fn at(from: usize, to: usize, release: f32, ms: f32) -> Self {
        let f = (ms * 0.015).max(0.);
        let swipe = release != 0.;
        if from == to {
            let t = motion::MOVE.sample(ms / motion::SETTLE);
            return Self {
                tab: to,
                body: motion::Pose::slide(release * (1. - t), 0.),
                finished: ms >= motion::SETTLE,
            };
        }
        let delay = if swipe {
            if from == 1 { 6. } else { 5. }
        } else {
            0.
        };
        // The Groups tab releases at 208.6 s. Its heading takes over
        // one projection frame after the news pane has cleared.
        let delay = if !swipe && from == 1 && to == 2 {
            1.
        } else {
            delay
        };
        if f + 0.0001 < delay {
            let k = if swipe { (f / 2.).min(1.) } else { 1. };
            return Self {
                tab: from,
                body: motion::Pose {
                    x: release * (1. + 0.34 * k),
                    ..motion::Pose::fade((1. - k).powi(2))
                },
                finished: false,
            };
        }
        let t = (f - delay).max(0.);
        let at = |values: &[f32]| {
            let i = (t as usize).min(values.len() - 2);
            values[i] + (values[i + 1] - values[i]) * (t - i as f32).min(1.)
        };
        // Groups rises on its first load. The warm swipe from What's
        // new has only horizontal travel. The news pane arrives faster.
        let (x, y, alpha) = match (to, swipe) {
            (1, false) => (
                at(&[
                    24., 18., 11., 10., 7., 6., 5., 5., 3., 3., 3., 2., 2., 2., 2., 1., 0.,
                ]),
                0.,
                at(&[0., 0.65, 0.95, 0.97, 1.]),
            ),
            (2, false) => (
                at(&[
                    25., 20., 16., 14., 11., 9., 8., 7., 6., 5., 4., 4., 3., 3., 2., 2., 1., 1., 0.,
                ]),
                at(&[
                    23., 18., 14., 12., 10., 8., 7., 6., 5., 4., 4., 3., 3., 2., 2., 1., 1., 0.,
                ]),
                at(&[0., 0.24, 0.41, 0.55, 0.73, 0.79, 0.86, 0.88, 0.9, 0.98, 1.]),
            ),
            (2, true) => (
                at(&[24., 19., 13., 8., 7., 6., 5., 4., 3., 2., 1., 1., 1., 0.]),
                0.,
                at(&[0., 0.42, 0.78, 0.91, 1.]),
            ),
            (1, true) => (
                at(&[
                    24., 17., 14., 12., 10., 9., 7., 6., 5., 5., 4., 3., 2., 2., 1., 1., 0.,
                ]),
                0.,
                at(&[0., 0.65, 0.77, 0.91, 0.97, 1.]),
            ),
            _ => (
                at(&[
                    24., 20., 16., 13., 10., 9., 8., 7., 6., 4., 3., 3., 2., 2., 1., 1., 1., 1., 0.,
                ]),
                0.,
                at(&[0., 0.40, 0.68, 0.81, 0.96, 1.]),
            ),
        };
        let direction = if swipe {
            -release.signum()
        } else if to < from {
            -1.
        } else {
            1.
        };
        Self {
            tab: to,
            body: motion::Pose {
                x: direction * x * 0.8,
                y: y * 0.8,
                ..motion::Pose::fade(alpha)
            },
            finished: t >= 18.,
        }
    }
}
