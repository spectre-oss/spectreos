//! Legacy phone splash measured from Transfer my Data at 328.4 s.
//! Release is frame 4. The launch surface goes black at 19, tips at 27,
//! clears at 30 and first displays content at 55. Home starts at 65.
use super::{
    motion::{self, Pose},
    *,
};
pub const SPLASH_MS: f32 = 1000.;
pub const PAPER_MS: f32 = 26000. / 15.;
pub const CONTENT_MS: f32 = 3400.;
pub const RETURN_MS: f32 = 22000. / 15.;

pub fn departure(ms: f32, row: f32, selected: bool) -> Pose {
    const S: (u16, u8) = (1000, 100);
    const H: (u16, u8) = (1800, 0);
    if selected {
        return motion::sample_columns(
            &[
                (28., [S; 2]),
                (32., [(1058, 100); 2]),
                (36., [(1098, 100); 2]),
                (40., [(1210, 100); 2]),
                (44., [(1290, 100); 2]),
                (48., [(1398, 80); 2]),
                (52., [(1610, 0); 2]),
                (56., [H; 2]),
            ],
            ms,
            0.,
            1000.,
        );
    }
    // First complete row begins at y=88 in the bottom-aligned grid.
    let col = ((row * 566. - 2.) / (356. / 3.) + 0.65).clamp(0., 4.);
    motion::sample_columns(
        &[
            (0., [S; 5]),
            (4., [(1013, 100), (1004, 100), S, S, S]),
            (8., [(1068, 100), (1032, 100), (1006, 100), S, S]),
            (12., [(1160, 100), (1103, 100), (1037, 100), S, S]),
            (16., [(1340, 100), (1157, 100), (1061, 100), (1010, 100), S]),
            (
                20.,
                [
                    (1630, 55),
                    (1310, 100),
                    (1153, 100),
                    (1020, 100),
                    (1007, 100),
                ],
            ),
            (24., [H, (1420, 75), (1227, 100), (1036, 100), (1012, 100)]),
            (28., [H, (1715, 26), (1411, 84), (1100, 100), (1095, 100)]),
            (32., [H, H, (1640, 0), (1210, 60), (1270, 100)]),
            (36., [H, H, H, (1390, 30), (1400, 100)]),
            (40., [H, H, H, (1670, 0), (1510, 43)]),
            (44., [H, H, H, H, (1670, 11)]),
            (48., [H; 5]),
        ],
        ms,
        col,
        1000.,
    )
}

pub fn mark(ms: f32) -> Pose {
    let mut p = motion::sample_columns(
        &[
            (60., [(780, 27); 2]),
            (64., [(939, 90); 2]),
            (68., [(970, 100); 2]),
            (72., [(990, 100); 2]),
            (76., [(1000, 100); 2]),
        ],
        ms,
        0.,
        1000.,
    );
    p.y = (1. - p.scale) * 24.;
    p
}

impl<A> Phone<A> {
    /// Tips the splash under the status strip without moving the navigation bar.
    pub fn legacy_splash(&mut self, screen: Rect, image: Image, ms: f32) {
        let t = ms * 0.015;
        let tilt = (t - 23.).clamp(0., 1.);
        let y = 24. * (t - 22.).clamp(0., 1.) - 9. * tilt;
        self.commands.push(D::PushClip(screen));
        self.commands.push(D::PushTransform {
            origin: [screen.width / 2., 0.],
            translate: [0., y],
            scale: [1., 1. + 0.05 * tilt],
            rotation_rad: -0.052 * tilt,
        });
        self.fill(
            rect(-screen.width, 0., 3. * screen.width, screen.height),
            BLACK,
        );
        // Keep the glyph centered as the upper edge tilts.
        self.commands.push(D::PopTransform);
        let mut pose = mark(ms);
        pose.x -= tilt;
        pose.y += 4. * (t - 22.).clamp(0., 1.) - 0.8 * tilt;
        let bounds = center(rect(4., 0., screen.width, screen.height), 156.8);
        self.begin_pose(bounds, pose);
        self.commands.push(D::PushTransform {
            origin: [screen.width / 2., screen.height / 2.],
            translate: [0.; 2],
            scale: [1., 1. + 0.05 * tilt],
            rotation_rad: -0.052 * tilt,
        });
        self.image(bounds, image);
        self.commands.push(D::PopTransform);
        self.end_pose();
        self.commands.push(D::PopClip);
    }
}

pub fn exit(ms: f32) -> Pose {
    let mut p = motion::sample_columns(
        &[
            (0., [(1000, 100); 2]),
            (4., [(1310, 91); 2]),
            (8., [(1660, 24); 2]),
            (12., [(1780, 0); 2]),
        ],
        ms,
        0.,
        1000.,
    );
    p.y = (1. - p.scale) * 12.;
    p
}
pub fn return_wave(ms: f32, row: f32) -> Pose {
    const H: (u16, u8) = (780, 0);
    const S: (u16, u8) = (1000, 100);
    motion::sample_rows(
        &[
            (28., [H; 5]),
            (32., [H, H, H, (820, 12), (854, 31)]),
            (36., [H, H, (822, 10), (878, 45), (909, 78)]),
            (
                40.,
                [(836, 25), (876, 47), (910, 86), (931, 100), (948, 100)],
            ),
            (
                44.,
                [(890, 56), (911, 73), (942, 98), (956, 100), (970, 100)],
            ),
            (
                48.,
                [(910, 69), (935, 90), (950, 100), (968, 100), (981, 100)],
            ),
            (
                52.,
                [(938, 91), (955, 100), (973, 100), (982, 100), (989, 100)],
            ),
            (
                56.,
                [(950, 99), (966, 100), (981, 100), (988, 100), (993, 100)],
            ),
            (60., [(964, 100), (978, 100), (987, 100), (993, 100), S]),
            (64., [(977, 100), (985, 100), (992, 100), S, S]),
            (72., [(990, 100), (996, 100), S, S, S]),
            (88., [S; 5]),
        ],
        ms,
        row,
    )
}
