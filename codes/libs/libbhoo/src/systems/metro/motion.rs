//! Metro durations are milliseconds. Retarget from presentation values.
use crate::timing::Easing;
pub const IN: Easing = Easing::Cubic([0.1, 0.9, 0.2, 1.]);
pub const OUT: Easing = Easing::Cubic([0.7, 0., 1., 0.5]);
pub const MOVE: Easing = Easing::Cubic([0.4, 0., 0.2, 1.]);
pub const PRESS: f32 = 80.;
pub const EXIT: f32 = 120.;
pub const SETTLE: f32 = 160.;
/// Shared Start ↔ All apps travel time, independent of pivot and press timing.
pub const SHELL_SLIDE_MS: f32 = 240.;
pub const ENTER: f32 = 240.;
pub const STAGGER: f32 = 24.;

/// Event and paint times can reach the same deadline via different
/// sums of 15 Hz and 60 Hz intervals. Ignore sub-microsecond roundoff
/// so a hold doesn't open one display frame late.
pub fn reached(now: f64, deadline: f64) -> bool {
    now + 0.001 >= deadline
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Track {
    from: f32,
    to: f32,
    start: f64,
    duration: f32,
    curve: Easing,
}
impl Track {
    pub fn duration_ms(self) -> f32 {
        self.duration
    }
    pub fn value(self, now: f64) -> f32 {
        if self.duration <= 0. {
            return self.to;
        }
        let t = self.curve.sample((now - self.start) as f32 / self.duration);
        self.from + (self.to - self.from) * t
    }
    pub fn active(self, now: f64) -> bool {
        self.duration > 0. && now < self.start + self.duration as f64
    }
    pub fn finish(&mut self) {
        self.snap(self.to)
    }
    pub fn snap(&mut self, v: f32) {
        *self = Self {
            from: v,
            to: v,
            ..Self::default()
        }
    }
    pub fn to(&mut self, target: f32, now: f64, duration: f32, curve: Easing) {
        if duration <= 0. {
            self.snap(target);
            return;
        }
        if self.to == target {
            return;
        }
        *self = Self {
            from: self.value(now),
            to: target,
            start: now,
            duration,
            curve,
        }
    }
}

use super::{D, Phone, Rect};
/// Independent switch tracks keyed by control identity. Only unsettled
/// thumbs need storage. A new grab starts at the displayed fraction.
pub struct Switches<A> {
    tracks: Vec<(A, Track)>,
    held: Option<(A, f32)>,
}
impl<A> Default for Switches<A> {
    fn default() -> Self {
        Self {
            tracks: Vec::new(),
            held: None,
        }
    }
}
impl<A: Copy + PartialEq> Switches<A> {
    pub fn position(&self, id: A, on: bool, now: f64) -> f32 {
        self.tracks
            .iter()
            .find(|(key, _)| *key == id)
            .map_or(if on { 1. } else { 0. }, |(_, track)| track.value(now))
    }
    fn track(&mut self, id: A, start: f32) -> &mut Track {
        if let Some(i) = self.tracks.iter().position(|(key, _)| *key == id) {
            return &mut self.tracks[i].1;
        }
        let mut track = Track::default();
        track.snap(start);
        self.tracks.push((id, track));
        &mut self.tracks.last_mut().unwrap().1
    }
    pub fn grab(&mut self, id: A, on: bool, now: f64) {
        let start = self.position(id, on, now);
        self.track(id, start).snap(start);
        self.held = Some((id, start));
    }
    pub fn drag(&mut self, delta: f32, travel: f32) {
        if let Some((id, start)) = self.held {
            self.track(id, start)
                .snap((start + delta / travel.max(1.)).clamp(0., 1.));
        }
    }
    pub fn settle(&mut self, id: A, on: bool, now: f64, reduced: bool) {
        if self.held.is_some_and(|(key, _)| key == id) {
            self.held = None;
        }
        let end = if on { 1. } else { 0. };
        self.track(id, 1. - end)
            .to(end, now, if reduced { 0. } else { SETTLE }, MOVE);
    }
    pub fn tick(&mut self, now: f64, reduced: bool) {
        self.tracks.retain(|(id, track)| {
            self.held.is_some_and(|(key, _)| key == *id) || !reduced && track.active(now)
        });
    }
    pub fn active(&self, now: f64) -> bool {
        self.tracks.iter().any(|(_, t)| t.active(now))
    }
    pub fn reset(&mut self, id: A) {
        self.tracks.retain(|(key, _)| *key != id);
        if self.held.is_some_and(|(key, _)| key == id) {
            self.held = None;
        }
    }
}

/// Logical presentation of a layer. The final hit geometry is kept separately.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub alpha: f32,
}
impl Default for Pose {
    fn default() -> Self {
        Self {
            x: 0.,
            y: 0.,
            scale: 1.,
            alpha: 1.,
        }
    }
}
impl Pose {
    pub fn slide(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            ..Self::default()
        }
    }
    pub fn zoom(scale: f32, alpha: f32) -> Self {
        Self {
            scale,
            alpha,
            ..Self::default()
        }
    }
    /// Project a local hit rectangle with the same origin as begin_pose.
    /// Keep hidden controls outside the viewport until their layer appears.
    pub fn hit_bounds(self, frame: Rect, local: Rect) -> Rect {
        if self.alpha <= 0. || self.scale <= 0. {
            return super::rect(-1., -1., 0., 0.);
        }
        let cx = frame.x + frame.width * 0.5;
        let cy = frame.y + frame.height * 0.5;
        super::rect(
            cx + (local.x - cx) * self.scale + self.x,
            cy + (local.y - cy) * self.scale + self.y,
            local.width * self.scale,
            local.height * self.scale,
        )
    }

    /// Express a stationary image in the coordinates of a moving layer.
    /// Apply outermost first for nested poses. Start uses this to move
    /// the tile clip and its glyph over a shared, screen-fixed texture.
    pub fn anchored(self, frame: Rect, image: Rect) -> Rect {
        if self.scale <= 0. {
            return image;
        }
        let cx = frame.x + frame.width * 0.5;
        let cy = frame.y + frame.height * 0.5;
        Rect {
            x: cx + (image.x - cx - self.x) / self.scale,
            y: cy + (image.y - cy - self.y) / self.scale,
            width: image.width / self.scale,
            height: image.height / self.scale,
        }
    }

    pub fn fade(alpha: f32) -> Self {
        Self::zoom(1., alpha)
    }
}
impl<A> Phone<A> {
    /// Start a picture-backed tile. Finish the face with end_pose().
    /// In light Start editing (267 s) the white mark fades over an
    /// already dimmed picture. A single group would leave it white.
    /// Launch, drag and removal still composite the entire tile once.
    pub fn begin_picture_tile(
        &mut self,
        frame: Rect,
        pose: Pose,
        picture: Rect,
        image: crate::Image,
        fade_face_separately: bool,
    ) {
        self.begin_pose(frame, pose);
        self.commands.push(D::PushClip(frame));
        self.image(pose.anchored(frame, picture), image);
        self.commands.push(D::PopClip);
        if fade_face_separately && pose.alpha > 0. && pose.alpha < 1. {
            self.end_pose();
            self.begin_pose(frame, pose);
        }
    }
    pub fn begin_pose(&mut self, frame: Rect, pose: Pose) {
        self.begin_bounded_pose(frame, frame, pose)
    }

