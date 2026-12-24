//! Action Center geometry, measured in 360 logical units on Lumia 950.
//! The fixed header and the moving rows use distinct clipping regions.
use super::{Rect, rect};
use crate::timing::Easing;

/// Settings, multiple_recording 119.533 s. The first moving frame is
/// already 186 of 236 projected pixels into the expansion.
pub const SETTINGS_EXPAND_MS: f32 = 160.;
pub const SETTINGS_EXPAND: Easing = Easing::Cubic([0.20, 0.93, 0.79, 1.]);
pub const EXPAND_MS: f32 = 200.;
pub const EXPAND: Easing = Easing::Cubic([0.60, 0., 0.45, 1.]);
pub const RELEASE: Easing = Easing::Cubic([0.25, 0.68, 0.30, 1.]);
/// Expanded Action Center returning to the already active Settings page.
/// At 15 Hz the panel edge moves from 800 to 484, 255 and 0.
pub const SETTINGS_CLOSE_MS: f32 = 200.;
pub const SETTINGS_CLOSE: Easing = Easing::Cubic([1. / 3., 0.496, 2. / 3., 0.618]);
pub const CLOSE_MS: f32 = 240.;
pub const CLOSE: Easing = Easing::Cubic([0.25, 0.29549, 0.88, 0.82745]);
pub const HANDLE: f32 = 16.;
pub const HEADER: f32 = 45.;
#[derive(Clone, Copy, Debug)]
pub struct Drawer {
    pub bottom: f32,
    pub dim: f32,
    pub last_row: f32,
    clip_top: f32,
}
impl Drawer {
    pub fn new(height: f32, reveal: f32, compact: f32) -> Self {
        let bottom = height * reveal.clamp(0., 1.);
        let pull = (bottom - HANDLE).max(0.);
        // At 246 px of an 800 px screen the backdrop is at 25% luminance.
        // Pulling farther initially exposes notifications without dimming again.
        let dim = (pull / 240.).min(0.75)
            + ((bottom - 250.) / (height - 250.).max(1.)).clamp(0., 1.) * 0.25;
        let last_row = (bottom - 127.).min(257.6 - 188.8 * compact.clamp(0., 1.));
        Self {
            bottom,
            dim,
            last_row,
            clip_top: HEADER + ((bottom - 172.) / 24.).clamp(0., 1.) * 19.8,
        }
    }

    /// Start and its wallpaper move as one around the navigation bar.
    pub fn backdrop_scale(self) -> f32 {
        1. - 0.05 * ((self.bottom - HANDLE) / 200.).clamp(0., 1.)
    }
    pub fn light_dim(self, height: f32) -> f32 {
        let pull = (self.bottom - HANDLE).max(0.);
        (pull / 250.).min(0.69)
            + ((self.bottom - 260.) / (height - 260.).max(1.)).clamp(0., 1.) * 0.31
    }
    /// In the light shade the compact row slows down while the handle
    /// keeps following the finger. Coordinates are relative to the header.
    pub fn light_pull(&mut self) {
        let y = self.bottom;
        self.last_row = if y < 173.6 {
            y - 128.8
        } else if y < 213.6 {
            44.8 + (y - 173.6) * 0.20
        } else {
            52.8 + (y - 213.6).min(46.4) * 0.38
        };
        self.clip_top = HEADER + ((y - 173.6) * 0.195).clamp(0., 19.8);
    }
    /// On dismissal the rows accelerate separately from the panel edge.
    pub fn departing(mut self, height: f32, compact: f32) -> Self {
        let travel = 1. - self.bottom / height.max(1.);
        self.last_row = 257.6 - 188.8 * compact - height * travel.powf(2.4) * (2. - 1.2 * compact);
        self.clip_top = HEADER;
        self.dim = (1. - travel * 1.1).max(0.);
        self
    }
    /// The expanded row and backdrop fade have their own travel when
    /// Settings stays mounted underneath (multiple_recording 122.333 s).
    pub fn returning_to_settings(mut self, height: f32) -> Self {
        let travel = 1. - self.bottom / height.max(1.);
        self.last_row = 257.6 - height * 2. * travel.powf(2.7);
        self.clip_top = HEADER;
        self.dim = (1. - travel) * (1. - 0.33 * travel);
        self
    }
    /// Light Settings pull in multiple_recording, frames 43–48 at 15 Hz.
    /// The panel reaches the bottom before the navigation surface retracts.
    /// Return the strip displacement and extra quick-action travel.
    pub fn settings_flick(ms: f32) -> (f32, f32) {
        let t = (ms * 0.015).clamp(0., 5.);
        let i = (t as usize).min(4);
        let sample =
            |points: [f32; 6]| (points[i] + (points[i + 1] - points[i]) * (t - i as f32)) * 0.8;
        (
            sample([0., 0., 29.75, 58.75, 58.75, 58.75]),
            sample([2., 14., 12., 8., 2., 0.]),
        )
    }
    pub fn rebound(ms: f32) -> f32 {
        let t = (ms / 300.).clamp(0., 1.);
        98. * t * (1. - t).powi(3)
    }
    pub fn action(self, i: usize) -> Rect {
        rect(
            8. + (i % 4) as f32 * 89.,
            self.last_row + (i / 4) as f32 * 64. - 192.,
            85.,
            60.,
        )
    }
    pub fn header_clip(self) -> Rect {
        let top = self.clip_top;
        rect(0., top, 360., (self.bottom - top).max(0.))
    }
    /// Project a short flick, but let a slow shallow pull fall closed.
    pub fn opens(started_open: bool, height: f32, travel: f32, velocity: f32) -> bool {
        let distance = travel + velocity.clamp(-2., 2.) * 72.;
        if started_open {
            distance > -0.22 * height
        } else {
            distance > 0.30 * height
        }
    }
}

