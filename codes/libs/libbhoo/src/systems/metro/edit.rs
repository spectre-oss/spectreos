//! Six-column Start editor. Keep empty cells when shrinking or moving tiles.
use super::{Grid, Rect, Span, rect};
pub type Cell = [usize; 2];

/// Pause between rows before making room (Lumia 950, 252–254 s).
pub const INSERT_HOLD_MS: f64 = 600.;
// Fitted to the upper row's displacement in frames 114–125 and 132–143
// relative to 245 s. Opening and returning have different acceleration.
pub const INSERT_MS: f32 = 11_000. / 15.;
pub const OPEN_STRIP: crate::timing::Easing =
    crate::timing::Easing::Cubic([0.35, 0.722, 0., 0.859]);
/// After an edge pan the tile slows at 252.4 s and the seam starts
/// opening about three samples later. Contact timing is inferred.
pub const AFTER_PAN_HOLD_MS: f64 = 200.;
/// Allow the small adjustment visible at 253.0–253.2 s without losing
/// the insertion slot. A larger movement resumes normal dragging.
pub const STRIP_SLOP: f32 = 24.;
/// Coast through the carried People tile just before release at 253.8 s.
pub const CARRY_ALPHA: f32 = 0.86;
pub const DROP_MS: f32 = 13000. / 15.;

/// From 253.8 s the upper row travels 68 pixels while the tile moves
/// 34. Its handle is already fully visible on the first frame.
pub fn drop_progress(progress: f32, carried: bool) -> f32 {
    let t = progress * 13.;
    if carried {
        sample(
            t,
            &[
                0., 13., 17., 24., 26., 29., 30., 32., 32., 33., 33., 33.5, 34., 34.,
            ],
        ) / 34.
    } else {
        sample(
            t,
            &[
                0., 25., 34., 46., 50., 58., 60., 62., 64., 66., 66., 66., 66., 68.,
            ],
        ) / 68.
    }
}

impl Grid {
    /// Open a strip centered on the seam without cutting through another tile.
    /// The caller offsets the preview by half the strip until release.
    pub fn insert_strip(
        &self,
        spans: &[Span],
        cells: &[Cell],
        index: usize,
        center: [f32; 2],
    ) -> Option<(Vec<Cell>, f32)> {
        let pitch = (self.width + self.gap) / 6.;
        let seam = (center[1] + self.gap * 0.5) / pitch;
        if (seam - seam.round()).abs() > 0.28 || seam < 0.5 {
            return None;
        }
        let row = seam.round() as usize;
        let span = spans[index];
        let h = span.cells().1;
        let x = self.cell(center[0], center[1], span, row)[0];
        let mut next = cells.to_vec();
        next[index] = [x, row];
        if Self::valid(spans, &next) {
            return None;
        }
        for (i, c) in next.iter_mut().enumerate() {
            if i == index {
                continue;
            }
            if c[1] >= row {
                c[1] += h;
            } else if c[1] + spans[i].cells().1 > row {
                return None;
            }
        }
        Self::valid(spans, &next).then_some((next, pitch * h as f32 * 0.5))
    }

    /// Close only rows left entirely vacant by the removed footprint.
    pub fn close_strip(spans: &[Span], cells: &mut [Cell], row: usize, height: usize) {
        for y in (row..row + height).rev() {
            if !cells
                .iter()
                .zip(spans)
                .any(|(c, s)| c[1] <= y && c[1] + s.cells().1 > y)
            {
                for c in cells.iter_mut() {
                    if c[1] > y {
                        c[1] -= 1;
                    }
                }
            }
        }
    }