    /// Zoom about the center of `frame` while compositing only `content`.
    /// Both rectangles are local to the parent. Include all child motion
    /// and shadows in the content bounds when the group can fade.
    pub fn begin_bounded_pose(&mut self, frame: Rect, content: Rect, pose: Pose) {
        self.commands.push(D::PushTransform {
            origin: [frame.x + frame.width * 0.5, frame.y + frame.height * 0.5],
            translate: [pose.x, pose.y],
            scale: [pose.scale; 2],
            rotation_rad: 0.,
        });
        self.commands.push(D::PushLayer {
            bounds: content,
            alpha: pose.alpha.clamp(0., 1.),
        })
    }
    pub fn end_pose(&mut self) {
        self.commands.extend([D::PopLayer, D::PopTransform])
    }
}
type Sample = [(u16, u8); 5];

/// The pressed handset moves right 0.9 and down 1.4 projection pixels
/// in phone-opening frames 35–37 at 450 × 800.
/// Their picture stays registered. The departing wave begins at rest.
pub fn tile_press(progress: f32) -> Pose {
    let t = progress.clamp(0., 1.);
    Pose {
        x: 0.8 * t,
        y: 1.25 * t,
        ..Pose::zoom(1. - 0.02 * t, 1.)
    }
}

pub const START_RETURN_FRAMES: f32 = 53.;
pub const START_RETURN_MS: f32 = START_RETURN_FRAMES * 1000. / 60.;
pub const PHONE_ENTRY_MS: f32 = 700.;

/// Start's return wave measured against the settled wallpaper and solid
/// tiles in return-to-start.mp4. Each column represents a medium tile row
/// from the top down. Samples are (scale in ten-thousandths, opacity in %).
/// The first small-tile pair enters together. Interpolate between rows for
/// other grid positions and between samples for independent refresh rates.
fn start_return(elapsed: f32, row: f32) -> Pose {
    const HIDDEN: (u16, u8) = (7800, 0);
    const END: (u16, u8) = (10000, 100);
    // Elapsed 60 Hz intervals since the Windows button release at frame 47.
    // Repeated projection frames are omitted so playback stays continuous.
    // The row just beyond the navigation strip briefly peeks through.
    // Its top is at 715 and 736 px in frames 61 and 62. Once it is
    // hidden again, continue along the last visible row's settling curve.
    const KEYS: &[(f32, [(u16, u8); 6])] = &[
        (13., [HIDDEN; 6]),
        (
            14.,
            [HIDDEN, HIDDEN, HIDDEN, HIDDEN, (8170, 19), (8370, 23)],
        ),
        (
            15.,
            [HIDDEN, HIDDEN, HIDDEN, (8090, 15), (8770, 48), (8930, 51)],
        ),
        (
            17.,
            [HIDDEN, HIDDEN, HIDDEN, (8660, 42), (9140, 72), (9140, 72)],
        ),
        (
            18.,
            [
                HIDDEN,
                HIDDEN,
                (8410, 26),
                (8970, 56),
                (9290, 82),
                (9290, 82),
            ],
        ),
        (
            19.,
            [
                HIDDEN,
                (7970, 12),
                (8710, 39),
                (9130, 66),
                (9410, 91),
                (9410, 91),
            ],
        ),
        (
            20.,
            [
                (8350, 24),
                (8710, 37),
                (9110, 64),
                (9390, 84),
                (9590, 99),
                (9590, 99),
            ],
        ),
        (
            21.,
            [
                (8670, 38),
                (8900, 51),
                (9270, 75),
                (9490, 90),
                (9650, 100),
                (9650, 100),
            ],
        ),
        (
            23.,
            [
                (9090, 63),
                (9270, 74),
                (9470, 90),
                (9630, 96),
                (9730, 100),
                (9730, 100),
            ],
        ),
        (
            24.,
            [
                (9250, 73),
                (9380, 83),
                (9550, 93),
                (9690, 98),
                (9790, 100),
                (9790, 100),
            ],
        ),
        (
            26.,
            [
                (9450, 92),
                (9540, 96),
                (9690, 98),
                (9770, 100),
                (9850, 100),
                (9850, 100),
            ],
        ),
        (
            29.,
            [
                (9690, 100),
                (9750, 100),
                (9810, 100),
                (9850, 100),
                (9910, 100),
                (9910, 100),
            ],
        ),
        (
            33.,
            [
                (9830, 100),
                (9870, 100),
                (9910, 100),
                (9930, 100),
                (9970, 100),
                (9970, 100),
            ],
        ),
        // The last pixel of travel is visible in the handset long
        // after the bottom row settles. Use the center of the bright
        // glyph, since the antialiased edge rounds to a whole pixel.
        (35., settling([9883, 9905, 9930, 9955, 9972, 9972])),
        (36., settling([9904, 9922, 9944, 9963, 9979, 9979])),
        (40., settling([9963, 9974, 9985, 9990, 10000, 10000])),
        (42., settling([9971, 9979, 9989, 9994, 10000, 10000])),
        (43., settling([9978, 9984, 9992, 9996, 10000, 10000])),
        (45., settling([9988, 9991, 9996, 9999, 10000, 10000])),
        (47., settling([9995, 9999, 10000, 10000, 10000, 10000])),
        (49., settling([9997, 9999, 10000, 10000, 10000, 10000])),
        (51., settling([9998, 10000, 10000, 10000, 10000, 10000])),
        (START_RETURN_FRAMES, [END; 6]),
    ];
    let depth = row_depth(row);
    let mut pose = sample_columns(KEYS, elapsed, return_column(row).min(5.), 10000.);
    // The small tiles halfway down rows 0 and 2 have independent fades.
    // In return-to-start.mp4 the orange face is still black at frame 62,
    // then reaches full strength by 71. The messaging mark peaks at 74.
    // Preserve the measured zoom and blend only opacity at partial scrolls.
    let (column, weight) = if depth < 1. {
        (0, 1. - (2. * depth - 1.).abs())
    } else if (2. ..3.).contains(&depth) {
        (1, 1. - (2. * depth - 5.).abs())
    } else {
        return pose;
    };
    const SMALL: &[(f32, [u8; 2])] = &[
        (15., [0, 0]),
        (18., [0, 38]),
        (19., [0, 53]),
        (20., [26, 77]),
        (21., [41, 85]),
        (23., [65, 96]),
        (24., [77, 100]),
        (26., [94, 100]),
        (27., [100, 100]),
    ];
    let tick = elapsed * 0.06;
    let hi = SMALL.partition_point(|(at, _)| *at <= tick);
    let alpha = if hi == 0 {
        0.
    } else if hi == SMALL.len() {
        1.
    } else {
        let (a, from) = SMALL[hi - 1];
        let (b, to) = SMALL[hi];
        (from[column] as f32 + (to[column] - from[column]) as f32 * (tick - a) / (b - a)) / 100.
    };
    pose.alpha += (alpha - pose.alpha) * weight;
    pose
}