/// Navigation strip beneath the light Action Center. Values are the
/// observed top edges in the 800-pixel projection, starting at release
/// (multiple_recording.mp4, 117.333 and 122.333 seconds).
#[derive(Clone, Copy, Debug)]
pub enum NavigationReturn {
    FromStart,
    FromSettings,
}
impl NavigationReturn {
    /// Downward displacement in logical units. Keep the underlying page
    /// visible to the bottom of the display until the strip covers it.
    pub fn offset(self, elapsed_ms: f32) -> f32 {
        let edges: &[f32] = match self {
            Self::FromStart => &[800., 767., 752., 746., 744., 741.25],
            Self::FromSettings => &[800., 768., 759., 752., 746., 743., 741.25],
        };
        let frame = (elapsed_ms * 0.015 - 4.).clamp(0., (edges.len() - 1) as f32);
        let i = (frame as usize).min(edges.len() - 2);
        let edge = edges[i] + (edges[i + 1] - edges[i]) * (frame - i as f32);
        (edge - 741.25) * 0.8
    }
}

/// Action Center → Settings over the full-screen picture. Times start at
/// release (multiple_recording 44.667 s), including the drawer's travel.
pub mod picture_launch {
    use super::super::motion::{Pose, row_depth, sample_columns};
    use crate::timing::Easing;

    pub const CLOSE_MS: f32 = 215.;
    pub const CLOSE: Easing = Easing::Cubic([0.33333, 0.55, 0.66667, 0.84]);
    pub const SETTINGS_MS: f32 = 700.;

    /// The cloud band stays fixed as Weather grows past it. Its luminance
    /// falls separately from the tile tint and the drawer's dim layer.
    pub fn wallpaper(ms: f32) -> f32 {
        let keys = [1., 0.94, 0.90, 0.75, 0.22, 0.];
        let time = (ms * 0.015 - 4.).clamp(0., 5.);
        let i = (time as usize).min(4);
        keys[i] + (keys[i + 1] - keys[i]) * (time - i as f32)
    }

    /// Top, Weather, Office (two small rows), camera and media rows.
    /// No Start tile is selected when the launch comes from a quick action.
    pub fn tile(ms: f32, row: f32) -> Pose {
        const STILL: (u16, u8) = (1000, 100);
        const GONE: (u16, u8) = (1800, 0);
        let d = row_depth(row);
        let col = if d <= 2. {
            d
        } else if d < 3. {
            2. + 2. * (d - 2.)
        } else {
            (d + 1.).min(5.)
        };
        sample_columns(
            &[
                (12., [STILL; 6]),
                (
                    16.,
                    [(1300, 100), (1090, 100), (1010, 100), STILL, STILL, STILL],
                ),
                (
                    20.,
                    [
                        (1680, 70),
                        (1280, 100),
                        (1120, 100),
                        (1080, 100),
                        (1040, 100),
                        STILL,
                    ],
                ),
                (
                    24.,
                    [
                        (1750, 45),
                        (1300, 100),
                        (1160, 100),
                        (1110, 100),
                        (1050, 100),
                        STILL,
                    ],
                ),
                (
                    28.,
                    [
                        GONE,
                        (1510, 70),
                        (1240, 100),
                        (1180, 100),
                        (1080, 100),
                        (1050, 100),
                    ],
                ),
                (
                    32.,
                    [GONE, GONE, (1780, 14), (1570, 40), (1390, 66), (1280, 90)],
                ),
                (36., [GONE, GONE, GONE, GONE, (1800, 13), GONE]),
                (40., [GONE; 6]),
            ],
            ms,
            col,
            1000.,
        )
    }
}
