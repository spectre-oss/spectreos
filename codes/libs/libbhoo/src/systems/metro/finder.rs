//! Phone system search motion measured in multiple_recording.mp4,
//! at 169 and 171.867 seconds. All samples use the recording's 15 Hz
//! timeline, interpolated from elapsed milliseconds at render time.
use super::*;
pub mod voice;

/// At 169.533 s the lens moves 14 pixels left while the feedback
/// tab moves right. The results and editor share one expanding surface.
pub const RETURN_MS: f32 = 1400.;
pub const LIGHT_RETURN_MS: f32 = 29000. / 15.;
pub fn result_exit_pose(age: f32) -> motion::Pose {
    let f = age / (1000. / 15.);
    let scale = sample(f, &[1., 1.0735, 1.22]);
    motion::Pose {
        x: 4. * (1. - scale),
        y: 12. * (1. - scale),
        ..motion::Pose::zoom(scale, (2. - f).clamp(0., 1.))
    }
}

/// Five rows of scale (thousandths) and opacity (percent) from both
/// edges of the light Start tiles at 170.133–170.733 s. Frame 14
/// repeats frame 13 in the recording. Interpolate through the hold.
pub fn return_wave(age: f32, row: f32) -> motion::Pose {
    result_row(age, row, false)
}
pub fn light_return_wave(age: f32, row: f32) -> motion::Pose {
    result_row(age, row, true)
}
fn result_row(age: f32, row: f32, light: bool) -> motion::Pose {
    const H: (u16, u8) = (780, 0);
    const END: (u16, u8) = (1000, 100);
    // The shared row sampler counts 60 Hz intervals (four per 15 Hz frame).
    let top = [
        (if light { 835 } else { 838 }, 26),
        (874, 50),
        (913, 65),
        (943, 87),
        (961, 99),
    ];
    let keys = &[
        (36., [H; 5]),
        (40., [H, H, H, H, (817, 20)]),
        (
            44.,
            [H, H, H, (if light { 846 } else { 848 }, 30), (902, 61)],
        ),
        (
            48.,
            [
                H,
                H,
                (if light { 845 } else { 844 }, 24),
                (899, 55),
                (936, 87),
            ],
        ),
        (52., top),
        (56., top),
        (
            60.,
            [(956, 97), (965, 100), (975, 100), (984, 100), (993, 100)],
        ),
        (
            64.,
            [(962, 100), (972, 100), (979, 100), (986, 100), (995, 100)],
        ),
        (
            68.,
            [(972, 100), (979, 100), (986, 100), (990, 100), (996, 100)],
        ),
        (
            72.,
            [(977, 100), (983, 100), (989, 100), (993, 100), (998, 100)],
        ),
        (76., [(980, 100), (987, 100), (991, 100), (995, 100), END]),
        (80., [(984, 100), (990, 100), (994, 100), END, END]),
        (84., [(990, 100), (992, 100), (996, 100), END, END]),
        (88., [(990, 100), (992, 100), (996, 100), END, END]),
        (92., [(995, 100), (996, 100), END, END, END]),
        (96., [(995, 100), (996, 100), END, END, END]),
        (100., [(998, 100), END, END, END, END]),
        (112., [(998, 100), END, END, END, END]),
        (116., [END; 5]),
    ];
    // The light Coast capture holds the top edge at 40, 38 and 37
    // pixels before reaching 36. Retain the shorter dark return.
    let time = if light {
        age
    } else {
        age + 4. * (age - 19000. / 15.).max(0.)
    };
    let mut pose = motion::sample_rows(keys, time, row);
    // The first two intermediate rows rise slightly before they widen.
    if light {
        pose.y = sample(age * 0.015 - 10., &[0., -0.5, -0.5, 0.]);
    }
    // The Start grid is centered four logical units right of screen center.
    pose.x = 4. * (1. - pose.scale);
    pose
}