const fn settling([a, b, c, d, e, f]: [u16; 6]) -> [(u16, u8); 6] {
    [(a, 100), (b, 100), (c, 100), (d, 100), (e, 100), (f, 100)]
}

/// In phone-opening.mp4 the solid Weather tile shows the exit scale
/// directly. The surrounding rows are fitted to their wallpaper patches.
fn start_exit(elapsed: f32, row: f32, selected: bool) -> Pose {
    const STILL: (u16, u8) = (1000, 100);
    const GONE: (u16, u8) = (1850, 0);
    // The small tiles at half pitches 0.5 and 2.5 have distinct
    // departures. In particular the Photos tile still crosses the top
    // edge at frame 48, after the first row has already cleared.
    const KEYS: &[(f32, [(u16, u8); 7])] = &[
        (0., [STILL; 7]),
        (2., [STILL; 7]),
        (
            3.,
            [
                (1095, 100),
                (1055, 100),
                (1025, 100),
                STILL,
                STILL,
                STILL,
                STILL,
            ],
        ),
        (
            6.,
            [
                (1210, 100),
                (1140, 100),
                (1090, 100),
                (1025, 100),
                STILL,
                STILL,
                STILL,
            ],
        ),
        (
            7.,
            [
                (1295, 100),
                (1208, 100),
                (1140, 100),
                (1050, 100),
                (1022, 100),
                (1005, 100),
                STILL,
            ],
        ),
        (
            8.,
            [
                (1470, 70),
                (1390, 90),
                (1285, 100),
                (1140, 100),
                (1080, 100),
                (1050, 100),
                (1015, 100),
            ],
        ),
        (
            9.,
            [
                (1660, 32),
                (1390, 90),
                (1285, 100),
                (1140, 100),
                (1080, 100),
                (1050, 100),
                (1015, 100),
            ],
        ),
        (
            10.,
            [
                GONE,
                (1526, 66),
                (1385, 82),
                (1200, 100),
                (1130, 100),
                (1085, 100),
                (1040, 100),
            ],
        ),
        (
            11.,
            [
                GONE,
                (1665, 8),
                (1665, 32),
                (1370, 82),
                (1260, 100),
                (1190, 100),
                (1120, 100),
            ],
        ),
        (
            12.,
            [
                GONE,
                GONE,
                (1840, 5),
                (1500, 56),
                (1355, 89),
                (1265, 100),
                (1170, 100),
            ],
        ),
        (
            14.,
            [
                GONE,
                GONE,
                GONE,
                (1840, 9),
                (1620, 38),
                (1480, 63),
                (1340, 95),
            ],
        ),
        (
            15.,
            [
                GONE,
                GONE,
                GONE,
                (1840, 9),
                (1620, 38),
                (1480, 63),
                (1340, 95),
            ],
        ),
        (16., [GONE; 7]),
    ];
    // The selected tile lingers in front of the wave. Its handset
    // rises by 1, 11, 21 and 52 px in frames 41, 44, 45 and 46.
    // Blend into the ordinary stagger one medium row further down.
    let delay = if selected { 61. * (1. - row) } else { 0. };
    let depth = row_depth(row).min(4.);
    let column = if depth <= 1. {
        depth * 2.
    } else if depth <= 2. {
        depth + 1.
    } else if depth <= 3. {
        depth * 2. - 1.
    } else {
        depth + 2.
    };
    let mut p = sample_columns(KEYS, (elapsed - delay).max(0.), column, 1000.);
    if selected {
        const FRONT: &[(f32, [(u16, u8); 2])] = &[
            (0., [STILL; 2]),
            (2., [STILL; 2]),
            (3., [(1003, 100); 2]),
            (6., [(1033, 100); 2]),
            (7., [(1063, 100); 2]),
            (8., [(1150, 100); 2]),
            (10., [(1320, 0); 2]),
        ];
        let front = sample_columns(FRONT, elapsed, 0., 1000.);
        let weight = (1. - depth).max(0.);
        p.scale += (front.scale - p.scale) * weight;
        p.alpha += (front.alpha - p.alpha) * weight;
    }
    p.alpha = p.alpha.min((16. - elapsed * 0.06).clamp(0., 1.));
    p
}

// Two units of padding below the status bar and three medium pitches
// spanning 356 units on the 360 × 640 reference viewport.
pub(super) fn row_depth(row: f32) -> f32 {
    ((row * 566. - 2.) / (356. / 3.)).max(0.)
}

fn return_column(row: f32) -> f32 {
    let depth = row_depth(row);
    // On return the first pair of small tiles enters almost together.
    if depth < 1. {
        depth * depth * depth
    } else {
        depth
    }
}

pub(super) fn sample_rows(keys: &[(f32, Sample)], elapsed: f32, row: f32) -> Pose {
    sample_columns(keys, elapsed, return_column(row).min(4.), 1000.)
}

pub(super) fn sample_columns<const N: usize>(
    keys: &[(f32, [(u16, u8); N])],
    elapsed: f32,
    column: f32,
    scale_unit: f32,
) -> Pose {
    let time = elapsed * 0.06;
    let hi = keys.partition_point(|(at, _)| *at <= time);
    // The endpoints are uniform across the row samples.
    if hi == 0 || hi == keys.len() {
        let (_, samples) = keys[hi.saturating_sub(1)];
        let (scale, opacity) = samples[0];
        return Pose::zoom(scale as f32 / scale_unit, opacity as f32 / 100.);
    }
    let (a, from) = &keys[hi - 1];
    let (b, to) = &keys[hi];
    let t = (time - a) / (b - a);
    let i = (column as usize).min(N - 2);
    let blend = column - i as f32;
    let sample = |j: usize| {
        let (s0, a0) = from[j];
        let (s1, a1) = to[j];
        (
            s0 as f32 + (s1 as f32 - s0 as f32) * t,
            a0 as f32 + (a1 as f32 - a0 as f32) * t,
        )
    };
    let (s0, a0) = sample(i);
    let (s1, a1) = sample(i + 1);
    Pose::zoom(
        (s0 + (s1 - s0) * blend) / scale_unit,
        (a0 + (a1 - a0) * blend) / 100.,
    )
}

