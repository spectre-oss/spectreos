//! Portrait task switcher. Geometry from multiple_recording.mp4 at
//! 174.8–178.6 s. App surfaces include their own miniature system bars.
use super::{
    BLACK, D, Phone, Rect, Symbol, SystemIcon, WHITE, center,
    motion::{IN, MOVE, OUT, Track},
    rect,
};
use crate::timing::Easing;

/// Home from overview, samples 59–74. The backdrop vanishes before
/// the cards. The bottom tile row appears six intervals later.
pub const HOME_MS: f32 = 1000.;
pub fn card_alpha(progress: f32) -> f32 {
    sample(progress * 15. / 4., &[0.94, 0.63, 0.33, 0.20, 0.])
}
pub fn home_wave(progress: f32, row: f32) -> super::motion::Pose {
    let age = sample(
        progress,
        &[
            0.,
            0.,
            0.,
            0.,
            0.,
            13.,
            14.,
            17.,
            19.,
            20.,
            21.5,
            23.,
            25.,
            28.,
            33.,
            super::motion::START_RETURN_FRAMES,
        ],
    );
    super::motion::tile_wave(age / 0.06, row, true, false)
}
pub const HOLD_MS: f64 = 500.;
pub const PITCH: f32 = 192.;
pub const OPEN_MS: f32 = 8000. / 15.;
pub const DROP_MS: f32 = 200.;
pub const SNAP_MS: f32 = 1000. / 3.;

fn sample(t: f32, values: &[f32]) -> f32 {
    let f = t.clamp(0., 1.) * (values.len() - 1) as f32;
    let i = (f as usize).min(values.len() - 2);
    values[i] + (values[i + 1] - values[i]) * (f - i as f32)
}
#[derive(Clone, Copy, Debug)]
pub struct Card {
    pub surface: Rect,
    pub header: Rect,
    pub close: Rect,
    pub scale: f32,
}
impl Card {
    pub fn at(height: f32, progress: f32, distance: f32, dy: f32) -> Self {
        // Surface width at each 15 Hz sample, from a 450 px source.
        let scale = sample(
            progress,
            &[450., 390., 298., 256., 237., 231., 227., 225., 225.],
        ) / 450.;
        let w = 360. * scale;
        let h = height * scale;
        let gap = sample(progress, &[120., 106., 33., 17., 16., 16., 15., 15., 15.]) * 0.8;
        let x = 180. + 4. * (progress * 8.).min(1.) - w / 2. + distance * (w + gap) / PITCH;
        let shift = sample(progress, &[0., 1., -1., -2., -4., -4., -4., -4., -4.]);
        let y = height * 0.5 - h / 2. + dy + 0.8 * shift;
        let header = rect(x, y - 57.6 * scale, w, 48. * scale);
        Self {
            surface: rect(x, y, w, h),
            header,
            close: rect(x + w - 48. * scale, header.y, 48. * scale, header.height),
            scale,
        }
    }
}
#[derive(Default)]
pub struct Deck {
    pub reveal: Track,
    pub offset: Track,
    pub drop: Track,
    pub lifted: Option<usize>,
    pub removing: bool,
    pub closing_gap: Option<usize>,
    gap: Track,
    dropped_at: f64,
    flick: bool,
}
impl Deck {
    pub fn open(&mut self, now: f64, reduced: bool) {
        *self = Self::default();
        self.reveal
            .to(1., now, if reduced { 0. } else { OPEN_MS }, Easing::Linear);
    }
    pub fn active(&self, now: f64) -> bool {
        self.removing
            || [self.reveal, self.offset, self.drop, self.gap]
                .iter()
                .any(|t| t.active(now))
    }
    pub fn card(&self, i: usize, height: f32, now: f64) -> Card {
        let gap = if self.closing_gap.is_some_and(|first| i >= first) {
            self.gap.value(now)
        } else {
            0.
        };
        let dy = if self.lifted == Some(i) {
            self.drop.value(now)
        } else {
            0.
        };
        Card::at(
            height,
            self.reveal.value(now),
            i as f32 * PITCH - self.offset.value(now) + gap,
            dy,
        )
    }
    /// On resume, center the selected app as the surface expands. Rebase
    /// any interrupted gap or vertical rebound at its current position.
    pub fn resume(&mut self, index: usize, now: f64, reduced: bool) {
        let ms = if reduced { 0. } else { 180. };
        for (track, target) in [
            (&mut self.offset, index as f32 * PITCH),
            (&mut self.gap, 0.),
            (&mut self.drop, 0.),
        ] {
            track.snap(track.value(now));
            track.to(target, now, ms, MOVE);
        }
        self.reveal
            .to(0., now, if reduced { 0. } else { 300. }, MOVE);
    }
    pub fn pan(&mut self, x: f32, count: usize) {
        let max = count.saturating_sub(1) as f32 * PITCH;
        let clamped = x.clamp(0., max);
        self.offset.snap(clamped + (x - clamped) * 0.22);
    }
    pub fn settle(&mut self, velocity: f32, count: usize, now: f64, reduced: bool) {
        let projected = self.offset.value(now) + velocity.clamp(-2., 2.) * 110.;
        let goal = (projected / PITCH)
            .round()
            .clamp(0., count.saturating_sub(1) as f32)
            * PITCH;
        self.offset
            .to(goal, now, if reduced { 0. } else { SNAP_MS }, IN);
    }
    pub fn lift(&mut self, index: usize, y: f32) {
        self.lifted = Some(index);
        self.drop.snap(y.max(0.));
    }
    pub fn release(&mut self, remove: bool, speed: f32, height: f32, now: f64, reduced: bool) {
        self.removing = remove;
        let dragged = remove && self.drop.value(now) > height * 0.12;
        self.flick = dragged && speed > 1.5;
        let duration = if reduced {
            0.
        } else if self.flick {
            1000. / 15.
        } else if dragged {
            2000. / 15.
        } else {
            DROP_MS
        };
        self.dropped_at = now + f64::from(duration);
        self.drop.to(
            if remove {
                (height * 0.75).max(self.drop.value(now))
            } else {
                0.
            },
            now,
            duration,
            if dragged {
                Easing::Linear
            } else if remove {
                OUT
            } else {
                MOVE
            },
        );
        if remove {
            self.offset.snap(self.offset.value(now));
        }
    }
    pub fn tick(&mut self, count: usize, now: f64, reduced: bool) -> Option<usize> {
        if reduced {
            self.reveal.snap(1.);
            self.gap.snap(0.);
            if self.offset.active(now) {
                self.offset.finish();
            }
            if self.drop.active(now) {
                self.drop.finish();
            }
        }
        if self.drop.active(now) {
            return None;
        }
        if !self.removing {
            if self.drop.value(now) == 0. {
                self.lifted = None;
            }
            return None;
        }
        let i = self.lifted.take()?;
        self.removing = false;
        self.drop.snap(0.);
        self.closing_gap = Some(i);
        self.gap.snap(PITCH);
        // The slow pull in frames 39–50 leaves a one-frame pause. In the
        // following flick the neighboring card starts moving during release.
        let (start, ms, curve) = if self.flick {
            (
                self.dropped_at - 1000. / 15.,
                400.,
                Easing::Cubic([0.819, 0.004, 0.067, 1.]),
            )
        } else {
            (
                self.dropped_at + 1000. / 15.,
                SNAP_MS,
                Easing::Cubic([0.832, 0.0755, 0.158, 0.9386]),
            )
        };
        let ms = if reduced { 0. } else { ms };
        self.gap.to(0., start, ms, curve);
        let next = i.saturating_sub(1).min(count.saturating_sub(2));
        self.offset.to(next as f32 * PITCH, start, ms, curve);
        Some(i)
    }
}