pub const DURATION: f32 = 1600.;
fn sample(frame: f32, values: &[f32]) -> f32 {
    let t = frame.clamp(0., (values.len() - 1) as f32);
    let i = (t as usize).min(values.len() - 2);
    values[i] + (values[i + 1] - values[i]) * (t - i as f32)
}
pub fn start_exit(age: f32) -> motion::Pose {
    let t = age * 0.015;
    motion::Pose::zoom(
        sample(t, &[1., 0.982, 0.895, 0.824, 0.78]),
        sample(t, &[1., 1., 0.716, 0.354, 0.]),
    )
}

#[derive(Clone, Copy, Debug)]
pub struct Entrance {
    pub surface: f32,
    pub field_offset: f32,
    pub ring_y: f32,
    pub heading_y: f32,
    pub width: f32,
    pub inner_width: f32,
    pub opacity: f32,
    pub body_offset: f32,
}
impl Entrance {
    pub fn at(age: f32) -> Self {
        let f = age * 0.015;
        let t = f - 13.;
        Self {
            surface: sample(f - 8., &[0., 0.55, 0.55, 1.]),
            field_offset: 0.8 * sample(f - 10., &[60., 47., 30., 19., 11., 3., 1., 0.]),
            ring_y: 0.8
                * sample(
                    t,
                    &[246., 205., 159., 133., 112., 92., 78., 57., 62., 64., 62.],
                ),
            heading_y: 0.8
                * sample(
                    t,
                    &[309., 269., 219., 196., 175., 154., 139., 118., 117., 118.],
                ),
            width: 0.8
                * sample(
                    t,
                    &[62., 62., 61., 57., 50., 37., 21., 6., 25., 42., 53., 53.],
                ),
            inner_width: 0.8
                * sample(
                    t,
                    &[50., 36., 20., 9., 5., 15., 29., 39., 44., 45., 51., 60.],
                ),
            opacity: sample(t + 1., &[0., 0.22, 0.53, 0.86, 1.]),
            body_offset: 0.8 * sample(t, &[52., 35., 21., 13., 8., 5., 3., 2., 0.]),
        }
    }
}

/// During text entry the outer ring opens, contracts and settles around
/// the inner ring (131.13–133.8 s). The two strokes exchange emphasis.
pub const FOCUS_MS: f32 = 2700.;
impl<A> Phone<A> {
    pub fn search_focus(&mut self, x: f32, age: f32, bg: Color) {
        self.search_pulse(x, Pulse::focused(age), bg)
    }

    /// Two independently foreshortened hoops. The opening stays transparent
    /// when the hoops cross and the back hoop remains visible edge-on.
    pub fn search_ring(&mut self, x: f32, frame: Entrance) {
        for (width, h, alpha) in [(frame.inner_width, 42., 0.36), (frame.width, 46., 1.)] {
            let color = self.accent.opacity(alpha * frame.opacity);
            let mut last = [x, frame.ring_y - h / 2.];
            for i in 1..=48 {
                let (s, c) = (std::f32::consts::TAU * i as f32 / 48.).sin_cos();
                let next = [x + s * width / 2., frame.ring_y - c * h / 2.];
                self.line(last, next, 5., color);
                last = next;
            }
        }
    }
}