// The 950 projection shows an expanding wave travelling down the rows.
// The reverse wave starts at the bottom, with a much longer settling tail.
pub fn tile_wave(elapsed: f32, vertical_fraction: f32, returning: bool, selected: bool) -> Pose {
    if returning {
        start_return(elapsed, vertical_fraction)
    } else {
        start_exit(elapsed, vertical_fraction.clamp(0., 1.), selected)
    }
}
pub fn app_entry(elapsed: f32) -> Pose {
    // 450 px surface: left margin 28, 17, 10, 6, 5 at 67,117,183,233,283 ms.
    let t = elapsed.max(0.);
    Pose::zoom(
        1. - 0.27 * (-t / 90.).exp(),
        1. - (1. - (t / 160.).clamp(0., 1.)).powi(2),
    )
}
pub fn app_exit(elapsed: f32) -> Pose {
    let p = (elapsed / 59.).clamp(0., 1.);
    Pose::zoom(1. + 0.5 * p * p, 1. - p)
}
/// Coast background, measured on the light Start screen at 450 × 800.
/// Offsets 73, 209, 540 move the wallpaper by 21, 62 and 160 pixels.
/// The folder press at 283.0 s changes the registration before the grid lifts.
pub fn coast_travel(offset: f32, limit: f32, available: f32) -> f32 {
    // The projected 74 px grid lands at 538.5 px of travel. Preserve
    // the measured slope through the last free sample at 529, then meet
    // the 160 px stop without a jump as the overscroll begins.
    let travel = offset.clamp(0., limit.max(0.));
    let end = 538.5 * 0.8;
    let tail = ((travel - 529. * 0.8) / (end - 529. * 0.8)).clamp(0., 1.);
    (travel * 0.296 + tail * (128. - end * 0.296)).min(available.max(0.))
}
/// Coast uses three different crops at the same Start offset. Units are
/// 360-wide phone coordinates. Folder lift contributes no additional drift.
pub fn coast_offset(
    offset: f32,
    limit: f32,
    folder_pressed: bool,
    folder_open: Option<super::folder::Frame>,
) -> f32 {
    let cap = if let Some(frame) = folder_open {
        frame.coast_cap()
    } else if folder_pressed {
        80.
    } else {
        128.
    };
    coast_travel(offset, limit, cap)
}
pub fn wallpaper(offset: f32, limit: f32, available: f32) -> f32 {
    (offset.clamp(0., limit.max(0.)) / 3.).min(available.max(0.))
}
/// The full-screen picture moves behind the tile gutters and the status
/// strip. The classic picture is sampled only through individual tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Background {
    Tiles,
    Accent,
    FullScreen,
}
/// Islands is a single plane, independent of the tile transforms. The
/// source travels 130.4 capture pixels beyond the viewport. Matching the
/// green channel in both vertical gutters puts the texture about 0.3 px
/// ahead of the snapped grid's one-third slope during the drag. Ease in
/// the registration over the first 18 px instead of jumping on contact.
pub fn picture_travel(offset: f32, limit: f32) -> f32 {
    let scroll = offset.clamp(0., limit.max(0.));
    let registration = 0.24 * (scroll / 14.4).min(1.) + scroll * 0.00025;
    (scroll / 3. + registration).min(PICTURE_SPILL)
}
const PICTURE_SPILL: f32 = 104.32;
pub const PICTURE_TINT: crate::Color = crate::Color(60, 96, 253, 102);
impl<A> super::Phone<A> {
    pub fn start_picture(
        &mut self,
        frame: crate::Rect,
        image: crate::Image,
        offset: f32,
        limit: f32,
        opacity: f32,
    ) {
        self.start_picture_clipped(frame, frame, image, offset, limit, opacity);
    }
    /// Preserve the image projection while the navigation strip uncovers
    /// part of its overscan.
    pub fn start_picture_clipped(
        &mut self,
        frame: crate::Rect,
        clip: crate::Rect,
        image: crate::Image,
        offset: f32,
        limit: f32,
        opacity: f32,
    ) {
        let height = (frame.height + PICTURE_SPILL)
            .max(frame.width * image.height() as f32 / image.width() as f32);
        let travel = picture_travel(offset, limit);
        self.commands.push(crate::DrawCommand::PushClip(clip));
        self.fill(clip, super::BLACK);
        self.begin_pose(frame, Pose::fade(opacity));
        self.image(
            super::rect(frame.x, frame.y - travel, frame.width, height),
            image,
        );
        self.end_pose();
        self.commands.push(crate::DrawCommand::PopClip);
    }
}
/// Start appears over the fading picture at 37.6 s in multiple_recording.
/// Each interval in this recording spans four 60 Hz render frames.
pub fn picture_entry(ms: f32) -> f32 {
    const KEYS: [f32; 13] = [
        0., 0., 0., 0.05, 0.42, 0.49, 0.71, 0.77, 0.89, 0.96, 0.98, 0.99, 1.,
    ];
    let f = (ms * 0.015).clamp(0., 12.);
    let i = (f as usize).min(11);
    KEYS[i] + (KEYS[i + 1] - KEYS[i]) * (f - i as f32)
}
/// Islands return from Settings, 37.6–38.933 s at 15 fps. The
/// bottom strip briefly exposes part of the next row. Both small Office
/// rows have distinct scales and opacities before the Calendar arrives.
/// The top row continues to expand for five samples after the lower
/// rows are visually settled.
pub const PICTURE_RETURN_MS: f32 = 20000. / 15.;
pub fn picture_return(ms: f32, row: f32) -> Pose {
    const H: (u16, u8) = (780, 0);
    const END: (u16, u8) = (1000, 100);
    // Calendar, Weather, Word, PowerPoint, Camera, Money, next row.
    // Time is in 60 Hz ticks, scale in thousandths and opacity in percent.
    const KEYS: &[(f32, [(u16, u8); 7])] = &[
        (8., [H; 7]),
        (12., [H, H, H, H, H, (817, 20), (840, 43)]),
        (
            16.,
            [H, H, (847, 28), (875, 41), (899, 63), (931, 79), (948, 94)],
        ),
        (
            20.,
            [
                H,
                (804, 15),
                (875, 41),
                (896, 55),
                (915, 72),
                (942, 90),
                (954, 100),
            ],
        ),
        (
            24.,
            [
                (867, 38),
                (895, 54),
                (929, 77),
                (943, 84),
                (951, 93),
                (965, 100),
                (973, 100),
            ],
        ),
        (
            28.,
            [
                (891, 52),
                (912, 68),
                (940, 86),
                (951, 92),
                (958, 99),
                (970, 100),
                (978, 100),
            ],
        ),
        (
            32.,
            [
                (924, 74),
                (939, 86),
                (956, 99),
                (965, 100),
                (970, 100),
                (978, 100),
                (987, 100),
            ],
        ),
        (
            36.,
            [
                (947, 93),
                (955, 99),
                (968, 100),
                (973, 100),
                (978, 100),
                (985, 100),
                (992, 100),
            ],
        ),
        (
            40.,
            [
                (955, 97),
                (962, 100),
                (974, 100),
                (975, 100),
                (982, 100),
                (987, 100),
                (995, 100),
            ],
        ),
        (
            44.,
            [
                (980, 100),
                (984, 100),
                (988, 100),
                (994, 100),
                (992, 100),
                (995, 100),
                END,
            ],
        ),
        (
            48.,
            [
                (983, 100),
                (988, 100),
                (991, 100),
                (994, 100),
                (995, 100),
                (996, 100),
                END,
            ],
        ),
        (
            52.,
            [
                (986, 100),
                (989, 100),
                (992, 100),
                (994, 100),
                (995, 100),
                (998, 100),
                END,
            ],
        ),
        (
            56.,
            [
                (987, 100),
                (990, 100),
                (993, 100),
                (994, 100),
                (995, 100),
                (998, 100),
                END,
            ],
        ),
        (
            60.,
            [
                (990, 100),
                (995, 100),
                (994, 100),
                (995, 100),
                (997, 100),
                END,
                END,
            ],
        ),
        (
            68.,
            [
                (995, 100),
                (996, 100),
                (997, 100),
                (998, 100),
                (999, 100),
                END,
                END,
            ],
        ),
        (80., [END; 7]),
    ];
    let depth = ((row * 566. - 1.8) / 118.4).clamp(0., 5.);
    let column = if depth < 1. {
        depth.powi(3)
    } else {
        depth + (depth - 2.).clamp(0., 1.)
    };
    let mut pose = sample_columns(KEYS, ms, column, 1000.);
    pose.x = 4. * (1. - pose.scale);
    pose
}
/// Separate upper and lower stops measured at 43.20 and 41.27 seconds.
fn picture_rebound(ms: f64, upper: bool) -> f32 {
    let keys = if upper {
        [50., 46., 28., 22., 12., 10., 4., 2., 0.]
    } else {
        [26., 24., 16., 10., 8., 6., 4., 2., 0.]
    };
    let f = (ms * 0.015).clamp(0., 8.) as f32;
    let i = (f as usize).min(7);
    (keys[i] + (keys[i + 1] - keys[i]) * (f - i as f32)) / keys[0]
}
/// Start-scroll.mp4, 30 Hz, frames 23–31. The lower edge holds for
/// one interval at about 11 physical pixels past the stop. Only the
/// foreground rebounds. The wallpaper follows the clamped offset.
pub const EDGE_TRAVEL: f32 = 8.8;
pub const REBOUND_MS: f64 = 8000. / 30.;
pub fn edge_rebound(ms: f64) -> f32 {
    const DISTANCE: [f32; 9] = [11., 11., 5., 3., 1., 1., 1., 1., 0.];
    let f = (ms * 0.03).clamp(0., 8.) as f32;
    let i = (f as usize).min(7);
    (DISTANCE[i] + (DISTANCE[i + 1] - DISTANCE[i]) * (f - i as f32)) / DISTANCE[0]
}
// Coast, multiple_recording.mp4 at 269.6, 272.2 and 273.933 s.
// Only the foreground travels past the boundary. The two upper pulls
// differ in both distance and shape. Blend for intermediate releases.
fn coast_rebound(ms: f64, distance: f32) -> f32 {
    fn sample(ms: f64, path: &[f32]) -> f32 {
        let f = (ms * 0.015).clamp(0., (path.len() - 1) as f64) as f32;
        let i = (f as usize).min(path.len() - 2);
        (path[i] + (path[i + 1] - path[i]) * (f - i as f32)) / path[0]
    }
    let fraction = if distance > 0. {
        sample(
            ms,
            &[41., 34., 29., 25., 17., 12., 9., 6., 5., 3., 1., 1., 0.],
        )
    } else {
        let short = sample(ms, &[26., 23., 16., 9., 8., 6., 4., 2., 0.]);
        let long = sample(ms, &[43., 40., 28., 20., 11., 8., 6., 2., 0.]);
        let weight = ((-distance * 1.25 - 26.) / 17.).clamp(0., 1.);
        short + (long - short) * weight
    };
    distance * fraction
}
#[derive(Default, Clone, Copy)]
enum Rebound {
    #[default]
    Standard,
    Picture,
    Coast,
}
#[derive(Default)]
pub struct Kinetic {
    velocity: f32,
    last: f64,
    last_y: f32,
    pub elastic: f32,
    grabbed: f32,
    dragging: bool,
    rebound: Rebound,
    release: Option<(f64, f32)>,
}
impl Kinetic {
    pub fn stop(&mut self) {
        *self = Self::default();
    }
    pub fn down(&mut self, now: f64, y: f32) {
        // A new contact can arrive between renders, even on the last
        // rebound interval. Grab the position at the touch timestamp.
        self.sample_release(now);
        self.rebound = Rebound::Standard;
        self.velocity = 0.;
        self.release = None;
        self.dragging = false;
        self.grabbed = self.elastic;
        self.last = now;
        self.last_y = y;
    }
    pub fn down_on_start(&mut self, now: f64, y: f32, background: Background) {
        self.down(now, y);
        if background == Background::FullScreen {
            self.rebound = Rebound::Picture;
        }
    }
    pub fn down_on_coast(&mut self, now: f64, y: f32) {
        self.down(now, y);
        self.rebound = Rebound::Coast;
    }
    fn resisted(&self, travel: f32) -> f32 {
        match self.rebound {
            Rebound::Picture => travel.clamp(-40., 20.8),
            Rebound::Coast => travel.clamp(-43. / 1.25, 41. / 1.25),
            Rebound::Standard => travel.clamp(-EDGE_TRAVEL, EDGE_TRAVEL),
        }
    }
    fn duration(&self) -> f64 {
        match self.rebound {
            Rebound::Standard => REBOUND_MS,
            Rebound::Coast if self.release.is_some_and(|(_, d)| d > 0.) => 12000. / 15.,
            _ => 2. * REBOUND_MS,
        }
    }
    pub fn drag(&mut self, now: f64, y: f32, raw: f32, limit: f32) -> f32 {
        let dt = (now - self.last) as f32;
        if dt > 0. {
            self.velocity = ((self.last_y - y) / dt).clamp(-4., 4.);
            self.last = now;
            self.last_y = y;
        }
        self.dragging = true;
        let raw = raw + self.grabbed * 4.;
        let offset = raw.clamp(0., limit);
        self.elastic = self.resisted((raw - offset) * 0.25);
        offset
    }
    pub fn dragging(&self) -> bool {
        self.dragging
    }
    /// A cancelled touch has no fling velocity. Let any displaced
    /// foreground settle the same way it would after a deliberate release.
    pub fn cancel(&mut self, now: f64, reduced: bool) {
        self.velocity = 0.;
        self.up(now, reduced);
    }
    pub fn up(&mut self, now: f64, reduced: bool) {
        self.dragging = false;
        if reduced {
            self.stop();
            return;
        }
        if now - self.last > 90. || self.elastic != 0. {
            self.velocity = 0.;
        }
        self.last = now;
        self.grabbed = 0.;
        self.release = (self.elastic != 0.).then_some((now, self.elastic));
    }
    pub fn active(&self, now: f64) -> bool {
        self.velocity != 0.
            || self
                .release
                .is_some_and(|(start, _)| now - start < self.duration())
    }
    pub fn advance(&mut self, now: f64, offset: f32, limit: f32) -> f32 {
        const TAU: f32 = 185.;
        const STOP: f32 = 0.015;
        let dt = (now - self.last) as f32;
        let start = self.last;
        self.last = now;
        let mut value = offset;
        if self.velocity != 0. && dt > 0. {
            // Integrate the exponential to the actual edge crossing or
            // velocity cutoff, even if a delayed frame skipped that event.
            let v = self.velocity;
            let end = v.signum() * (v.abs() * (-dt / TAU).exp()).max(STOP).min(v.abs());
            let raw = offset + (v - end) * TAU;
            value = raw.clamp(0., limit);
            if value != raw {
                let impact = v - (value - offset) / TAU;
                let hit = start + f64::from(TAU * (v / impact).ln());
                self.release = Some((hit, self.resisted(impact * 9.)));
                self.velocity = 0.;
            } else {
                self.velocity = if end.abs() <= STOP { 0. } else { end };
            }
        }
        self.sample_release(now);
        value
    }
    fn sample_release(&mut self, now: f64) {
        if let Some((at, distance)) = self.release {
            self.elastic = match self.rebound {
                Rebound::Coast => coast_rebound(now - at, distance),
                Rebound::Picture => distance * picture_rebound(now - at, distance < 0.),
                Rebound::Standard => distance * edge_rebound(now - at),
            };
            if now - at >= self.duration() {
                self.release = None;
            }
        }
    }
}

