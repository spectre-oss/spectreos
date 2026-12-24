//! Browser launch in the light Start theme, multiple_recording 199–205 s.
//! Distances are measured in the 450 × 800 projection. The common row
//! sampler interpolates in 60 Hz ticks, four ticks per recorded frame.
use super::motion::{self, Pose};

pub const SPLASH_MS: f32 = 1000.;
pub const CONTENT_MS: f32 = 23000. / 15.;
pub const RETURN_MS: f32 = 1800.;
pub const LOAD_MS: f32 = 35000. / 15.;

/// The selected tile keeps its own clock. At frame 14 it is still opaque
/// enough to read while the lower Office pair has almost disappeared.
pub fn departure(ms: f32, row: f32, selected: bool) -> Pose {
    const S: (u16, u8) = (1000, 100);
    const H: (u16, u8) = (1800, 0);
    if selected {
        return motion::sample_columns(
            &[
                (24., [S; 2]),
                (28., [(1020, 100); 2]),
                (32., [(1060, 100); 2]),
                (36., [(1140, 100); 2]),
                (40., [(1370, 84); 2]),
                (44., [(1510, 58); 2]),
                (48., [(1680, 32); 2]),
                (52., [(1770, 6); 2]),
                (56., [H; 2]),
            ],
            ms,
            0.,
            1000.,
        );
    }
    let depth = motion::row_depth(row);
    let col = if depth <= 1. {
        depth * 2.
    } else if depth <= 2. {
        1. + depth
    } else if depth < 3. {
        3. + (depth - 2.) * 2.
    } else {
        (2. + depth).min(6.)
    };
    motion::sample_columns(
        &[
            (4., [S; 7]),
            (8., [(1030, 100), (1020, 100), S, S, S, S, S]),
            (12., [(1090, 100), (1050, 100), (1010, 100), S, S, S, S]),
            (16., [(1120, 100), (1080, 100), (1030, 100), S, S, S, S]),
            (
                20.,
                [(1280, 100), (1190, 100), (1080, 100), (1020, 100), S, S, S],
            ),
            (
                24.,
                [
                    (1400, 86),
                    (1290, 100),
                    (1200, 100),
                    (1080, 100),
                    (1040, 100),
                    (1020, 100),
                    S,
                ],
            ),
            (
                28.,
                [
                    (1670, 35),
                    (1510, 64),
                    (1370, 87),
                    (1190, 100),
                    (1120, 100),
                    (1070, 100),
                    (1030, 100),
                ],
            ),
            (
                32.,
                [
                    H,
                    (1690, 30),
                    (1500, 60),
                    (1280, 100),
                    (1190, 100),
                    (1120, 100),
                    (1080, 100),
                ],
            ),
            (
                36.,
                [
                    H,
                    H,
                    (1710, 10),
                    (1510, 56),
                    (1390, 86),
                    (1260, 100),
                    (1190, 100),
                ],
            ),
            (40., [H, H, H, H, (1800, 13), (1610, 33), (1450, 61)]),
            (44., [H, H, H, H, H, (1800, 10), H]),
            (48., [H; 7]),
        ],
        ms,
        col,
        1000.,
    )
}

/// The blue surface arrives first. Its mark resolves over the next two samples.
pub fn mark(ms: f32) -> f32 {
    let t = ((ms - SPLASH_MS) * 0.015).clamp(0., 2.);
    0.72 * t.min(1.) + 0.28 * (t - 1.).max(0.)
}

/// Visible portion of the loading line, from first display until dismissal.
pub fn progress(ms: f32) -> f32 {
    // Widths measured from the first fully blue pixel at x=6. Include
    // the partially covered pixel at x=5 when projecting into the toolbar.
    const WIDTHS: [u8; 35] = [
        18, 21, 29, 31, 36, 42, 44, 49, 52, 57, 62, 64, 67, 74, 79, 81, 84, 86, 89, 93, 96, 100,
        105, 110, 114, 116, 119, 123, 128, 130, 132, 137, 141, 143, 154,
    ];
    let time = (ms * 0.015).clamp(0., 34.);
    let i = (time as usize).min(WIDTHS.len() - 2);
    let x = f32::from(WIDTHS[i]);
    (1. + x + (f32::from(WIDTHS[i + 1]) - x) * (time - i as f32)) / 450.
}

/// The toolbar disappears at 203.13 s. The first readable row is at
/// 204.0 s, followed by Weather two samples later.
pub fn return_wave(ms: f32, row: f32) -> Pose {
    const H: (u16, u8) = (780, 0);
    const E: (u16, u8) = (1000, 100);
    motion::sample_rows(
        &[
            (48., [H; 5]),
            (52., [H, H, H, (806, 4), (862, 31)]),
            (56., [(802, 8), (844, 26), (895, 57), (927, 80), (955, 100)]),
            (
                60.,
                [(942, 95), (957, 98), (968, 100), (979, 100), (989, 100)],
            ),
            (
                64.,
                [(955, 100), (967, 100), (978, 100), (985, 100), (992, 100)],
            ),
            (
                68.,
                [(970, 100), (980, 100), (987, 100), (992, 100), (996, 100)],
            ),
            (76., [(982, 100), (988, 100), (993, 100), (995, 100), E]),
            (88., [(994, 100), (997, 100), E, E, E]),
            (104., [E; 5]),
        ],
        ms,
        row,
    )
}