/// Alternate Search launch at 298.133 s. Two independent circular edges
/// grow from a disk, cross, contract and settle into the slower idle cycle.
/// Dimensions below are diameters measured at 450 × 800, before conversion.
#[derive(Clone, Copy, Debug)]
pub struct Pulse {
    pub y: f32,
    pub outer: f32,
    pub rim: f32,
    pub rim_hole: f32,
    pub hole: f32,
    pub alpha: f32,
}
impl Pulse {
    /// One cycle between the broad, translucent lobes at 133.8 and
    /// 141.47 seconds. The bright stroke widens as the halo contracts.
    fn idle(frames: f32) -> Self {
        let f = frames.rem_euclid(115.);
        // At frames 139 and 254 the halo is still narrow. Most of the
        // expansion occurs in the final interval before the broad peak.
        let t = if (95.0..100.0).contains(&f) {
            19. + (f - 99.).max(0.)
        } else {
            f / 5.
        };
        let edge = |values: &[f32]| 0.8 * sample(t, values);
        Self {
            y: 50.,
            alpha: 0.41,
            outer: edge(&[
                68., 68., 68., 68., 68., 68., 68., 68., 68., 66., 64., 64., 64., 64., 64., 64.,
                62., 62., 62., 64., 68., 68., 68., 68.,
            ]),
            rim: edge(&[
                44., 44., 46., 47., 48., 48., 48., 48., 48., 48., 49., 52., 52., 52., 52., 52.,
                52., 48., 48., 48., 46., 44., 44., 44.,
            ]),
            rim_hole: edge(&[
                36., 36., 36., 36., 36., 38., 40., 40., 40., 40., 40., 40., 40., 40., 40., 40.,
                40., 40., 40., 36., 36., 36., 36., 36.,
            ]),
            hole: edge(&[
                32., 32., 34., 34., 36., 36., 36., 36., 36., 36., 40., 40., 40., 40., 40., 40.,
                40., 36., 36., 36., 34., 32., 32., 32.,
            ]),
        }
    }
    pub fn focused(ms: f32) -> Self {
        let f = ms.max(0.) * 0.015;
        if f >= 40. {
            return Self::idle(f - 40.);
        }
        // Sample each edge separately at 15 Hz. Dark and light themes
        // share geometry, including the thin halo inside the solid rim.
        let edge = |values: &[f32]| 0.8 * sample(f, values);
        Self {
            y: 50.,
            alpha: 0.41,
            outer: edge(&[
                80., 82., 84., 86., 88., 88., 88., 90., 92., 92., 92., 92., 92., 92., 94., 94.,
                92., 88., 84., 80., 76., 68., 64., 64., 60., 58., 56., 58., 60., 60., 60., 61.,
                64., 64., 64., 68., 68., 68., 68., 68., 68.,
            ]),
            hole: edge(&[
                20., 28., 32., 40., 46., 46., 52., 56., 60., 61., 64., 64., 68., 68., 68., 68.,
                68., 64., 60., 56., 48., 40., 40., 38., 40., 40., 40., 40., 38., 36., 36., 34.,
                32., 32., 32., 32., 32., 32., 32., 32., 32.,
            ]),
            rim: edge(&[
                76., 76., 80., 84., 84., 84., 87., 88., 88., 89., 90., 92., 92., 92., 92., 92.,
                90., 88., 84., 76., 72., 68., 61., 60., 57., 56., 52., 52., 50., 48., 48., 48.,
                44., 44., 44., 44., 44., 44., 44., 44., 44.,
            ]),
            rim_hole: edge(&[
                50., 58., 64., 70., 75., 75., 76., 80., 80., 84., 84., 84., 84., 84., 84., 84.,
                84., 80., 76., 68., 64., 56., 52., 48., 48., 44., 44., 44., 40., 40., 36., 36.,
                36., 36., 36., 36., 36., 36., 36., 36., 36.,
            ]),
        }
    }
    pub fn at(ms: f32) -> Self {
        let f = ms * 0.015 + 2.;
        let u = f - 16.;
        let y = sample(u, &[237., 178., 124., 93., 78., 67., 62., 57., 62.]);
        let alpha = sample(u + 1., &[0., 0.07, 0.2, 0.35, 0.41]);
        if f >= 68. {
            return Self::idle(f - 68.);
        }
        let (outer, rim, rim_hole, hole) = {
            let b = (f - 28.) * 0.5;
            let outer = sample(
                u,
                &[
                    6., 21., 36., 44., 52., 56., 60., 64., 68., 72., 72., 72., 76., 76., 76., 76.,
                    80., 80., 84., 84., 84., 88., 88., 90., 92., 92., 92., 92., 92., 92., 94., 92.,
                    88., 84., 80., 76., 68., 64., 62., 60., 56., 56., 58., 60., 60., 62., 62., 64.,
                    64., 64., 68., 68., 68.,
                ],
            );
            let rim = sample(
                (f - 22.) * 0.5,
                &[
                    0., 19., 36., 45., 60., 69., 80., 84., 88., 88., 92., 92., 92., 88., 76., 68.,
                    60., 56., 52., 48., 46., 44., 44., 44.,
                ],
            );
            let rim_hole = sample(
                b,
                &[
                    0., 9., 39., 60., 72., 77., 81., 84., 84., 84., 80., 68., 56., 48., 44., 44.,
                    40., 38., 36., 36., 35.,
                ],
            );
            let hole = sample(
                b,
                &[
                    0., 0., 14., 30., 42., 53., 60., 64., 68., 68., 64., 54., 44., 40., 40., 40.,
                    36., 35., 34., 34., 35.,
                ],
            );
            (outer, rim, rim_hole, hole)
        };
        Self {
            y: y * 0.8,
            outer: outer * 0.8,
            rim: rim * 0.8,
            rim_hole: rim_hole * 0.8,
            hole: hole * 0.8,
            alpha,
        }
    }
}
impl Entrance {
    pub fn pulse_at(ms: f32) -> Self {
        let f = ms * 0.015 + 2.;
        let mut frame = Self::at(ms);
        frame.surface = sample(f - 10., &[0., 0.50, 1.]);
        frame.field_offset = 0.;
        frame.heading_y = 0.8
            * sample(
                f - 16.,
                &[296., 237., 182., 153., 138., 127., 121., 116., 115.],
            );
        frame.body_offset = 0.8 * sample(f - 16., &[46., 20., 10., 5., 3., 1., 0.]);
        frame.opacity = sample(f - 15., &[0., 0.12, 0.36, 0.8, 1.]);
        frame
    }
    pub fn field_pose(ms: f32) -> motion::Pose {
        let t = ms * 0.015 - 10.;
        let scale = sample(t, &[0.76, 0.82, 0.91, 0.955, 0.99, 1.]);
        let mut pose = motion::Pose::zoom(scale, sample(t, &[0., 0.25, 0.52, 0.84, 1.]));
        pose.y = 0.8 * sample(t, &[-78., -69., -31., -16., -5., -1., 0.]);
        pose
    }
}
impl<A> Phone<A> {
    pub fn search_pulse(&mut self, x: f32, pulse: Pulse, bg: Color) {
        let tint = bg.mix(self.accent, pulse.alpha);
        for (size, color) in [
            (pulse.outer, tint),
            (pulse.rim, self.accent),
            (pulse.rim_hole, tint),
            (pulse.hole, bg),
        ] {
            if size > 0. {
                self.commands.push(D::Ellipse {
                    bounds: rect(x - size / 2., pulse.y - size / 2., size, size),
                    color,
                });
            }
        }
    }
}