/// Earlier Metro shell choreography from foundations/motion.md. The phone
/// profile uses tile_wave instead, never both transforms on the same tile.
pub const TURN_END: f32 = 320.;
/// The chosen tile starts turning as the destination begins to fade in.
pub fn turn_destination(ms: f32) -> Pose {
    Pose::fade(IN.sample((ms - EXIT) / (TURN_END - EXIT)))
}

pub fn turn_progress(ms: f32, distance: usize, chosen: bool) -> f32 {
    let delay = if chosen {
        EXIT
    } else {
        distance.min(3) as f32 * STAGGER
    };
    OUT.sample((ms - delay) / EXIT)
}
fn turn_projection(r: Rect, t: f32) -> crate::projective::ProjectiveTransform {
    let pivot = [r.x as f64, (r.y + r.height * 0.5) as f64];
    crate::projective::ProjectiveTransform::camera_view(
        pivot,
        [0.; 2],
        [1.; 2],
        [0., -70. * t as f64, 0.],
        900.,
    )
    .unwrap()
}

/// Bounding box of a target when Back reverses an in-flight turn.
/// A fully transparent layer must never keep a focusable button.
pub fn turn_bounds(tile: Rect, local: Rect, amount: f32) -> Option<Rect> {
    if amount >= 1. {
        return None;
    }
    if amount <= 0. {
        return Some(local);
    }
    let [x, y, w, h] = turn_projection(tile, amount).map_rect([
        local.x as f64,
        local.y as f64,
        local.width as f64,
        local.height as f64,
    ])?;
    Some(super::rect(x as f32, y as f32, w as f32, h as f32))
}

