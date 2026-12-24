//! Camera launch from the Lumia projection at 180.667–183.2 seconds.
//! Frame zero is release. Only the glyphs turn, never their hit areas.
use super::{motion::Pose, *};

pub const PANEL_MS: f32 = 600.;
pub const FULL_MS: f32 = 11000. / 15.;
pub const READY_MS: f32 = 25000. / 15.;
pub const SETTLED_MS: f32 = 38000. / 15.;

fn sample(t: f32, values: &[f32]) -> f32 {
    let f = t.clamp(0., (values.len() - 1) as f32);
    let i = (f as usize).min(values.len() - 2);
    values[i] + (values[i + 1] - values[i]) * (f - i as f32)
}
pub fn departure(ms: f32, row: f32, selected: bool) -> Pose {
    let f = ms * 0.015;
    if selected {
        let scale = sample(f, &[1., 1., 1., 1.025, 1.13, 1.20, 1.49, 1.82, 2.]);
        return Pose {
            x: 4. * (1. - scale),
            ..Pose::zoom(scale, sample(f - 5., &[1., 0.55, 0.12, 0.]))
        };
    }
    // Per-row samples use the Weather top edge, center seam and
    // bottom-row gutter. Preserve the wallpaper origin while scaling.
    const S: (u16, u8) = (1000, 100);
    const H: (u16, u8) = (1900, 0);
    let keys = &[
        (-4., [S; 5]),
        (0., [(1220, 85), (1094, 100), (1030, 100), S, S]),
        (
            4.,
            [
                (1540, 63),
                (1294, 100),
                (1150, 100),
                (1030, 100),
                (1020, 100),
            ],
        ),
        (
            8.,
            [
                (1700, 28),
                (1395, 100),
                (1210, 100),
                (1060, 100),
                (1040, 100),
            ],
        ),
        (12., [H, (1680, 32), (1390, 100), (1130, 100), (1120, 100)]),
        (16., [H, H, (1870, 12), (1350, 96), (1340, 95)]),
        (20., [H, H, H, (1510, 22), (1470, 40)]),
        (24., [H; 5]),
    ];
    let mut pose = motion::sample_columns(keys, ms, motion::row_depth(row).min(4.), 1000.);
    pose.x = 4. * (1. - pose.scale);
    pose
}

/// Return from Camera settings at 191.867 s. Status and navigation
/// bars remain in place during the ten blank intervals before Start.
pub const RETURN_MS: f32 = 1600.;
pub fn exit(ms: f32) -> Pose {
    Pose::fade(sample(ms * 0.015, &[0.862, 0.064, 0.]))
}
pub fn return_wave(ms: f32, row: f32) -> Pose {
    const H: (u16, u8) = (780, 0);
    const E: (u16, u8) = (1000, 100);
    let keys = &[
        (44., [H; 5]),
        (48., [H, H, (842, 27), (896, 55), (934, 80)]),
        (52., [(800, 15), (864, 39), (907, 66), (935, 88), (953, 97)]),
        (
            56.,
            [(962, 100), (967, 100), (974, 100), (982, 100), (990, 100)],
        ),
        (
            60.,
            [(981, 100), (985, 100), (989, 100), (992, 100), (995, 100)],
        ),
        (64., [(989, 100), (992, 100), (994, 100), (996, 100), E]),
        (68., [(989, 100), (993, 100), (994, 100), (997, 100), E]),
        (72., [(995, 100), (995, 100), (997, 100), E, E]),
        (76., [(995, 100), (996, 100), (998, 100), E, E]),
        (80., [(998, 100), (997, 100), E, E, E]),
        (92., [(998, 100), (999, 100), E, E, E]),
        (96., [E; 5]),
    ];
    let mut pose = motion::sample_rows(keys, ms, row);
    pose.x = 4. * (1. - pose.scale);
    pose
}

#[derive(Clone, Copy, Debug)]
pub struct Viewfinder {
    pub panel: Rect,
    pub alpha: f32,
    pub angle: f32,
    pub controls: bool,
    pub exposure: f32,
}
impl Viewfinder {
    pub fn at(pane: Rect, ms: f32) -> Self {
        let f = ms * 0.015;
        let scale = sample(f - 8., &[0.66, 348. / 450., 430. / 450., 1.]);
        let h = pane.height + 47.;
        // The projected top edge snaps independently of the side edges.
        let sy = sample(f - 8., &[0.66, 618. / 800., 764. / 800., 1.]);
        Self {
            panel: rect(
                pane.x + 4. + pane.width * (1. - scale) * 0.5,
                pane.y + h * (1. - sy) * 0.5,
                pane.width * scale,
                h * sy,
            ),
            alpha: sample(f - 8., &[0., 0.255, 0.99, 1.]),
            angle: sample(f - 25., &[90., 75.5, 69., 63., 48., 45.5, 0.]).to_radians(),
            controls: ms + 0.01 >= READY_MS,
            exposure: sample(
                f - 25.,
                &[
                    0., 0.06, 0.06, 0.1, 0.1, 0.64, 0.64, 0.83, 1., 0.89, 0.81, 0.76, 0.7, 0.68,
                ],
            ),
        }
    }
}
impl<A: Copy + PartialEq> Phone<A> {
    pub fn camera_shutter(&mut self, center: [f32; 2], angle: f32, pressed: bool, action: A) {
        let [x, y] = center;
        let bounds = rect(x - 36., y - 36., 72., 72.);
        for (size, color) in [
            (72., WHITE),
            (68., BLACK),
            (65., if pressed { self.accent } else { WHITE }),
        ] {
            self.commands.push(D::Ellipse {
                bounds: super::center(bounds, size),
                color,
            });
        }
        self.commands.push(D::PushTransform {
            origin: center,
            translate: [0.; 2],
            scale: [1.; 2],
            rotation_rad: angle,
        });
        self.stroke(rect(x - 11., y - 8., 22., 16.), BLACK, 1.6);
        self.fill(rect(x - 5., y - 10., 10., 2.), BLACK);
        self.commands.push(D::Outline {
            bounds: super::center(bounds, 10.4),
            radius: 5.2,
            width: 1.6,
            color: BLACK,
        });
        self.commands.push(D::PopTransform);
        self.target(bounds, "Take photo", action);
    }
}
