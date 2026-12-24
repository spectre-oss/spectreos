//! Grouped app list geometry in phone units. The search box stays above
//! the active letter, and the next letter pushes the active one offscreen.
pub const TOP: f32 = 72.;
pub const HEADING: f32 = 48.;
pub const PITCH: f32 = 44.;

#[derive(Clone, Debug)]
pub struct Group {
    pub key: char,
    pub first: usize,
    pub count: usize,
    pub start: f32,
}
impl Group {
    pub fn end(&self) -> f32 {
        self.start + HEADING + self.count as f32 * PITCH
    }
    pub fn heading(&self, offset: f32) -> f32 {
        TOP + (self.start - offset)
            .max(0.)
            .min(self.end() - offset - HEADING)
    }
    pub fn row(&self, offset: f32, index: usize) -> f32 {
        TOP + self.start + HEADING + index as f32 * PITCH - offset
    }
}
#[derive(Default)]
pub struct Index(pub Vec<Group>);
impl Index {
    pub fn sorted(keys: impl IntoIterator<Item = char>) -> Self {
        let mut groups = Vec::<Group>::new();
        for (i, key) in keys.into_iter().enumerate() {
            if let Some(last) = groups.last_mut()
                && last.key == key
            {
                last.count += 1;
            } else {
                let start = groups.last().map_or(0., Group::end);
                groups.push(Group {
                    key,
                    first: i,
                    count: 1,
                    start,
                });
            }
        }
        Self(groups)
    }
    pub fn limit(&self, bottom: f32) -> f32 {
        (TOP + self.0.last().map_or(0., Group::end) + 8. - bottom).max(0.)
    }
    pub fn anchor(&self, key: char, bottom: f32) -> Option<f32> {
        self.0
            .iter()
            .find(|g| g.key == key)
            .map(|g| g.start.min(self.limit(bottom)))
    }
    pub fn current(&self, offset: f32) -> Option<char> {
        self.0.iter().find(|g| g.end() > offset).map(|g| g.key)
    }
}

use super::{
    Phone, Rect, WHITE,
    motion::{self, Pose, Track},
    rect,
};
use crate::Color;

/// Phone semantic zoom (Windows Phone 8.1 controls, pp. 193 and 199).
/// The reference specifies scale and cross-fade, but no duration.
#[derive(Default)]
pub struct Zoom {
    progress: Track,
    origin: [f32; 2],
}

impl Zoom {
    pub fn set(&mut self, directory: bool, origin: [f32; 2], now: f64, reduced: bool) {
        let target = if directory { 1. } else { 0. };
        if !self.active(now) {
            self.origin = origin;
            self.progress.snap(1. - target);
        }
        let distance = (target - self.progress.value(now)).abs();
        self.progress.to(
            target,
            now,
            if reduced {
                0.
            } else {
                motion::ENTER * distance
            },
            motion::MOVE,
        );
    }
    /// Back returns through the original header, even if the pointer
    /// that dismissed the directory was in the navigation strip.
    pub fn restore(&mut self, now: f64, reduced: bool) {
        self.set(false, self.origin, now, reduced);
    }
    pub fn active(&self, now: f64) -> bool {
        self.progress.active(now)
    }
    pub fn finish(&mut self) {
        self.progress.finish()
    }
    pub fn frame(&self, directory: bool, now: f64, viewport: Rect) -> ZoomFrame {
        let t = if self.active(now) {
            self.progress.value(now)
        } else if directory {
            1.
        } else {
            0.
        };
        let [x, y] = self.origin;
        let pivot = rect(
            x - viewport.width / 2.,
            y - viewport.height / 2.,
            viewport.width,
            viewport.height,
        );
        ZoomFrame {
            pivot,
            detail: Pose::zoom(1. - 0.15 * t, 1. - 0.9 * t),
            directory: Pose::zoom(1. + 0.15 * (1. - t), t),
        }
    }
}

pub struct ZoomFrame {
    pub pivot: Rect,
    pub detail: Pose,
    pub directory: Pose,
}
impl ZoomFrame {
    /// Keep target bounds aligned with the scaled content around the
    /// finger, including when a second tap interrupts the transition.
    pub fn project(&self, r: Rect, pose: Pose) -> Rect {
        let x = self.pivot.x + self.pivot.width / 2.;
        let y = self.pivot.y + self.pivot.height / 2.;
        rect(
            x + (r.x - x) * pose.scale,
            y + (r.y - y) * pose.scale,
            r.width * pose.scale,
            r.height * pose.scale,
        )
    }
}