/// 298.133–298.600 s. Weather grows from 292 to 327 pixels as
/// the first row disappears. The Store and Office tiles linger below it.
pub const PULSE_EXIT_MS: f32 = 7000. / 15.;
pub fn pulse_exit(ms: f32, row: f32) -> motion::Pose {
    if ms >= PULSE_EXIT_MS {
        return motion::Pose::zoom(1.8, 0.);
    }
    const STILL: (u16, u8) = (1000, 100);
    const END: (u16, u8) = (1800, 0);
    const KEYS: &[(f32, [(u16, u8); 5])] = &[
        (0., [STILL; 5]),
        (4., [(1200, 100), (1110, 100), (1050, 100), STILL, STILL]),
        (
            8.,
            [
                (1470, 30),
                (1320, 62),
                (1260, 100),
                (1060, 100),
                (1020, 100),
            ],
        ),
        (
            12.,
            [END, (1470, 32), (1370, 100), (1080, 100), (1040, 100)],
        ),
        (16., [END, (1630, 6), (1460, 52), (1130, 100), (1090, 100)]),
        (20., [END, END, (1570, 20), (1210, 100), (1160, 100)]),
        (24., [END, END, END, (1480, 20), (1360, 30)]),
        (28., [END; 5]),
    ];
    motion::sample_rows(KEYS, ms, row)
}

