//! Microphone prompt in multiple_recording.mp4, 309.2–313.4 s.
//! Tap is inferred at sample 2 and Home at 38. The field stays fixed
//! while the area above it clears. Only the prompt slides into place.
use super::{Pulse, sample};
use crate::systems::metro::{
    motion::{self, Pose},
    *,
};

pub const SETTLE_MS: f32 = 33000. / 15.;
pub const RETURN_MS: f32 = 25000. / 15.;

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub pose: Pose,
    pub ring: Pulse,
}
impl Frame {
    pub fn at(ms: f32) -> Self {
        let f = ms.max(0.) * 0.015 - 10.;
        let dy = sample(f, &[33., 11., 7., 4., 3., 2., 2., 1., 1., 1., 0.]);
        let alpha = sample(
            f,
            &[
                0.07, 0.66, 0.78, 0.86, 0.89, 0.92, 0.92, 0.93, 0.95, 0.96, 0.97, 0.98, 0.98, 0.99,
                1.,
            ],
        );
        let mut ring = Pulse::idle((f - 15.).max(0.));
        // At the first sample the ring is still below the menu.
        ring.y += 0.8
            * sample(
                f,
                &[
                    0., 1., 1., 1., 1.5, 2., 2., 1.5, 1.5, 1., 1.5, 1.5, 1., 1., 1., 1., 0.5, 0.5,
                    0.5, 0.,
                ],
            );
        // The translucent inner edge remains visible until the pulse contracts.
        if f < 14. {
            ring.hole = 0.8
                * sample(
                    f,
                    &[
                        34., 34., 34., 34., 34., 34., 34., 34., 34., 33., 33., 33., 32.,
                    ],
                );
        }
        Self {
            pose: Pose {
                y: dy * 0.8,
                ..Pose::fade(if f < 0. { 0. } else { alpha })
            },
            ring,
        }
    }
}

pub fn exit(ms: f32) -> Pose {
    let f = ms * 0.015;
    Pose {
        y: sample(f, &[0., -9., -10.]) * 0.8,
        ..Pose::zoom(
            sample(f, &[1., 1.46, 1.58, 1.72]),
            sample(f, &[1., 0.66, 0.44, 0.]),
        )
    }
}

pub fn status(ms: f32) -> Option<StatusOffsets> {
    let f = ms * 0.015;
    (f >= 0.99).then(|| StatusOffsets {
        sim: sample(f - 1., &[-3., 3., 1., 0.]) * 0.8,
        battery: sample(f - 6., &[-25., -16., -4., 2., 2., 0.]) * 0.8,
        time: sample(f - 7., &[-25., -14., -8., 10., 2., 1., 0.]) * 0.8,
    })
}

pub fn return_wave(ms: f32, row: f32) -> Pose {
    const H: (u16, u8) = (780, 0);
    const S: (u16, u8) = (1000, 100);
    let mut p = motion::sample_rows(
        &[
            (44., [H; 5]),
            (48., [H, H, H, H, (852, 30)]),
            (52., [H, H, H, H, (852, 30)]),
            (
                56.,
                [(838, 29), (886, 42), (914, 70), (930, 93), (948, 100)],
            ),
            (
                60.,
                [(944, 99), (958, 100), (969, 100), (975, 100), (981, 100)],
            ),
            (
                64.,
                [(968, 100), (979, 100), (983, 100), (986, 100), (989, 100)],
            ),
            (68., [(973, 100), (980, 100), (989, 100), (996, 100), S]),
            (72., [(981, 100), (987, 100), (993, 100), S, S]),
            (76., [(982, 100), (989, 100), (995, 100), S, S]),
            (80., [(990, 100), (995, 100), S, S, S]),
            (88., [(996, 100), S, S, S, S]),
            (100., [S; 5]),
        ],
        ms,
        row,
    );
    p.x = 4. * (1. - p.scale);
    p
}

impl<A> Phone<A> {
    /// Outline microphone in the right end of the phone search field.
    pub fn voice_glyph(&mut self, field: Rect, ink: Color) {
        let x = field.x + field.width - 20.8;
        let y = field.y + field.height * 0.5;
        self.commands.push(D::Outline {
            bounds: rect(x - 2.8, y - 7.5, 5.6, 10.5),
            radius: 2.4,
            width: 0.9,
            color: ink,
        });
        for side in [-1., 1.] {
            self.line([x + side * 5., y - 0.5], [x + side * 5., y + 2.], 0.85, ink);
            self.line([x + side * 5., y + 2.], [x + side * 3., y + 5.], 0.85, ink);
            self.line([x + side * 3., y + 5.], [x, y + 5.], 0.85, ink);
        }
        self.line([x, y + 5.], [x, y + 7.5], 0.85, ink);
        self.line([x - 3., y + 7.5], [x + 3., y + 7.5], 0.85, ink);
    }

    /// The two commands share a baseline and leave a four-unit gutter.
    pub fn prompt_choices(
        &mut self,
        top: f32,
        primary: (&str, A),
        secondary: (&str, A),
        light: bool,
    ) {
        for (x, (label, a), fill, ink) in [
            (16., primary, self.accent, WHITE),
            (
                186.,
                secondary,
                if light {
                    Color(191, 191, 191, 255)
                } else {
                    Color(68, 68, 68, 255)
                },
                if light { BLACK } else { WHITE },
            ),
        ] {
            let b = rect(x, top, 166., 32.);
            self.with_press(b, |u, held| {
                u.fill(b, if held { fill.mix(ink, 0.2) } else { fill });
                u.text(rect(b.x, b.y + 2.6, b.width, b.height), label, 15., ink, 1);
            });
            self.target(b, label, a);
        }
    }
}