/// Four columns by seven rows, including number and symbol buckets.
pub const LETTERS: &str = "#ABCDEFGHIJKLMNOPQRSTUVWXYZ…";
pub fn cell(viewport: Rect, index: usize) -> Rect {
    let pitch = (viewport.width / 4.).min(viewport.height / 7.);
    let gap = pitch * 0.1;
    rect(
        viewport.x + (viewport.width - 4. * pitch) * 0.5 + (index % 4) as f32 * pitch + gap / 2.,
        viewport.y + (viewport.height - 7. * pitch) * 0.5 + (index / 4) as f32 * pitch + gap / 2.,
        pitch - gap,
        pitch - gap,
    )
}

impl<A> Phone<A> {
    pub fn alphabet(
        &mut self,
        viewport: Rect,
        index: &Index,
        light: bool,
        mut action: impl FnMut(char) -> (A, Pose),
    ) {
        let empty = if light {
            Color(224, 224, 224, 255)
        } else {
            Color(33, 33, 33, 255)
        };
        let muted = if light {
            Color(106, 106, 106, 255)
        } else {
            Color(128, 128, 128, 255)
        };
        for (i, c) in LETTERS.chars().enumerate() {
            let enabled = index.0.iter().any(|g| g.key == c);
            let r = cell(viewport, i);
            let (a, pose) = action(c);
            if enabled {
                self.begin_pose(r, pose);
            }
            self.fill(r, if enabled { self.accent } else { empty });
            let key = c.to_lowercase().to_string();
            self.text(
                rect(
                    r.x + r.width * 0.08,
                    r.y + r.height * 0.36,
                    r.width * 0.86,
                    r.height * 0.52,
                ),
                &key,
                r.height * 0.42,
                if enabled { WHITE } else { muted },
                0,
            );
            if enabled {
                self.end_pose();
                self.target(r, &c.to_string(), a);
            }
        }
    }
}

/// The icon moves about two projection pixels inward on a 430 px row.
/// The label and icon compress together without a highlight across the row.
pub fn row_press(progress: f32) -> Pose {
    Pose::zoom(1. - 0.01 * progress.clamp(0., 1.), 1.)
}

impl<A> Phone<A> {
    /// An All apps entry. The caller owns clipping and the hit rectangle
    /// because the leading part of a row can scroll behind the sticky letter.
    pub fn app_row(
        &mut self,
        row: Rect,
        label: &str,
        icon: super::Symbol,
        ink: Color,
        press: Pose,
    ) {
        use super::{Symbol, SystemIcon};
        self.begin_pose(row, press);
        let tile = rect(row.x, row.y, 40.8, 40.8);
        self.fill(tile, self.accent);
        let x = tile.x + 20.4;
        let y = tile.y + 20.4;
        match icon {
            Symbol::Icon(SystemIcon::Alarm) => {
                for side in [-1., 1.] {
                    self.app_disc(x + side * 8.2, y - 8.2, 5.4, WHITE);
                }
                self.app_disc(x, y + 0.9, 13.8, self.accent);
                self.app_disc(x, y + 0.9, 12.9, WHITE);
                self.app_disc(x, y + 0.9, 11.3, self.accent);
                self.line([x - 6., y - 3.], [x, y + 0.9], 0.9, WHITE);
                self.line([x, y + 0.9], [x + 7., y - 5.8], 0.9, WHITE);
                self.app_disc(x, y + 0.9, 1.6, WHITE);
            }
            Symbol::Icon(SystemIcon::Settings) => {
                for n in 0..8 {
                    let (dy, dx) = ((n as f32 + 0.5) * std::f32::consts::FRAC_PI_4).sin_cos();
                    self.line(
                        [x + dx * 10., y + dy * 10.],
                        [x + dx * 14.6, y + dy * 14.6],
                        4.6,
                        WHITE,
                    );
                }
                self.app_disc(x, y, 11.5, WHITE);
                self.app_disc(x, y, 8., self.accent);
            }
            _ => self.symbol(super::center(tile, 30.), icon, WHITE),
        }
        // Label ink starts 18 pixels below the row top in both 450 px clips.
        self.text(
            rect(row.x + 52., row.y + 4., row.width - 59., 40.),
            label,
            17.,
            ink,
            0,
        );
        self.end_pose();
    }
    fn app_disc(&mut self, x: f32, y: f32, r: f32, color: Color) {
        self.commands.push(super::D::Ellipse {
            bounds: rect(x - r, y - r, 2. * r, 2. * r),
            color,
        });
    }
}