/// First typed query in multiple_recording.mp4, 149.667 s. The field stays
/// put while a new surface wipes the prompt away from the bottom. The local
/// result row and the keyboard's prediction strip arrive on different frames.
#[derive(Clone, Copy, Debug)]
pub struct QueryFrame {
    pub prompt_height: f32,
    pub results: bool,
    pub suggestions: bool,
    pub feedback: motion::Pose,
}
impl QueryFrame {
    pub const DURATION: f64 = 14000. / 15.;
    pub fn at(ms: f64, field_top: f32) -> Self {
        let f = (ms * 0.015) as f32;
        Self {
            prompt_height: field_top.max(0.)
                * sample(f, &[348., 348., 348., 288., 241., 200., 32., 0.])
                / 348.,
            results: f >= 12.,
            suggestions: f >= 14.,
            // The border peeks out at y=346 on frame 28 (150.067 s).
            // The field occludes the glyph until the next sample.
            feedback: motion::Pose {
                y: sample(f - 5., &[37., 34., 2., 1., 0.]) * 0.8,
                ..motion::Pose::fade(sample(f - 5., &[0., 1.]))
            },
        }
    }
}

/// 15 Hz projection samples. Anchor the first launch to 171.867 seconds,
/// the subsequent pulse to 298.133 seconds. The left SIM symbol lingers
/// after the time and battery clear the top edge.
pub const STATUS_EXIT_MS: f32 = 2000.;
pub fn status_exit(age: f32, pulse: bool) -> StatusOffsets {
    let f = age * 0.015;
    let [sim, battery, time] = if pulse {
        [
            sample(f - 20., &[0., 0., -1., -1., -2., -3., -4., -9., -17., -24.]),
            sample(f - 11., &[0., -1., -4., -14., -24.]),
            sample(f - 10., &[0., -1., -3., -12., -24.]),
        ]
    } else {
        [
            sample(f - 22., &[0., -1., -1., -2., -4., -7., -12., -16., -24.]),
            sample(f - 9., &[0., -1., -1., -3., -5., -10., -24.]),
            sample(f - 7., &[0., -1., -2., -3., -5., -9., -16., -24.]),
        ]
    };
    StatusOffsets {
        sim: sim * 0.8,
        battery: battery * 0.8,
        time: time * 0.8,
    }
}

/// Return from results at 169.467 s. The clock follows the battery by
/// one sample, with a smaller overshoot. The SIM symbol appears first.
pub fn status_return(age: f32) -> Option<StatusOffsets> {
    let f = age * 0.015;
    (f >= 1.99).then(|| StatusOffsets {
        sim: sample(f - 2., &[2., 1., 0.]) * 0.8,
        battery: sample(f - 7., &[-24., -16., -4., 8., 1., 0.]) * 0.8,
        time: sample(f - 8., &[-24., -15., -3., 4., 1., 0.]) * 0.8,
    })
}