    pub fn cell(&self, x: f32, y: f32, span: Span, last_row: usize) -> Cell {
        let pitch = (self.width + self.gap) / 6.;
        let (w, h) = span.cells();
        [
            ((x / pitch - w as f32 / 2.).round() as usize).min(6 - w),
            ((y / pitch - h as f32 / 2.).round() as usize).min(last_row),
        ]
    }
    /// A growing wide tile opens a two-row band when its destination is
    /// occupied (Lumia 950, multiple_recording.mp4, 233 s).
    pub fn resized(spans: &[Span], cells: &[Cell], index: usize) -> Vec<Cell> {
        let mut next = cells.to_vec();
        let [x, y] = cells[index];
        next[index][0] = x.min(6 - spans[index].cells().0);
        // When the wide tile shrinks again, close the band only if the
        // lower row has space around the new square.
        if spans[index] == Span::Square
            && cells
                .iter()
                .enumerate()
                .any(|(i, c)| i != index && c[1] == y + 2)
        {
            let mut closed = next.clone();
            for c in &mut closed {
                if c[1] >= y + 2 {
                    c[1] -= 2
                }
            }
            if Self::valid(spans, &closed) {
                return closed;
            }
        }
        if Self::valid(spans, &next) {
            return next;
        }
        if spans[index] == Span::Wide {
            for (i, c) in next.iter_mut().enumerate() {
                if i != index && c[1] >= y {
                    c[1] += 2
                }
            }
            if Self::valid(spans, &next) {
                return next;
            }
        }
        Self::relocate(spans, cells, index, cells[index])
    }
    /// Reserve the drop footprint first. Preserve every unaffected tile and
    /// place displaced tiles in the nearest free cells, favoring the old slot.
    pub fn relocate(spans: &[Span], cells: &[Cell], index: usize, dest: Cell) -> Vec<Cell> {
        assert_eq!(spans.len(), cells.len());
        let mut out = cells.to_vec();
        let limit = spans.len() * 4;
        let mut occupied = vec![0u8; limit + 8];
        let mut conflicts = vec![];
        let mut take = |[x, y]: Cell, span: Span| {
            let (w, h) = span.cells();
            if x > 6 - w || y > limit {
                return false;
            }
            let mask = ((1 << w) - 1) << x;
            if occupied[y..y + h].iter().any(|row| row & mask != 0) {
                return false;
            }
            for row in &mut occupied[y..y + h] {
                *row |= mask
            }
            true
        };
        let [x, y] = dest;
        out[index] = [x.min(6 - spans[index].cells().0), y.min(limit)];
        take(out[index], spans[index]);
        for (i, &span) in spans.iter().enumerate() {
            if i != index && !take(cells[i], span) {
                conflicts.push(i)
            }
        }
        let [ox, oy] = cells[index];
        for i in conflicts {
            let span = spans[i];
            let mut candidates = (0..=limit)
                .flat_map(|y| (0..=6 - span.cells().0).map(move |x| [x, y]))
                .collect::<Vec<_>>();
            candidates.sort_by_key(|&[x, y]| {
                (
                    x.abs_diff(ox) + y.abs_diff(oy),
                    y.abs_diff(cells[i][1]),
                    x.abs_diff(cells[i][0]),
                )
            });
            let Some(slot) = candidates.into_iter().find(|&cell| take(cell, span)) else {
                // A fragmented layout of large tiles can exhaust contiguous space.
                return Self::pack_cells(spans.iter().copied());
            };
            out[i] = slot;
        }
        out
    }
    pub fn valid(spans: &[Span], cells: &[Cell]) -> bool {
        if cells.len() != spans.len() {
            return false;
        }
        let mut rows = vec![0u8; spans.len() * 4 + 4];
        for (&[x, y], s) in cells.iter().zip(spans) {
            let (w, h) = s.cells();
            if x > 6 - w || y > spans.len() * 4 {
                return false;
            }
            let mask = ((1 << w) - 1) << x;
            for row in &mut rows[y..y + h] {
                if *row & mask != 0 {
                    return false;
                }
                *row |= mask;
            }
        }
        true
    }
}

/// In the 450×800 recording, the 148 px pitch contracts to 133 px.
/// The selected tile retains its size. Other medium tiles settle at 119 px.
pub fn tile_bounds(r: Rect, origin: [f32; 2], progress: f32, selected: bool) -> Rect {
    let k = progress.clamp(0., 1.);
    let scale = if selected { 1. } else { 1. - 0.17 * k };
    let cx = r.x + r.width * 0.5;
    let cy = r.y + r.height * 0.5;
    let w = r.width * scale;
    let h = r.height * scale;
    rect(
        cx + (origin[0] - cx) * 0.1 * k - w * 0.5,
        cy + (origin[1] - cy) * 0.1 * k - h * 0.5,
        w,
        h,
    )
}