impl<A> Phone<A> {
    /// Rotate about the leading edge. End with end_pose.
    pub fn begin_turn(&mut self, r: Rect, amount: f32) {
        let t = amount.clamp(0., 1.);
        if t == 0. || t == 1. {
            self.begin_pose(r, Pose::fade(1. - t));
            return;
        }
        let matrix = turn_projection(r, t)
            .coefficients()
            .map(|row| row.map(|v| v as f32));
        self.commands.push(D::PushProjective { matrix });
        self.commands.push(D::PushLayer {
            bounds: r,
            alpha: 1. - t,
        });
    }
}

/// Live tile clock counts only the time the tile was on screen and idle.
/// Each summary has eight full seconds of dwell before the next 420 ms slide.
#[derive(Default)]
pub struct LiveTile {
    elapsed: f64,
    running_since: Option<f64>,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct LiveFrame {
    pub slide: f32,
    pub moving: bool,
    pub wake_after: Option<f64>,
}
impl LiveTile {
    const DWELL: f64 = 8000.;
    const PERIOD: f64 = 8420.;
    /// On resize finish only the current scroll, retaining an idle face's
    /// remaining dwell time and the order of the next slide.
    pub fn finish_slide(&mut self, now: f64) {
        self.sample(now, false);
        let phase = self.elapsed.rem_euclid(Self::PERIOD);
        if phase >= Self::DWELL {
            self.elapsed += Self::PERIOD - phase;
        }
    }
    pub fn sample(&mut self, now: f64, running: bool) -> LiveFrame {
        if let Some(t) = self.running_since {
            self.elapsed += (now - t).max(0.);
        }
        self.running_since = running.then_some(now);
        let phase = self.elapsed.rem_euclid(Self::PERIOD);
        let moving = phase >= Self::DWELL;
        let k = MOVE.sample(((phase - Self::DWELL) / (Self::PERIOD - Self::DWELL)) as f32);
        let slide = if self.elapsed.rem_euclid(2. * Self::PERIOD) < Self::PERIOD {
            k
        } else {
            1. - k
        };
        LiveFrame {
            slide,
            moving: running && moving,
            wake_after: (running && !moving).then_some(Self::DWELL - phase),
        }
    }
}

/// The app list uses a continuous delay down the rows.
pub fn list_return(age: f32, row: f32) -> Pose {
    let t = (age - 169. - (1. - row) * 119.).max(0.);
    Pose::zoom(
        1. - 0.21 * (-t / 97.).exp(),
        1. - (1. - (t / 242.).clamp(0., 1.)).powi(3),
    )
}

/// All apps departures sampled at 30 Hz from alarms-clock and settings-opening.
/// Both positions are row tops divided by viewport height. Interpolate between
/// the two observed release positions for taps elsewhere in the list.
pub struct ListExit {
    frame: f32,
    depth: f32,
}

impl ListExit {
    pub fn new(age: f32, selection: f32) -> Self {
        Self {
            frame: (age / (1000. / 30.)).clamp(0., 11.),
            depth: ((selection * 800. - 150.) / 385.).clamp(0., 1.),
        }
    }

    fn blend(&self, high: f32, low: f32) -> f32 {
        high + self.depth * (low - high)
    }

    fn sample(&self, start: usize, values: &[f32]) -> f32 {
        let t = (self.frame - start as f32).clamp(0., (values.len() - 1) as f32);
        let i = (t as usize).min(values.len() - 2);
        values[i] + (values[i + 1] - values[i]) * (t - i as f32)
    }

    pub fn search(&self) -> Pose {
        Pose::fade(self.blend(
            self.sample(4, &[1., 0.71, 0.62, 0.51, 0.]),
            self.sample(5, &[1., 0.74, 0.56, 0.24, 0.]),
        ))
    }

    /// The upper Alarms row remains compressed through frame 21 (release
    /// at 19). Settings retains 1.48 of 2.23 px through frame 24.
    pub fn press_remaining(&self) -> f32 {
        self.blend(self.sample(2, &[1., 0.]), self.sample(6, &[0.665, 0.]))
    }

