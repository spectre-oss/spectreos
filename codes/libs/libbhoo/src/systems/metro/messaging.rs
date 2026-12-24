//! Small Messaging tile launch in multiple_recording.mp4, 274.6–277.4 s.
//! The pressed tile leaves at frame 4. The conversation surface is first
//! visible at frame 16. The return begins at frame 22.
use super::{
    motion::{self, Pose},
    *,
};

pub const CLEAR_MS: f32 = 10000. / 15.;
pub const ENTRY_MS: f32 = 11000. / 15.;
pub const SETTLED_MS: f32 = 17000. / 15.;
pub const RETURN_MS: f32 = 22000. / 15.;

pub fn departure(ms: f32, row: f32, selected: bool) -> Pose {
    const S: (u16, u8) = (1000, 100);
    const H: (u16, u8) = (1800, 0);
    if selected {
        return motion::sample_columns(
            &[
                (0., [S; 2]),
                (4., [(1010, 100); 2]),
                (8., [(1030, 100); 2]),
                (12., [(1070, 100); 2]),
                (16., [(1180, 100); 2]),
                (20., [(1340, 100); 2]),
                (24., [(1550, 75); 2]),
                (28., [H; 2]),
            ],
            ms,
            0.,
            1000.,
        );
    }
    let depth = motion::row_depth(row);
    motion::sample_columns(
        &[
            (0., [S; 6]),
            (
                4.,
                [(1040, 100), (1020, 100), (1095, 100), (1027, 100), S, S],
            ),
            (
                8.,
                [(1120, 100), (1060, 100), (1140, 100), (1055, 100), S, S],
            ),
            (
                12.,
                [
                    (1260, 100),
                    (1140, 100),
                    (1207, 100),
                    (1088, 100),
                    (1010, 100),
                    S,
                ],
            ),
            (
                16.,
                [
                    (1540, 90),
                    (1340, 100),
                    (1393, 100),
                    (1200, 100),
                    (1050, 100),
                    (1020, 100),
                ],
            ),
            (
                20.,
                [
                    (1780, 45),
                    (1620, 70),
                    (1480, 63),
                    (1280, 100),
                    (1080, 100),
                    (1050, 100),
                ],
            ),
            (24., [H, H, (1750, 8), (1500, 60), (1220, 100), (1140, 100)]),
            (28., [H, H, H, (1690, 28), (1320, 100), (1220, 100)]),
            (32., [H, H, H, H, (1560, 46), (1390, 75)]),
            (36., [H, H, H, H, (1700, 10), (1580, 31)]),
            (40., [H; 6]),
        ],
        ms,
        (2. * depth).min(1. + depth).min(5.),
        1000.,
    )
}

fn sample(ms: f32, keys: &[(f32, f32, f32)]) -> Pose {
    let f = (ms * 0.015).clamp(0., (keys.len() - 1) as f32);
    let i = (f as usize).min(keys.len() - 2);
    let (a, b, c) = keys[i];
    let (d, e, g) = keys[i + 1];
    let t = f - i as f32;
    Pose {
        y: b + (e - b) * t,
        ..Pose::zoom(a + (d - a) * t, c + (g - c) * t)
    }
}
pub fn entrance(ms: f32) -> Pose {
    sample(
        ms - ENTRY_MS,
        &[
            (0.85, 4., 0.),
            (0.90, 3., 0.72),
            (0.96, 2., 1.),
            (0.983, 1., 1.),
            (0.99, 0., 1.),
            (1., 0., 1.),
        ],
    )
}
pub fn exit(ms: f32) -> Pose {
    sample(
        ms,
        &[
            (1., 0., 1.),
            (1.16, -9., 0.93),
            (1.48, 0., 0.52),
            (1.72, 0., 0.),
        ],
    )
}
pub fn return_wave(ms: f32, row: f32) -> Pose {
    const H: (u16, u8) = (780, 0);
    const S: (u16, u8) = (1000, 100);
    motion::sample_rows(
        &[
            (24., [H; 5]),
            (28., [H, H, H, H, (810, 10)]),
            (32., [H, H, H, (853, 23), (888, 48)]),
            (36., [H, (807, 12), (860, 45), (906, 76), (931, 94)]),
            (
                40.,
                [(888, 57), (914, 74), (937, 87), (960, 98), (971, 100)],
            ),
            (
                44.,
                [(910, 76), (931, 87), (949, 94), (970, 100), (982, 100)],
            ),
            (
                48.,
                [(938, 91), (951, 97), (963, 100), (978, 100), (988, 100)],
            ),
            (
                56.,
                [(953, 100), (962, 100), (974, 100), (986, 100), (994, 100)],
            ),
            (64., [(972, 100), (979, 100), (986, 100), (994, 100), S]),
            (76., [(992, 100), (994, 100), (998, 100), S, S]),
            (88., [S; 5]),
        ],
        ms,
        row,
    )
}

impl<A> Phone<A> {
    /// Empty Conversations bar. Search and selection become available with drafts.
    pub fn conversation_bar(
        &mut self,
        top: f32,
        new: A,
        select: A,
        search: A,
        more: A,
        enabled: bool,
    ) {
        self.fill(rect(8., top, 352., 47.), Color(221, 226, 223, 255));
        let ink = if enabled { BLACK } else { BLACK.opacity(0.45) };
        let y = top + 23.5;
        self.line([137., y], [157., y], 1., BLACK);
        self.line([147., y - 10.], [147., y + 10.], 1., BLACK);
        for dy in [-5., 0., 5.] {
            self.line([211., y + dy], [223., y + dy], 1., ink);
            self.line([204., y + dy], [205.5, y + dy + 1.5], 1., ink);
            self.line([205.5, y + dy + 1.5], [208., y + dy - 1.], 1., ink);
        }
        self.symbol(
            rect(270., y - 10., 20., 20.),
            Symbol::Icon(SystemIcon::Search),
            ink,
        );
        for x in [331., 337., 343.] {
            self.commands.push(D::Ellipse {
                bounds: rect(x - 1., y - 1., 2., 2.),
                color: BLACK,
            });
        }
        for (x, label, action, active) in [
            (147., "New message", new, true),
            (214., "Select drafts", select, enabled),
            (280., "Search drafts", search, enabled),
            (337., "More options", more, true),
        ] {
            if active {
                self.target(rect(x - 23., top, 46., 47.), label, action);
            }
        }
    }
}