pub const CONTRACT: crate::timing::Easing = crate::timing::Easing::Cubic([0.15, 0.904, 0.9, 1.]);

/// Lumia 950, 257 s, frames 16–21. The tile shrinks around its center
/// independently of the rows below, which start to move at frame 40.
pub const UNPIN_HOLD: f64 = 1600.;
pub const CLOSE_MS: f32 = 10000. / 15.;
fn sample(frame: f32, values: &[f32]) -> f32 {
    let f = frame.clamp(0., (values.len() - 1) as f32);
    let i = f.floor() as usize;
    let next = (i + 1).min(values.len() - 1);
    values[i] + (values[next] - values[i]) * f.fract()
}
pub fn unpin(elapsed: f32) -> super::motion::Pose {
    let f = elapsed * 0.015;
    super::motion::Pose::zoom(
        sample(f, &[1., 0.73, 0.58, 0.54, 0.50, 0.48]),
        sample(f, &[1., 0.62, 0.26, 0.18, 0.09, 0.]),
    )
}
/// Displacement of the row immediately below the empty strip at 15 Hz.
pub fn close_progress(progress: f32) -> f32 {
    sample(
        progress * 10.,
        &[0., 29., 52., 69., 84., 109., 122., 128., 129., 130., 131.],
    ) / 131.
}
pub const SELECTION_MS: f64 = 6000. / 15.;

/// Money after People is removed, 260.333–260.733 s. The red channel
/// reaches its final value before the tile finishes growing from 118 to
/// 143 projection pixels. The handle follows the moving corner.
#[derive(Clone, Copy, Debug)]
pub struct Selection {
    pub expansion: f32,
    pub brightness: f32,
    pub handle: super::motion::Pose,
}
pub fn selection(elapsed: f32) -> Selection {
    let frame = elapsed * 0.015;
    Selection {
        expansion: sample(frame, &[0., 6., 14., 20., 22., 24., 25.]) / 25.,
        brightness: sample(frame, &[0., 41., 73., 97., 98.]) / 98.,
        handle: super::motion::Pose::zoom(
            sample(frame, &[0.7, 0.83, 0.93, 0.97, 0.98, 1.]),
            sample(frame, &[0., 0.78, 0.96, 1.]),
        ),
    }
}

/// Start editing has two independent timelines. The Weather fill settles
/// before the grid contracts (221 s). On exit, the tiles stop drifting,
/// brighten, and finish expanding over eight 15 Hz frames (267 s).
#[derive(Default, Clone, Copy, Debug)]
pub struct EditMotion {
    start: f64,
    editing: bool,
    from: f32,
    dim_from: f32,
    settled: bool,
}

impl EditMotion {
    pub fn set(&mut self, editing: bool, now: f64, reduced: bool) {
        if reduced {
            self.snap(editing);
        } else if self.editing != editing {
            *self = Self {
                start: now,
                editing,
                from: self.value(now),
                dim_from: self.dim(now),
                settled: false,
            };
        }
    }
    pub fn snap(&mut self, editing: bool) {
        *self = Self {
            editing,
            settled: true,
            ..Self::default()
        };
    }
    pub fn active(&self, now: f64) -> bool {
        !self.settled
            && (self.editing || self.from > 0. || self.dim_from > 0.)
            && now - self.start < if self.editing { 960. } else { 8000. / 15. }
    }
    pub fn value(&self, now: f64) -> f32 {
        if self.settled {
            return if self.editing { 1. } else { 0. };
        }
        let elapsed = (now - self.start) as f32;
        if self.editing {
            self.from + (1. - self.from) * CONTRACT.sample(elapsed / 960.)
        } else {
            // Left edge of the first column travels from 37 to 10 px.
            self.from * sample(elapsed * 0.015, &[27., 21., 13., 10., 6., 4., 2., 1., 0.]) / 27.
        }
    }
    pub fn dim(&self, now: f64) -> f32 {
        if self.settled {
            return if self.editing { 1. } else { 0. };
        }
        let f = (now - self.start) as f32 * 0.015;
        if self.editing {
            self.dim_from + (1. - self.dim_from) * sample(f, &[0., 0.58, 0.83, 0.92, 1.])
        } else {
            self.dim_from * sample(f, &[1., 0.67, 0.32, 0.22, 0.07, 0.04, 0.])
        }
    }
    pub fn seconds(&self, now: f64) -> f32 {
        ((now - self.start) / 1000.) as f32
    }
    pub fn drift(&self, now: f64) -> f32 {
        if self.editing && !self.settled {
            ((now - self.start - 800.) / 800.).clamp(0., 1.) as f32
        } else {
            0.
        }
    }
}

