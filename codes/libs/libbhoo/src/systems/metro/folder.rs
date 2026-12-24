//! Inline Start folders, measured at 15 Hz from multiple_recording.mp4
//! (283.133–284.200 s). The parent grid, preview glyphs, horizontal rule
//! and child tiles travel independently. All coordinates use phone units.
use super::{Phone, Rect, Symbol, WHITE, center, motion::Track, rect};
use crate::{Color, timing::Easing};
/// Place the divider below any neighbor crossing the chosen row.
pub fn seam(anchor: Rect, tiles: impl IntoIterator<Item = Rect>) -> f32 {
    let mut bottom = anchor.y + anchor.height;
    let mut tiles: Vec<_> = tiles.into_iter().collect();
    tiles.sort_by(|a, b| a.y.total_cmp(&b.y));
    for r in tiles {
        if r.y >= bottom {
            break;
        }
        bottom = bottom.max(r.y + r.height);
    }
    bottom
}
pub const GROUP_HOLD_MS: f64 = 500.;
pub const OPEN_MS: f32 = 16000. / 15.;
const CLOSE_MS: f32 = 480.;
const PITCH: f32 = 356. / 6.;
const SIZE: f32 = PITCH - 4.;

#[derive(Default)]
pub struct Disclosure {
    pub open: bool,
    phase: Track,
}
impl Disclosure {
    pub fn set(&mut self, open: bool, now: f64, reduced: bool) {
        self.open = open;
        let target = if open { 1. } else { 0. };
        let distance = (target - self.phase.value(now)).abs();
        self.phase.to(
            target,
            now,
            if reduced {
                0.
            } else if open {
                OPEN_MS * distance
            } else {
                CLOSE_MS * distance
            },
            Easing::Linear,
        );
    }
    pub fn active(&self, now: f64) -> bool {
        self.phase.active(now)
    }
    pub fn finish(&mut self) {
        self.phase.finish();
    }
    pub fn frame(&self, now: f64) -> Frame {
        Frame::at(self.phase.value(now))
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame {
    tick: f32,
    pub lift: f32,
}
fn sample(f: f32, values: &[f32]) -> f32 {
    let t = f.clamp(0., (values.len() - 1) as f32);
    let i = (t as usize).min(values.len() - 2);
    values[i] + (values[i + 1] - values[i]) * (t - i as f32)
}
impl Frame {
    pub fn at(progress: f32) -> Self {
        let tick = progress.clamp(0., 1.) * 16.;
        let lift = sample(
            tick,
            &[
                0., 32., 63., 79., 110., 126., 156., 168., 182., 188., 194., 196., 198.,
            ],
        ) / 198.;
        Self { tick, lift }
    }
    /// The release frame still has the pressed crop. The first moving
    /// row already has the open crop, which then stays fixed.
    pub fn coast_cap(self) -> f32 {
        80. + 28.8 * self.tick.clamp(0., 1.)
    }
    pub fn extent(self, count: usize) -> f32 {
        (60. + count.div_ceil(2) as f32 * PITCH) * self.lift
    }
    /// Negative coordinates start under the parent row, cropped at the gutter.
    pub fn child(self, origin_y: f32, index: usize) -> Rect {
        let row = index / 2;
        if row > 2 {
            // Extra rows follow the last measured row out from behind the seam.
            let mut r = self.child(origin_y, 4 + index % 2);
            r.y += PITCH * (row - 2) as f32 * ((self.tick - 3.) / 3.).clamp(0., 1.);
            return r;
        }
        let dy = match index {
            0 => sample(
                self.tick - 7.,
                &[-70., -29., 0., 28., 36., 46., 50., 53., 54., 55.],
            ),
            1 => sample(
                self.tick - 8.,
                &[-70., -24., 17., 29., 43., 47., 52., 53., 55.],
            ),
            2 => sample(
                self.tick - 5.,
                &[-70., 45., 74., 102., 111., 121., 123., 127., 128., 129.],
            ),
            3 => sample(
                self.tick - 5.,
                &[-70., 6., 50., 92., 104., 117., 121., 126., 127., 129.],
            ),
            _ => sample(
                self.tick - 3.,
                &[
                    -70., -7., 77., 147., 166., 185., 192., 198., 199., 202., 203.,
                ],
            ),
        };
        let final_y = 44. + PITCH * row as f32;
        let remaining = [55., 129., 203.][row.min(2)] - dy;
        rect(
            8. + (index % 2) as f32 * PITCH,
            origin_y + final_y - remaining * 0.8,
            SIZE,
            SIZE,
        )
    }
    pub fn divider(self, origin_y: f32) -> Option<f32> {
        (self.tick >= 11.)
            .then(|| origin_y + 0.8 * sample(self.tick - 11., &[-1., 14., 18., 22., 24., 26.]))
    }
    pub fn icon_drop(self, i: usize) -> f32 {
        // Displacement as a fraction of the parent tile's height.
        let path: &[f32] = match i {
            0 => &[0., 14., 46., 164.],
            1 => &[0., 5., 15., 25., 164.],
            2 => &[0., 0., 6., 10., 30., 76., 164.],
            3 => &[0., 23., 110.],
            4 => &[0., 9., 26., 46., 110.],
            _ => &[0., 0., 18., 50., 164.],
        };
        sample(self.tick, path) / 144.
    }
    pub fn lower_divider(self, top: f32, count: usize) -> Option<f32> {
        let dy = sample(self.tick - 3., &[-2., 117., 190., 260., 288.]) * 0.8;
        let extent = self.extent(count);
        let y = if count > 6 {
            extent - 4.
        } else {
            dy.min(extent - 0.8)
        };
        (y > 4.).then_some(top + y)
    }
    pub fn footer_extra(self) -> f32 {
        sample(self.tick, &[0., 48., 48., 48., 32., 16., 0.])
    }
}
impl<A> Phone<A> {
    pub fn folder_tile(
        &mut self,
        r: Rect,
        icons: &[Symbol<'_>],
        frame: Frame,
        label: &str,
        action: A,
    ) {
        let pitch = r.width.min(r.height) / 3.;
        for (i, &icon) in icons.iter().take(9).enumerate() {
            let drop = frame.icon_drop(i);
            if drop < 1. {
                let b = rect(
                    r.x + (i % 3) as f32 * pitch,
                    r.y + (i / 3) as f32 * pitch + drop * r.height,
                    pitch,
                    pitch,
                );
                self.symbol(center(b, pitch * 0.55), icon, WHITE);
            }
        }
        let k = (frame.tick - 7.).clamp(0., 1.);
        if k > 0. {
            let x = r.x + r.width / 2.;
            let y = r.y
                + r.height * sample(frame.tick - 8., &[36., 46., 58., 62., 66., 68., 70., 72.])
                    / 144.;
            for sign in [-1., 1.] {
                self.line(
                    [x, y - 4. * k],
                    [x + sign * 8., y + 4. * k],
                    1.2,
                    WHITE.opacity(k),
                );
            }
        }
        self.target(r, label, action);
    }
    pub fn folder_divider(&mut self, frame: Frame, top: f32, width: f32, count: usize, ink: Color) {
        for y in [frame.divider(top), frame.lower_divider(top, count)]
            .into_iter()
            .flatten()
        {
            self.fill(rect(8., y, width - 8., 0.9), ink);
        }
    }
}

/// multiple_recording.mp4, 284.667 s. The shortcut launches in three
/// stages: staggered Start exit, blank shell, then a centered splash.
pub const SPLASH_MS: f32 = 14000. / 15.;
pub const CONTENT_MS: f32 = 22000. / 15.;
pub fn splash_alpha(ms: f32) -> f32 {
    sample(ms * 0.015 - 13., &[0., 0.17, 0.82, 1.])
}
/// Project each row about the display center. Depth is the top edge as
/// a fraction of display height. Interpolate between measured row tracks
/// for custom layouts. The thin separator has its own track.
pub fn launch(ms: f32, depth: f32, divider: bool) -> super::motion::Pose {
    use super::motion::Pose;
    let f = ms * 0.015;
    if divider {
        return Pose::zoom(
            sample(f - 4., &[1.01, 1.055, 1.095, 1.205, 1.50, 1.65, 1.83, 1.9]),
            sample(f - 8., &[1., 0.65, 0.3, 0.]),
        );
    }
    let track = |delay, scale: &[f32], fade, alpha: &[f32]| {
        Pose::zoom(sample(f - delay, scale), sample(f - fade, alpha))
    };
    let rows = [
        (
            -110.,
            track(0., &[1., 1.13, 1.3, 1.6, 1.85], 1., &[1., 0.3, 0.]),
        ),
        (
            38.,
            track(
                0.,
                &[1., 1.055, 1.095, 1.17, 1.27, 1.52, 1.72, 1.85],
                5.,
                &[1., 0.55, 0.13, 0.],
            ),
        ),
        (
            185.,
            track(
                1.,
                &[1., 1.02, 1.08, 1.14, 1.28, 1.38, 1.65, 1.85],
                6.,
                &[1., 0.31, 0.],
            ),
        ),
        (
            334.,
            track(
                2.,
                &[1., 1.025, 1.06, 1.13, 1.19, 1.36, 1.80, 1.85],
                6.,
                &[1., 0.91, 0.12, 0.],
            ),
        ),
        (
            533.,
            track(
                4.,
                &[1., 1.01, 1.03, 1.14, 1.39, 1.52, 1.68, 1.85],
                7.,
                &[1., 0.84, 0.56, 0.32, 0.],
            ),
        ),
        (
            607.,
            track(
                4.,
                &[1., 1.01, 1.02, 1.045, 1.16, 1.28, 1.59, 1.85],
                9.,
                &[1., 0.84, 0.],
            ),
        ),
    ];
    let y = (depth * 800.).clamp(-110., 607.);
    let i = rows.partition_point(|(top, _)| *top < y).max(1);
    let (a, p) = rows[i - 1];
    let (b, q) = rows[i];
    let t = (y - a) / (b - a);
    Pose::zoom(
        p.scale + (q.scale - p.scale) * t,
        p.alpha + (q.alpha - p.alpha) * t,
    )
}