/// Shared menu and sound commands settle independently of the prompt text.
/// The two launch styles use different vertical approaches to the same edge.
pub fn command_pose(age: f32, pulse: bool) -> motion::Pose {
    let f = age * 0.015;
    let (dy, alpha) = if pulse {
        (
            sample(f - 13., &[40., 26., 12., 6., 3., 2., 2., 0.]),
            sample(f - 13., &[0., 0.22, 0.69, 0.86, 0.94, 0.98, 0.98, 1.]),
        )
    } else {
        (
            sample(f - 13., &[3., 2., 3., 5., 4., 3., 2., 1., 0.]),
            sample(f - 12., &[0., 0.26, 0.60, 0.78, 0.87, 0.87, 0.95, 0.99, 1.]),
        )
    };
    motion::Pose {
        y: dy * 0.8,
        ..motion::Pose::fade(alpha)
    }
}
impl<A> Phone<A> {
    pub fn finder_hamburger(&mut self, pose: motion::Pose, ink: Color, menu: A) {
        if pose.alpha <= 0. {
            return;
        }
        let y = 24.8 + pose.y;
        for i in 0..3 {
            self.fill(
                rect(20., y + i as f32 * 4., 16., 1.),
                ink.opacity(pose.alpha),
            );
        }
        self.target(rect(4., 8. + pose.y, 48., 48.), "Search menu", menu);
    }
    pub fn finder_commands(
        &mut self,
        width: f32,
        pose: motion::Pose,
        ink: Color,
        menu: A,
        sound: A,
    ) {
        if pose.alpha <= 0. {
            return;
        }
        self.finder_hamburger(pose, ink, menu);
        let y = 24.8 + pose.y;
        let color = ink.opacity(pose.alpha * 0.72);
        let x = width - 24.;
        for (dx, dy) in [(0., 5.), (5., 10.), (12., 8.)] {
            self.commands.push(D::Outline {
                bounds: rect(x + dx - 3.6, y + dy - 1.6, 4.4, 3.2),
                radius: 1.6,
                width: 1.,
                color,
            });
            self.line(
                [x + dx + 0.8, y + dy],
                [x + dx + 0.8, y + dy - 9.],
                1.,
                color,
            );
        }
        self.line([x + 0.8, y - 4.], [x + 3.6, y - 0.8], 1., color);
        self.line([x + 5.8, y + 1.], [x + 12.8, y - 1.], 1., color);
        self.target(
            rect(width - 53., 8. + pose.y, 53., 48.),
            "Sound settings",
            sound,
        );
    }
}

impl<A> Phone<A> {
    /// Feedback marker docked to the search field, including when the
    /// field switches sides during keyboard repositioning.
    pub fn finder_feedback(&mut self, field: Rect, pose: motion::Pose, light: bool) {
        if pose.alpha <= 0. {
            return;
        }
        let x = field.x + field.width - 26.4;
        let y = field.y - 29.6 + pose.y;
        let tab = rect(x, y, 26.4, 29.6);
        self.fill(
            tab,
            if light {
                Color(239, 239, 239, 255)
            } else {
                Color(48, 48, 48, 255)
            }
            .opacity(pose.alpha),
        );
        let border = Color(152, 152, 152, 255).opacity(pose.alpha);
        self.line([x, y], [x + 26.4, y], 0.8, border);
        self.line([x, y], [x, y + 29.6], 0.8, border);
        let blue = Color(0, 115, 197, 255).opacity(pose.alpha);
        self.fill(rect(x + 7.6, y + 9.6, 15.2, 9.6), blue);
        for i in 0..5 {
            let d = i as f32 * 0.8;
            self.fill(rect(x + 14.4 + d, y + 19.2, 4.8 - d, 0.8 + d), blue);
        }
    }

    /// The phone Search glyph has its handle on the lower left.
    /// The query field uses half the result glyph's dimensions.
    pub fn finder_lens(&mut self, center: [f32; 2], radius: f32, ink: Color) {
        let [x, y] = center;
        let width = radius * 0.18;
        self.commands.push(D::Outline {
            bounds: rect(x - radius, y - radius, radius * 2., radius * 2.),
            radius,
            width,
            color: ink,
        });
        self.line(
            [x - 0.72 * radius, y + 0.72 * radius],
            [x - 2.04 * radius, y + 2.04 * radius],
            width,
            ink,
        );
    }

    pub fn finder_web_result(&mut self, row: Rect, query: &str, ink: Color) {
        let y = row.y;
        self.finder_lens([36.8, y + 25.2], 10., ink);
        let label = query.to_lowercase();
        self.text(
            rect(60., y + 12.2, row.width - 72., 27.),
            &label,
            15.,
            ink,
            0,
        );
        self.text(
            rect(60., y + 35.2, row.width - 72., 23.),
            "Search the web",
            13.,
            ink.opacity(0.7),
            0,
        );
    }
}