/// Unselected tiles in the first two bands of multiple_recording, 222–243 s.
/// Each triplet is time (ten 15 Hz frames) and displacement in 450 px
/// projection pixels relative to the contracted grid. The paths begin
/// twenty frames after edit mode starts. The return segments are inferred.
pub fn tile_drift(index: usize, seconds: f32) -> [f32; 2] {
    const PATHS: [&[(i8, i8, i8)]; 8] = [
        &[
            (0, -1, 3),
            (3, -2, 2),
            (4, -4, -2),
            (6, -4, -4),
            (7, -2, -2),
            (8, 1, 2),
            (9, 3, 3),
            (10, 3, 3),
            (12, 5, -1),
            (13, 5, -2),
            (16, 1, 1),
            (18, 0, 1),
            (19, -1, 3),
        ],
        &[
            (0, 0, 1),
            (2, -1, 1),
            (5, -2, 3),
            (10, -2, 3),
            (13, -3, 1),
            (16, -4, -3),
            (19, -5, -3),
            (22, -3, -3),
            (23, -3, -2),
            (25, 0, 1),
            (28, 2, 3),
            (31, 2, 3),
            (35, 0, 1),
        ],
        &[
            (0, 0, 2),
            (8, -2, 3),
            (13, -3, -2),
            (18, -2, -1),
            (19, -1, 1),
            (20, 1, 2),
            (22, 2, 3),
            (25, 2, 3),
            (29, 4, 0),
            (35, 0, 2),
        ],
        &[
            (0, -1, 2),
            (2, -3, 4),
            (4, -3, 5),
            (6, -4, 3),
            (7, -5, 1),
            (8, -6, -3),
            (10, -7, -5),
            (11, -6, -5),
            (13, -3, -1),
            (14, 1, 2),
            (16, 3, 5),
            (19, 4, 3),
            (20, 6, 1),
            (22, 7, -2),
            (25, 5, -1),
            (27, 1, 1),
            (31, -1, 2),
        ],
        &[
            (0, -1, 1),
            (5, -3, 3),
            (9, -3, 4),
            (15, -5, -1),
            (17, -5, -3),
            (21, -5, -3),
            (23, -4, -1),
            (27, 1, 3),
            (30, 1, 4),
            (34, -1, 1),
        ],
        &[
            (0, -1, 2),
            (1, -2, 2),
            (5, -2, 3),
            (9, -4, -2),
            (11, -4, -2),
            (15, 1, 3),
            (18, 2, 3),
            (20, 3, 0),
            (24, 3, 0),
            (26, 0, 1),
            (30, -1, 2),
        ],
        &[
            (0, -1, 1),
            (4, -3, 4),
            (6, -4, 2),
            (8, -5, -3),
            (10, -6, -5),
            (12, -5, -4),
            (14, 0, 1),
            (15, 2, 2),
            (16, 2, 3),
            (18, 3, 3),
            (20, 5, 0),
            (22, 5, -2),
            (25, 4, -2),
            (28, 0, 0),
            (31, -1, 1),
        ],
        &[
            (0, -1, 1),
            (2, -3, 2),
            (5, -3, 2),
            (8, -5, -3),
            (10, -4, -3),
            (13, 1, 2),
            (16, 2, 2),
            (18, 3, -1),
            (20, 3, -1),
            (22, 2, -1),
            (24, -1, 1),
            (26, -1, 1),
        ],
    ];
    // The lower left small tile is visible from 226 s. Subtract the
    // displaced row's travel before sampling its own motion.
    const LOWER_LEFT: &[(i8, i8, i8)] = &[
        (0, -2, 1),
        (5, 0, 1),
        (6, -2, 0),
        (7, -2, -3),
        (9, -2, -3),
        (11, 0, 1),
        (12, 2, 1),
        (13, 2, 3),
        (15, 4, 3),
        (16, 4, 0),
        (17, 4, -1),
        (20, 4, -1),
        (21, 4, -1),
        (22, 2, 1),
        (24, 0, 1),
        (29, 0, 1),
        (30, -2, 1),
    ];
    let path = if index == 11 {
        LOWER_LEFT
    } else {
        PATHS[index % PATHS.len()]
    };
    let time = (seconds * 1.5 - 2.)
        .max(0.)
        .rem_euclid(path[path.len() - 1].0 as f32);
    let hi = path.partition_point(|p| p.0 as f32 <= time);
    let (a, x, y) = path[hi - 1];
    let (b, u, v) = path[hi];
    let t = (time - a as f32) / (b - a) as f32;
    let lerp = |p: i8, q: i8| (p as f32 + t * (q - p) as f32) * 0.8;
    [lerp(x, u), lerp(y, v)]
}