    pub fn row(&self, row: f32, selected: bool) -> Pose {
        if selected {
            return Pose::zoom(
                self.blend(
                    self.sample(3, &[1., 1.008, 1.096, 1.144, 1.20]),
                    self.sample(7, &[1., 1.045, 1.20]),
                ),
                self.blend(
                    self.sample(4, &[1., 0.59, 0.28, 0.]),
                    self.sample(7, &[1., 0.98, 0.10, 0.10, 0.]),
                ),
            );
        }
        // The last rows disappear together even when their stagger hasn't
        // finished. The search box and selected row outlast this cutoff.
        let y = row.clamp(0., 1.);
        let delay = self.blend(0.1 + 3.1 * y, 0.6 + 5. * y);
        let t = (self.frame - delay).max(0.);
        let scale = 1. + (0.0075 * t * t).min(0.33);
        // Alarms frames 23–27. The tail lasts longer near the lower edge.
        let middle = self.sample(4, &[1., 0.13, 0.]);
        let lower = self.sample(4, &[1., 0.58, 0.27, 0.]);
        let bottom = self.sample(5, &[1., 0.81, 0.56, 0.]);
        let high = if y < 0.4 {
            ((5.15 + 5. * (y - 0.4) - self.frame) / 1.15).clamp(0., 1.)
        } else if y < 0.54 {
            middle + (lower - middle) * (y - 0.4) / 0.14
        } else {
            lower + (bottom - lower) * ((y - 0.54) / 0.285).min(1.)
        };
        let low = ((5.18 + 3.94 * y - self.frame) / 1.55)
            .clamp(0., 1.)
            .min((8. - self.frame).clamp(0., 1.));
        Pose::zoom(scale, self.blend(high, low))
    }
}

/// Single-row convenience for callers without a shared selection position.
pub fn list_exit(age: f32, row: f32, selected: bool) -> Pose {
    ListExit::new(age, row).row(row, selected)
}

/// Sample a horizontal page gesture relative to the visible position at contact.
#[derive(Default)]
pub struct Pan {
    claimed: bool,
    presented: f32,
    origin: f32,
    start: f32,
    last: f32,
    time: f64,
    velocity: f32,
}
impl Pan {
    pub fn begin(&mut self, now: f64, x: f32, origin: f32) {
        *self = Self {
            claimed: origin != 0.,
            presented: origin,
            origin,
            start: x,
            last: x,
            time: now,
            velocity: 0.,
        };
    }
    /// Once the horizontal axis wins, crossing the starting point or
    /// moving vertically cannot hand the gesture to the page scroller.
    pub fn claimed(&self) -> bool {
        self.claimed
    }
    pub fn sample(&mut self, now: f64, x: f32) -> f32 {
        self.claimed = true;
        if x != self.last {
            let dt = (now - self.time).max(1.) as f32;
            self.velocity = (x - self.last) / dt;
            self.last = x;
            self.time = now;
        }
        self.origin + x - self.start
    }
    /// Clamp a two-page shell to its outer edges on both move and up.
    pub fn shell_shift(&mut self, now: f64, x: f32, width: f32, on_start: bool) -> f32 {
        let d = self.sample(now, x);
        if on_start {
            d.clamp(-width, 0.)
        } else {
            d.clamp(0., width)
        }
    }
    /// Record the displacement that reached the display, not intermediate
    /// input samples that were batched between refreshes.
    pub fn present(&mut self, shift: f32) {
        self.presented = shift;
    }
    /// Decide the destination using the final pointer sample. Interpolate
    /// from the last visible pose even for a flick with no move frames.
    pub fn release_shell(&mut self, now: f64, x: f32, width: f32, on_start: bool) -> (f32, bool) {
        let travel = self.shell_shift(now, x, width, on_start);
        (self.presented, self.commits(now, travel, width))
    }
    pub fn commits(&self, now: f64, shift: f32, width: f32) -> bool {
        if now - self.time < 100.
            && self.velocity.abs() > 0.6
            && (self.last - self.start).abs() > 12.
        {
            self.velocity * shift > 0.
        } else {
            shift.abs() >= width * 0.25
        }
    }
}

/// Lumia 950 USB projection, multiple_recording.mp4, 95.4 and 99.87 s.
/// Back reveals the previous list just above its resting position. Detail
/// pages enter from below (97.4 and 100.35 s). Interpolate 15 Hz samples
/// on the display clock, keeping the system bars stationary.
pub const SETTINGS_PAGE_MS: f32 = 4000. / 15.;
pub fn settings_page(age: f32, back: bool) -> (Pose, Pose) {
    let fading = Pose::fade((1. - age * 0.015).clamp(0., 1.));
    let incoming = if back {
        settings_keyframes(age, [-14., -11., -5., -3., 0.], [0., 0.29, 0.66, 0.79, 1.])
    } else {
        settings_keyframes(age, [12., 8., 6., 4., 0.], [0., 0.63, 0.73, 0.84, 1.])
    };
    (fading, incoming)
}

fn settings_keyframes(age: f32, y: [f32; 5], alpha: [f32; 5]) -> Pose {
    let f = (age * 0.015).clamp(0., 4.);
    let i = (f as usize).min(3);
    let sample = |values: [f32; 5]| values[i] + (values[i + 1] - values[i]) * (f - i as f32);
    Pose {
        y: sample(y),
        ..Pose::fade(sample(alpha))
    }
}

/// Settings → Display in multiple_recording.mp4 at 123.13 s. The heading
/// rises first, with controls appearing between samples three and four.
pub fn settings_entry(age: f32) -> (Pose, f32) {
    let (_, header) = settings_page(age, false);
    (header, IN.sample((age - 202.) / 64.))
}

/// Windows button from Explorer, multiple_recording.mp4 at 296.6 s.
/// The pane expands with the application before the shell is exposed.
pub fn explorer_exit(ms: f32) -> Pose {
    let f = (ms * 0.015).clamp(0., 3.);
    let (a, b, t) = if f < 1. {
        ((1., 1.), (1.19, 1.), f)
    } else if f < 2. {
        ((1.19, 1.), (1.52, 0.42), f - 1.)
    } else {
        ((1.52, 0.42), (1.85, 0.), f - 2.)
    };
    Pose::zoom(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}
/// The bottom rows appear after six blank frames, then the foreground
/// wallpaper settles with each individual row. Units are 60 Hz ticks.
pub fn explorer_return(ms: f32, row: f32) -> Pose {
    const H: (u16, u8) = (780, 0);
    const E: (u16, u8) = (1000, 100);
    const KEYS: &[(f32, Sample)] = &[
        (32., [H; 5]),
        (36., [H, H, (850, 20), (916, 57), (927, 76)]),
        (40., [H, (802, 12), (886, 33), (937, 76), (941, 89)]),
        (
            44.,
            [(893, 50), (920, 57), (950, 81), (962, 99), (971, 100)],
        ),
        (
            48.,
            [(927, 73), (943, 82), (961, 94), (973, 100), (976, 100)],
        ),
        (
            52.,
            [(943, 86), (957, 93), (972, 99), (981, 100), (983, 100)],
        ),
        (
            56.,
            [(960, 99), (971, 100), (979, 100), (986, 100), (990, 100)],
        ),
        (
            60.,
            [(976, 100), (981, 100), (988, 100), (991, 100), (995, 100)],
        ),
        (68., [(990, 100), (992, 100), (996, 100), (998, 100), E]),
        (84., [E; 5]),
    ];
    sample_rows(KEYS, ms, row)
}

/// A single backing surface for the two shell pages. The exposed fraction
/// comes from presentation coordinates, including a reversed or cancelled
/// swipe. Unlike the tile grid it has no horizontal travel. The list
/// scrim is a contrast choice, not a measured Lumia alpha.
#[derive(Clone, Copy, Debug)]
pub struct ShellBackdrop {
    pub coverage: f32,
    pub light: bool,
}
impl ShellBackdrop {
    pub fn at(start_x: f32, width: f32, light: bool) -> Self {
        Self {
            coverage: (-start_x / width.max(1.)).clamp(0., 1.),
            light,
        }
    }
    pub fn wash(self) -> crate::Color {
        let strength = self.coverage * self.coverage * (3. - 2. * self.coverage);
        if self.light {
            crate::Color(247, 251, 247, 255).opacity(0.82 * strength)
        } else {
            super::BLACK.opacity(0.72 * strength)
        }
    }
}

/// Elapsed time since releasing the Phone tile. Frame 38 is release in
/// phone-opening.mp4. Interpolate the distinct projections, skipping USB
/// duplicates. The horizontal origin is the dialer's center, 4 units right
/// of the viewport center. A small vertical correction aligns its grip.
pub fn phone_entry(ms: f32) -> Pose {
    let frame = ms * 0.06;
    let keys = [
        (22., 0.70, 0., 4.),
        (23., 0.72, 0.153, 3.5),
        (27., 0.898, 0.67, 0.6),
        (30., 0.947, 0.96, 0.1),
        (34., 0.978, 1., 0.),
        (37., 0.9947, 1., -0.08),
        (40., 0.9991, 1., 0.10),
        (42., 1., 1., 0.),
    ];
    for pair in keys.windows(2) {
        let [(a, s, o, y), (b, t, p, z)] = [pair[0], pair[1]];
        if frame <= b {
            let k = ((frame - a) / (b - a)).clamp(0., 1.);
            let scale = s + (t - s) * k;
            return Pose {
                x: 4. * (1. - scale),
                y: y + (z - y) * k,
                scale,
                alpha: o + (p - o) * k,
            };
        }
    }
    Pose::default()
}

/// The return clip starts mid-zoom. Its digit pitch grows from 106 to
/// 126 px versus the resting 80 px. The first interval is inferred.
pub fn phone_exit(ms: f32) -> Pose {
    let f = (ms * 0.06).clamp(0., 4.);
    let (scale, alpha) = if f < 1. {
        (1. + 0.325 * f, 1. - 0.13 * f)
    } else if f < 2. {
        (1.325 + 0.25 * (f - 1.), 0.87 - 0.41 * (f - 1.))
    } else {
        (1.575 + 0.12 * (f - 2.), 0.46 * (4. - f) / 2.)
    };
    Pose {
        x: 4. * (1. - scale),
        y: -10. * (scale - 1.),
        scale,
        alpha,
    }
}

/// 30 Hz app-list captures. Time is relative to release at frame 18
/// (Settings) or 19 (Alarms). Scale about the projected app center,
/// interpolating between distinct frames instead of holding USB duplicates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListLaunch {
    Settings,
    Alarms,
}
impl ListLaunch {
    pub fn pose(self, ms: f32) -> Pose {
        // Frame, left margin in the 450 px projection, peak intensity, y adjustment.
        let samples: &[(f32, f32, f32, f32)] = match self {
            Self::Settings => &[
                (26., 55., 0., 5.),
                (27., 28., 96., 4.),
                (28., 15., 208., 4.5),
                (30., 10., 242., 2.),
                (31., 7., 255., 1.),
                (32., 6., 255., 1.),
                (34., 5., 255., 0.6),
                (37., 5., 255., 0.),
            ],
            Self::Alarms => &[
                (12., 69., 0., 2.),
                (13., 55., 73., 2.),
                (14., 23.4, 197., 0.),
                (16., 14.4, 255., -1.),
                (18., 9.2, 255., -1.6),
                (19., 6., 255., -0.5),
                (21., 5., 255., 0.),
            ],
        };
        let f = ms * 0.03;
        for pair in samples.windows(2) {
            let (a, x, peak, y) = pair[0];
            let (b, z, next, v) = pair[1];
            if f <= b {
                let t = ((f - a) / (b - a)).clamp(0., 1.);
                let scale = (230. - x - (z - x) * t) / 225.;
                return Pose {
                    x: 4. * (1. - scale),
                    y: (y + (v - y) * t) * 0.8,
                    scale,
                    alpha: (peak + (next - peak) * t) / 255.,
                };
            }
        }
        Pose::default()
    }
}

/// The idle Settings prompt gains its accent at frame 54, before editing.
/// Times are relative to the list release at frame 18. The first six
/// blink edges are visible in settings-opening.mp4 at 30 Hz.
pub fn settings_prompt(ms: f64) -> (bool, bool, f64) {
    let frame = (ms * 0.03 * 1000.).round() / 1000. + 18.;
    let delay = |edge: f64| (edge - frame) * 1000. / 30.;
    if frame < 54. {
        return (false, false, delay(54.));
    }
    if frame < 64. {
        return (true, true, delay(frame.floor() + 1.));
    }
    for (i, edge) in [101., 116., 131., 145., 161., 176.].into_iter().enumerate() {
        if frame < edge {
            return (true, i % 2 == 0, delay(edge));
        }
    }
    let phase = (frame - 176.).rem_euclid(30.);
    (
        true,
        phase < 15.,
        (15. - phase.rem_euclid(15.)) * 1000. / 30.,
    )
}

/// The right edge of the caret settles over ten frames. Sample the
/// coverage of column 36 on the 450 px projection while the field lights.
pub fn settings_caret(field: Rect, ms: f64) -> Rect {
    let frame = ((ms - 1200.) * 0.03).clamp(0., 10.) as f32;
    let edge = [
        0.80, 0.68, 0.51, 0.36, 0.26, 0.17, 0.13, 0.09, 0.09, 0.05, 0.03,
    ];
    let i = (frame as usize).min(9);
    let extra = edge[i] + (edge[i + 1] - edge[i]) * (frame - i as f32);
    let rise = (frame / 4.).min(1.);
    super::rect(
        field.x + 11.,
        field.y + 4.4 - 0.8 * rise,
        (1. + extra) * 0.8,
        20.,
    )
}
