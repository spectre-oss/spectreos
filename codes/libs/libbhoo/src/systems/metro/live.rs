//! Phone live tiles. A paused tile retains its place without polling.
//! The caller owns content and hit targets, including during a flip.
use super::{BLACK, D, Image, Phone, Rect, Symbol, WHITE, center, motion, rect};

#[derive(Default, Clone, Copy)]
pub struct Cycle {
    elapsed: f64,
    since: Option<f64>,
}
#[derive(Default, Clone, Copy, Debug)]
pub struct Frame {
    pub index: usize,
    pub next: usize,
    pub progress: f32,
    pub moving: bool,
    pub wake_after: Option<f64>,
}
impl Cycle {
    pub fn pause(&mut self, now: f64) {
        if let Some(t) = self.since.take() {
            self.elapsed += (now - t).max(0.);
        }
    }
    /// Dwell and transition durations are in milliseconds. Use one clock per tile.
    pub fn sample(
        &mut self,
        now: f64,
        running: bool,
        count: usize,
        dwell: f64,
        duration: f64,
    ) -> Frame {
        let mut f = self.linear(now, running, count, dwell, duration);
        f.progress = motion::MOVE.sample(f.progress);
        f
    }
    /// WP8.1 Weather close-up at 11:51.17. Sampled apparent heights at
    /// 60 Hz. The incoming face takes longer to open than the old face
    /// takes to close. Interpolate through the unsampled edge-on instant.
    pub fn flip81(&mut self, now: f64, running: bool, count: usize, dwell: f64) -> Frame {
        let mut f = self.linear(now, running, count, dwell, 14000. / 60.);
        let y = [
            1., 0.91, 0.72, 0.43, 0.13, -0.16, -0.36, -0.55, -0.68, -0.81, -0.87, -0.92, -0.96,
            -0.99, -1.,
        ];
        let t = f.progress * 14.;
        let j = (t as usize).min(13);
        f.progress = (y[j] + (y[j + 1] - y[j]) * (t - j as f32))
            .clamp(-1., 1.)
            .acos()
            / std::f32::consts::PI;
        f
    }
    fn linear(
        &mut self,
        now: f64,
        running: bool,
        count: usize,
        dwell: f64,
        duration: f64,
    ) -> Frame {
        self.pause(now);
        if count < 2 {
            return Frame::default();
        }
        self.since = running.then_some(now);
        let dwell = dwell.max(0.);
        let duration = duration.max(1.);
        let period = dwell + duration;
        let phase = self.elapsed.rem_euclid(period);
        let index = (self.elapsed / period) as usize % count;
        Frame {
            index,
            next: (index + 1) % count,
            progress: (((phase - dwell) / duration) as f32).clamp(0., 1.),
            moving: running && phase >= dwell,
            wake_after: (running && phase < dwell).then_some(dwell - phase),
        }
    }
}
impl<A> Phone<A> {
    /// Change faces at the edge-on point without mirroring the text.
    pub fn live_flip(&mut self, r: Rect, f: Frame, paint: impl FnOnce(&mut Self, usize)) {
        let k = f.progress.clamp(0., 1.);
        if k <= 0. {
            paint(self, f.index);
            return;
        }
        self.commands.push(D::PushClip(r));
        self.commands.push(D::PushTransform {
            origin: [r.x + r.width * 0.5, r.y + r.height * 0.5],
            translate: [0.; 2],
            scale: [1., (std::f32::consts::PI * k).cos().abs().max(0.001)],
            rotation_rad: 0.,
        });
        paint(self, if k < 0.5 { f.index } else { f.next });
        self.commands.push(D::PopTransform);
        self.commands.push(D::PopClip);
    }
    /// Turn the complete face, including its background and caption.
    /// Use a stationary hit target outside this projection.
    pub fn flip_tile81(&mut self, r: Rect, f: Frame, paint: impl FnOnce(&mut Self, usize)) {
        let k = f.progress.clamp(0., 1.);
        if k <= 0. || k >= 1. {
            paint(self, if k <= 0. { f.index } else { f.next });
            return;
        }
        let angle = if k < 0.5 { k } else { k - 1. };
        let matrix = crate::projective::ProjectiveTransform::camera_view(
            [(r.x + r.width * 0.5) as f64, (r.y + r.height * 0.5) as f64],
            [0.; 2],
            [1.; 2],
            [(angle * 180.).clamp(-89.8, 89.8) as f64, 0., 0.],
            (r.height.max(1.) * 7.) as f64,
        )
        .unwrap()
        .coefficients()
        .map(|row| row.map(|v| v as f32));
        self.commands.push(D::PushProjective { matrix });
        self.commands.push(D::PushLayer {
            bounds: r,
            alpha: 1.,
        });
        paint(self, if k < 0.5 { f.index } else { f.next });
        self.end_pose();
    }
    /// Center-crop the bundled images to fill any tile aspect ratio.
    pub fn live_photos(&mut self, r: Rect, f: Frame, image: impl Fn(usize) -> Image) {
        for (i, alpha) in [(f.index, 1.), (f.next, f.progress)] {
            if alpha <= 0. {
                continue;
            }
            let img = image(i);
            let scale = (r.width / img.width() as f32).max(r.height / img.height() as f32);
            let w = img.width() as f32 * scale;
            let h = img.height() as f32 * scale;
            self.commands.push(D::PushClip(r));
            self.begin_pose(r, motion::Pose::fade(alpha));
            self.image(
                rect(r.x + (r.width - w) * 0.5, r.y + (r.height - h) * 0.5, w, h),
                img,
            );
            self.end_pose();
            self.commands.push(D::PopClip);
        }
        self.fill(
            rect(r.x, r.y + r.height - 25., r.width, 25.),
            BLACK.opacity(0.45),
        );
    }
    pub fn live_icon(&mut self, r: Rect, s: Symbol, count: usize) {
        let size = r.width.min(r.height) * 0.46;
        let mut b = center(r, size);
        if count > 0 {
            b.x -= size * 0.26;
            self.text(
                rect(b.x + size, b.y, size * 0.72, size),
                &if count > 99 {
                    "99+".into()
                } else {
                    count.to_string()
                },
                size * if count > 9 { 0.4 } else { 0.68 },
                WHITE,
                0,
            )
        }
        self.symbol(b, s, WHITE);
    }
    /// The WP8 People tile has a square mosaic. The newer People tile
    /// uses a separate renderer for the circle rows.
    pub fn live_mosaic(&mut self, r: Rect, f: Frame) {
        let cols = if r.width > r.height * 1.5 { 8 } else { 4 };
        let grid = super::layout::GridView::new(r, cols, r.height / 4., 0.);
        let tint = |j: usize, i: usize| {
            [0.04, 0.28, 0.14, 0.42, 0.18, 0.06, 0.32]
                [(j * 5 + 2 * (j / cols) + i * (j % 3 + 1)) % 7]
        };
        for j in 0..cols * 4 {
            let k = (f.progress * 2. - ((j * 7) % 11) as f32 / 11.).clamp(0., 1.);
            let a = tint(j, f.index);
            self.fill(
                grid.cell(j),
                self.accent.mix(WHITE, a + (tint(j, f.next) - a) * k),
            );
        }
    }
}