/// Fourteen intervals of the Lumia 950 Start resize recording at 15 fps.
pub const RESIZE_MS: f32 = 14000. / 15.;

pub struct ResizeFrame {
    pub previous: f32,
    pub neighbors: f32,
}

/// Handles follow the destination immediately. The old face dissolves on
/// a different clock from the displaced row (133.5 recording pixels).
pub fn resize(progress: f32) -> ResizeFrame {
    let frame = progress * 14.;
    ResizeFrame {
        previous: sample(
            frame,
            &[
                1., 1., 0.98, 0.95, 0.88, 0.8, 0.63, 0.52, 0.31, 0.16, 0.06, 0.05, 0.02, 0.,
            ],
        ),
        neighbors: sample(
            frame,
            &[
                0., 29., 69., 83., 102., 110., 120., 123., 128., 131., 132., 132., 133., 133.5,
                133.5,
            ],
        ) / 133.5,
    }
}

/// Auto-scroll while carrying a Start tile. The lower edge reaches the
/// activation band at 248.8 s. The grid first moves 13 intervals later,
/// then slows when the tile recedes past 676 px in the 800 px recording.
/// Direct finger contact with a screen edge bypasses the inferred dwell.
#[derive(Default, Debug)]
pub struct EdgePan {
    direction: f32,
    start: f64,
    last: f64,
    speed: f32,
    last_pan: Option<f64>,
}
impl EdgePan {
    pub fn insert_hold(&self, now: f64) -> f64 {
        if self.last_pan.is_some_and(|t| now - t <= 1000.) {
            AFTER_PAN_HOLD_MS
        } else {
            INSERT_HOLD_MS
        }
    }
    pub fn engaged(&self) -> bool {
        self.direction != 0.
    }
    pub fn advance(&mut self, now: f64, pointer: f32, tile: Rect, viewport: Rect) -> f32 {
        let bottom = viewport.y + viewport.height;
        let (direction, contact, gap) = if pointer < viewport.y + viewport.height * 0.5 {
            (-1., pointer - viewport.y, tile.y - viewport.y)
        } else {
            (1., bottom - pointer, bottom - tile.y - tile.height)
        };
        // Integrate the previous sample, including the fraction after
        // the dwell expires. Coalesced input must not skip the pan.
        let distance =
            (now - self.last.max(self.start)).max(0.) as f32 * self.direction * self.speed;
        if distance != 0. {
            self.last_pan = Some(now);
        }
        let direct = contact <= 20.;
        let continuing = direction == self.direction;
        if !direct && gap > if continuing { 108. } else { 36. } {
            self.direction = 0.;
            return distance;
        }
        if !continuing {
            self.start = now + 13000. / 15.;
        }
        if direct {
            self.start = now;
        }
        self.last = now;
        self.direction = direction;
        self.speed = if direct {
            0.24
        } else if gap < 52. {
            0.16
        } else {
            // The last eight intervals cover 44 px (frames 47–55).
            // Undo projection scale and the editor’s 0.9 grid contraction.
            44. / (8. * 1.25 * 0.9) * 0.015
        };
        distance
    }
}
