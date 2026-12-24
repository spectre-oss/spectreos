//! One-handed viewport. Frame 14 of the 313 s sample precedes the
//! descent. Frames 62–70 show the independent, quicker return.
//! The navigation strip is in display coordinates throughout.
use super::{BLACK, D, Phone, Target, rect, tasks::Card};
pub const HOLD_MS: f64 = 500.;
fn sample(f: f32, keys: &[f32]) -> f32 {
    let t = f.clamp(0., (keys.len() - 1) as f32);
    let i = (t as usize).min(keys.len() - 2);
    keys[i] + (keys[i + 1] - keys[i]) * (t - i as f32)
}
#[derive(Default)]
pub struct Viewport {
    lowered: bool,
    start: f64,
    from: f32,
}
impl Viewport {
    pub fn lowered(&self) -> bool {
        self.lowered
    }
    pub fn set(&mut self, lowered: bool, now: f64, reduced: bool) {
        if lowered != self.lowered {
            self.from = self.fraction(now);
            self.lowered = lowered;
            self.start = now;
        }
        if reduced {
            self.finish();
        }
    }
    pub fn finish(&mut self) {
        self.from = if self.lowered { 1. } else { 0. };
    }
    fn fraction(&self, now: f64) -> f32 {
        let f = ((now - self.start) * 0.015) as f32;
        if self.lowered {
            self.from
                + (1. - self.from) * sample(f, &[0., 181., 356., 376., 388., 394., 399., 400.])
                    / 400.
        } else {
            self.from * sample(f, &[400., 68., 31., 17., 9., 5., 2., 1., 0.]) / 400.
        }
    }
    pub fn active(&self, now: f64) -> bool {
        self.fraction(now) != if self.lowered { 1. } else { 0. }
    }
    pub fn offset(&self, now: f64, height: f32) -> f32 {
        height * 0.5 * self.fraction(now)
    }
}
impl<A: Clone> Phone<A> {
    /// Translate the entire application without rescaling its contents.
    /// The caller retains the original target geometry for logical input.
    pub fn lower_surface(
        &mut self,
        width: f32,
        bottom: f32,
        dy: f32,
        restore: A,
    ) -> Vec<Target<A>> {
        let commands = std::mem::take(&mut self.commands);
        self.commands.extend([
            D::Clear(BLACK),
            D::PushClip(rect(0., dy, width, (bottom - dy).max(0.))),
            D::PushTransform {
                origin: [0., 0.],
                translate: [0., dy],
                scale: [1.; 2],
                rotation_rad: 0.,
            },
        ]);
        self.commands.extend(
            commands
                .into_iter()
                .filter(|cmd| !matches!(cmd, D::Clear(_))),
        );
        self.commands.extend([D::PopTransform, D::PopClip]);
        let original = std::mem::take(&mut self.targets);
        self.target(rect(0., 0., width, dy), "Restore full height", restore);
        for t in &original {
            let b = t.bounds;
            let y = dy + b.y.max(0.);
            let end = (dy + b.y + b.height).min(bottom);
            if end > y {
                self.target(rect(b.x, y, b.width, end - y), &t.label, t.action.clone());
            }
        }
        original
    }
}
/// In the lowered overview, Start has a black preview and no close
/// button. Its expansion back to Start ends in a short whole-page fade.
pub const RESUME_MS: f64 = 14000. / 15.;
pub fn start_card(age: f64, resume: bool, height: f32, distance: f32) -> Card {
    let f = (age * 0.015) as f32;
    let (width, top) = if resume {
        (
            sample(f, &[225., 228., 392., 424., 436., 442., 448., 450.]),
            sample(f, &[195., 192., 50., 22., 12., 5., 2., 1., 0.]),
        )
    } else {
        (
            sample(
                f,
                &[
                    450., 450., 450., 390., 282., 262., 238., 236., 230., 228., 226., 225.,
                ],
            ),
            sample(
                f,
                &[
                    0., 0., 0., 53., 146., 163., 183., 185., 191., 193., 194., 195.,
                ],
            ),
        )
    };
    let scale = width / 450.;
    let w = 360. * scale;
    let h = height * scale;
    let x = 184. - w / 2. + distance * (w + 12.) / super::tasks::PITCH;
    let y = top * height / 800.;
    let header = rect(x, y - 57.6 * scale, w, 48. * scale);
    Card {
        surface: rect(x, y, w, h),
        header,
        close: rect(
            x + w - header.height,
            header.y,
            header.height,
            header.height,
        ),
        scale,
    }
}
pub fn resume_opacity(age: f64) -> f32 {
    sample((age * 0.015) as f32 - 9., &[1., 0.94, 0.67, 0.46, 0.17, 0.])
}

impl<A> Phone<A> {
    /// Start is a shell destination, so it has no close affordance.
    pub fn start_card(&mut self, card: Card, light: bool, resume: A) {
        let b = card.header;
        let side = b.height;
        self.fill(rect(b.x, b.y, side, side), self.accent);
        for n in 0..4 {
            self.fill(
                rect(
                    b.x + side * (0.23 + 0.29 * (n % 2) as f32),
                    b.y + side * (0.23 + 0.29 * (n / 2) as f32),
                    side * 0.25,
                    side * 0.25,
                ),
                super::WHITE,
            );
        }
        self.text(
            rect(b.x + side + 8., b.y, b.width - side - 8., side),
            "Start",
            24. * card.scale,
            if light { BLACK } else { super::WHITE },
            0,
        );
        self.fill(card.surface, BLACK);
        self.target(card.surface, "Resume Start", resume);
    }
}

/// Logical units. The shell can reclaim this inset without scaling its content.
pub const STRIP_HEIGHT: f32 = 47.;
pub const DOUBLE_TAP_MS: f64 = 260.;
#[derive(Default)]
pub struct NavigationStrip {
    hidden: bool,
    drop: super::motion::Track,
    origin: Option<[f32; 2]>,
}
impl NavigationStrip {
    pub fn hidden(&self) -> bool {
        self.hidden
    }
    pub fn offset(&self, now: f64) -> f32 {
        self.drop.value(now)
    }
    pub fn active(&self, now: f64) -> bool {
        self.drop.active(now)
    }
    pub fn set(&mut self, hidden: bool, now: f64, reduced: bool) {
        if self.hidden != hidden {
            self.hidden = hidden;
            self.drop.to(
                if hidden { STRIP_HEIGHT } else { 0. },
                now,
                super::motion::SETTLE,
                super::motion::MOVE,
            );
        }
        if reduced {
            self.drop.finish()
        }
    }
    pub fn begin(&mut self, x: f32, y: f32, height: f32) {
        let inset = if self.hidden { 20. } else { STRIP_HEIGHT };
        self.origin = (y >= height - inset && y <= height).then_some([x, y]);
    }
    pub fn cancel(&mut self) {
        self.origin = None;
    }
    /// Return true once when a vertical edge swipe takes ownership.
    pub fn swipe(&mut self, x: f32, y: f32, now: f64, reduced: bool) -> bool {
        let Some([sx, sy]) = self.origin else {
            return false;
        };
        let dx = (x - sx).abs();
        let travel = if self.hidden { sy - y } else { y - sy };
        if dx > 12. && dx > travel || travel < -12. {
            self.cancel();
            return false;
        }
        if travel < 12. || travel < dx * 1.25 {
            return false;
        }
        self.cancel();
        self.set(!self.hidden, now, reduced);
        true
    }
}