pub struct Preview<'a> {
    pub label: &'a str,
    pub icon: Symbol<'a>,
    pub light: bool,
    pub commands: &'a [D],
}
impl<A> Phone<A> {
    /// Render a snapshot inside a card. Only the two overview actions
    /// participate in hit testing, never the underlying app's controls.
    pub fn task_card(&mut self, card: Card, preview: Preview<'_>, [resume, close]: [A; 2]) {
        let Preview {
            label,
            icon,
            light,
            commands,
        } = preview;
        let ink = if light { BLACK } else { WHITE };
        let r = card.surface;
        let head = card.header;
        self.fill(rect(head.x, head.y, head.height, head.height), self.accent);
        self.symbol(
            center(
                rect(head.x, head.y, head.height, head.height),
                head.height * 0.75,
            ),
            icon,
            WHITE,
        );
        self.text(
            rect(
                head.x + head.height + 8.,
                head.y,
                head.width - 2. * head.height - 12.,
                head.height,
            ),
            label,
            24. * card.scale,
            ink,
            0,
        );
        self.symbol(
            center(card.close, card.scale * 24.),
            Symbol::Icon(SystemIcon::Close),
            ink,
        );
        self.commands.push(D::PushClip(r));
        self.commands.push(D::PushTransform {
            origin: [0., 0.],
            translate: [r.x, r.y],
            scale: [card.scale; 2],
            rotation_rad: 0.,
        });
        self.commands.extend_from_slice(commands);
        self.commands.extend([D::PopTransform, D::PopClip]);
        self.target(r, &format!("Resume {label}"), resume);
        self.target(card.close, &format!("Close {label}"), close);
    }
}
