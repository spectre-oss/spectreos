// SPDX-License-Identifier: GPL-3.0-only
use super::*;

pub const HEIGHT: usize = 1178;
pub const COUNT: usize = 11;
const BG: Color = Color(11, 16, 23, 255);
const CARDS: Color = Color(24, 32, 44, 255);
const WHITE: Color = Color(239, 244, 249, 255);
const DIM: Color = Color(163, 178, 199, 255);
const GREEN: Color = Color(108, 233, 196, 255);
const BLUE: Color = Color(132, 192, 255, 255);
const LILAC: Color = Color(195, 164, 255, 255);
const GOLD: Color = Color(255, 193, 113, 255);
const TESTS: [(&str, &str, Color); COUNT] = [
    ("Touchscreen", "Trace the dots", GREEN),
    ("Power key", "Sleep and wake", BLUE),
    ("Colors", "Inspect RGB", LILAC),
    ("Backlight", "Check brightness", GOLD),
    ("Display", "Check DSI mode", BLUE),
    ("Panel", "Check errors", GREEN),
    ("Input devices", "List bindings", GOLD),
    ("Storage", "Check isolation", LILAC),
    ("Kernel", "Verify release", GREEN),
    ("Contrast", "Inspect grays", BLUE),
    ("Torch", "Test rear LED", GOLD),
];

fn label(f: &mut bhoo::Frame, x: f32, y: f32, s: &str, size: f32, c: Color) {
    f.styled_text(
        Rect {
            x,
            y,
            width: 340. - x,
            height: 24.,
        },
        s,
        c,
        bhoo::TextStyle {
            size,
            weight: if c == DIM { 400 } else { 700 },
            ..Default::default()
        },
    );
}
fn rect(f: &mut bhoo::Frame, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
    f.replay_paint(&[DrawCommand::RoundedRect {
        bounds: Rect {
            x,
            y,
            width: w,
            height: h,
        },
        radius: r,
        color: c,
    }]);
}
fn icon(f: &mut bhoo::Frame, i: usize, x: f32, y: f32, c: Color) {
    let line = |f: &mut bhoo::Frame, ax: f32, ay: f32, bx: f32, by: f32| {
        let n = ((bx - ax).abs() + (by - ay).abs()).ceil() as usize + 1;
        for k in 0..=n {
            let t = k as f32 / n as f32;
            rect(
                f,
                x + ax + (bx - ax) * t - 1.2,
                y + ay + (by - ay) * t - 1.2,
                2.4,
                2.4,
                1.2,
                c,
            );
        }
    };
    let ring = |f: &mut bhoo::Frame, a: f32, b: f32, r: f32, gap: f32| {
        for k in 0..96 {
            let t = gap + (std::f32::consts::TAU - 2. * gap) * k as f32 / 95.;
            rect(
                f,
                x + a + r * t.sin() - 1.2,
                y + b - r * t.cos() - 1.2,
                2.4,
                2.4,
                1.2,
                c,
            );
        }
    };
    let outline = |f: &mut bhoo::Frame, a: f32, b: f32, w: f32, h: f32| {
        rect(f, x + a, y + b, w, h, 4., c);
        rect(f, x + a + 2., y + b + 2., w - 4., h - 4., 2., CARDS);
    };
    match i {
        0 => {
            ring(f, 16., 16., 14., 0.);
            ring(f, 16., 16., 8., 0.);
            rect(f, x + 13., y + 13., 6., 6., 3., c);
        }
        1 => {
            ring(f, 16., 17., 13., 0.56);
            line(f, 16., 1., 16., 16.);
        }
        2 => {
            for (a, b, col) in [(16., 9., LILAC), (9., 21., BLUE), (23., 21., GREEN)] {
                rect(f, x + a - 8., y + b - 8., 16., 16., 8., col);
            }
        }
        3 => {
            ring(f, 16., 16., 7., 0.);
            for k in 0..8 {
                let t = k as f32 * std::f32::consts::FRAC_PI_4;
                line(
                    f,
                    16. + 12. * t.sin(),
                    16. + 12. * t.cos(),
                    16. + 16. * t.sin(),
                    16. + 16. * t.cos(),
                );
            }
        }
        4 => {
            outline(f, 5., 0., 22., 32.);
            line(f, 13., 27., 19., 27.);
        }
        5 => {
            outline(f, 0., 4., 32., 24.);
            line(f, 5., 16., 11., 16.);
            line(f, 11., 16., 14., 10.);
            line(f, 14., 10., 18., 22.);
            line(f, 18., 22., 21., 16.);
            line(f, 21., 16., 27., 16.);
        }
        6 => {
            for j in 0..3 {
                let b = 6. + 10. * j as f32;
                line(f, 1., b, 31., b);
                rect(f, x + 6. + (j % 2) as f32 * 12., y + b - 4., 6., 8., 2., c);
            }
        }
        7 => {
            for b in [3., 18.] {
                outline(f, 1., b, 30., 12.);
                rect(f, x + 24., y + b + 4., 4., 4., 2., c);
            }
        }
        8 => {
            outline(f, 5., 5., 22., 22.);
            outline(f, 11., 11., 10., 10.);
            for a in [10., 16., 22.] {
                for b in [1., 27.] {
                    line(f, a, b, a, b + 4.);
                    line(f, b, a, b + 4., a);
                }
            }
        }
        10 => {
            outline(f, 10., 14., 12., 16.);
            outline(f, 6., 7., 20., 7.);
            for a in [9., 16., 23.] {
                line(f, a, 1., a, 3.);
            }
        }
        _ => {
            ring(f, 16., 16., 14., 0.);
            for j in -12..=12 {
                let w = (169. - (j * j) as f32).sqrt();
                rect(f, x + 16., y + 16. + j as f32, w, 1., 0., c);
            }
        }
    }
}

fn details(i: usize, report: &str) -> Vec<String> {
    let get = |key: &str| {
        report
            .lines()
            .find_map(|s| s.strip_prefix(key))
            .unwrap_or("Unavailable")
    };
    match i {
        1 => vec![
            "Tap Power to sleep or wake.".into(),
            "Hold 0.5 s to select or go back.".into(),
            "Hold 1.5 s for the power menu.".into(),
        ],
        2 | 9 => vec![
            "Tap to cycle full-screen samples.".into(),
            "After the last sample, tap to return.".into(),
        ],
        3 => vec![
            format!("Requested   {}", get("brightness=")),
            format!(
                "Actual   {} / {}",
                get("actual_brightness="),
                get("max_brightness=")
            ),
        ],
        4 => vec![
            format!("DSI   {}", get("status=")),
            get("drm_configured=").replace(',', "  "),
            format!("Active   {}", get("drm_active=")),
        ],
        5 => vec![
            format!("DCS failures   {}", get("dcs_failures=")),
            format!("Prepare failures   {}", get("prepare_failures=")),
        ],
        6 => report
            .lines()
            .filter_map(|s| s.strip_prefix("input=").map(String::from))
            .collect(),
        7 => ["ufshc@1d84000=", "mmc@7c4000=", "mmc@8804000="]
            .iter()
            .map(|k| format!("{}   {}", k.trim_end_matches('='), get(k)))
            .collect(),
        _ => vec![
            report.lines().nth(1).unwrap_or("Unavailable").to_owned(),
            "google,sunfish   /   SM7150".into(),
        ],
    }
}

fn touch_intro(f: &mut bhoo::Frame) {
    label(f, 48., 16., "Touchscreen", 18., WHITE);
    label(f, 270., 16., "All tests", 15., GREEN);
    rect(f, 20., 60., 320., 1., 0., CARDS);
    label(f, 20., 97., "Trace the dots", 28., WHITE);
    label(
        f,
        20.,
        145.,
        "Follow all four edges with one finger.",
        16.,
        DIM,
    );
    label(f, 20., 171., "Then draw both diagonals.", 16., DIM);
    label(f, 20., 197., "Look for gaps in the mint trail.", 16., DIM);
    rect(f, 20., 257., 320., 221., 20., CARDS);
    rect(f, 132., 275., 96., 185., 15., DIM);
    rect(f, 134., 277., 92., 181., 13., BG);
    for j in 0..=20 {
        let t = j as f32 / 20.;
        for x in [142., 218., 142. + 76. * t, 218. - 76. * t] {
            rect(
                f,
                x - 1.6,
                287. + 160. * t - 1.6,
                3.2,
                3.2,
                1.6,
                if j < 10 && x == 142. { GREEN } else { DIM },
            );
        }
    }
    for j in 1..10 {
        for y in [287., 447.] {
            rect(f, 140.4 + 7.6 * j as f32, y - 1.6, 3.2, 3.2, 1.6, DIM);
        }
    }
    rect(f, 140., 285., 4., 75., 2., GREEN);
    rect(f, 136., 354., 12., 12., 6., GREEN);
    label(
        f,
        20.,
        514.,
        "Hold Power for 0.5 s to exit.",
        16.,
        WHITE,
    );
    rect(f, 20., 572., 320., 56., 18., GREEN);
    label(f, 159., 588., "Start", 18., BG);
}

pub fn paint(f: &mut bhoo::Frame, report: &str, detail: Option<usize>, list: bool) {
    f.clear(BG);
    if let Some(i) = detail {
        if i == 0 {
            return touch_intro(f);
        }
        let (name, _, accent) = TESTS[i];
        label(f, 20., 52., "<   All tests", 16., GREEN);
        label(f, 20., 107., name, 29., WHITE);
        if i == 10 {
            label(f, 20., 151., "REAR LED", 12., GOLD);
            label(f, 20., 210., "Point the light away from your eyes.", 15., WHITE);
            label(f, 20., 247., "The torch turns off after 3 seconds.", 15., DIM);
            label(f, 20., 284., "Tap again to stop early.", 15., DIM);
            rect(f, 20., 360., 320., 60., 18., CARDS);
            label(f, 57., 378., "Test torch / Stop", 18., WHITE);
            label(f, 20., 454., "Amber means on. Red means error.", 15., DIM);
            return;
        }
        label(
            f,
            20.,
            151.,
            if matches!(i, 0 | 1 | 2 | 9) {
                "INTERACTIVE"
            } else {
                "BOOT INVENTORY"
            },
            12.,
            accent,
        );
        let lines = details(i, report);
        if lines.is_empty() {
            label(f, 20., 205., "No devices reported", 16., DIM);
        }
        for (n, s) in lines.iter().enumerate() {
            label(f, 20., 205. + n as f32 * 36., s, 16., WHITE);
        }
        if i == 2 || i == 9 {
            for j in 0..5 {
                rect(f, 20. + 64. * j as f32, 308., 64., 320., 0., sample(i, j));
            }
        }
        return;
    }
    // Leave the camera cutout clear beside the app name.
    label(f, 48., 16., "SpectreOS Lab", 15., WHITE);
    label(f, 218., 16., "Pixel 4a", 14., DIM);
    // The button shows the layout it will switch to.
    rect(f, 300., 6., 44., 44., 22., CARDS);
    if list {
        for a in [312., 324.] {
            for b in [18., 30.] {
                rect(f, a, b, 8., 8., 2., GREEN);
            }
        }
    } else {
        for b in [20., 27., 34.] {
            rect(f, 311., b, 3., 3., 1., GREEN);
            rect(f, 317., b, 16., 3., 1., GREEN);
        }
    }
    label(f, 18., 58., "Hardware tests", 27., WHITE);
    label(f, 283., 60., &format!("{COUNT} tests"), 13., DIM);
    for (i, (name, hint, accent)) in TESTS.iter().copied().enumerate() {
        if list {
            let y = 106. + 60. * i as f32;
            rect(f, 16., y, 328., 54., 13., CARDS);
            icon(f, i, 30., y + 11., accent);
            label(f, 77., y + 5., name, 16., WHITE);
            label(f, 77., y + 25., hint, 12., DIM);
            for j in 0..=7 {
                let t = j as f32;
                rect(f, 312. + t, y + 21. + t, 2., 2., 1., DIM);
                rect(f, 312. + t, y + 35. - t, 2., 2., 1., DIM);
            }
            continue;
        }
        let x = 16. + 170. * (i % 2) as f32;
        let y = 106. + 176. * (i / 2) as f32;
        rect(f, x, y, 158., 164., 20., CARDS);
        icon(f, i, x + 17., y + 19., accent);
        label(f, x + 120., y + 14., &format!("{:02}", i + 1), 12., DIM);
        label(f, x + 15., y + 94., name, 17., WHITE);
        label(f, x + 15., y + 121., hint, 13., DIM);
    }
}

fn sample(i: usize, j: usize) -> Color {
    if i == 2 {
        [
            Color(255, 0, 0, 255),
            Color(0, 255, 0, 255),
            Color(0, 0, 255, 255),
            WHITE,
            Color(0, 0, 0, 255),
        ][j]
    } else {
        let a = [0, 64, 128, 192, 255][j];
        Color(a, a, a, 255)
    }
}

pub fn power_menu(f: &mut bhoo::Frame) {
    f.clear(BG);
    label(f, 32., 146., "SpectreOS Lab", 15., GREEN);
    label(f, 32., 194., "Power menu", 32., WHITE);
    label(f, 32., 230., "Leaving Lab clears temporary files.", 15., DIM);
    for (i, (name, color)) in [
        ("Cancel", GREEN),
        ("Restart", WHITE),
        ("Go to Fastboot", BLUE),
        ("Power off", GOLD),
    ].iter().enumerate() {
        let y = 270. + 78. * i as f32;
        rect(f, 32., y, 296., 64., 16., CARDS);
        label(f, 58., y + 40., name, 20., *color);
    }
    label(f, 32., 625., "Volume moves the highlight.", 15., DIM);
    label(f, 32., 651., "Tap an option or hold Power for 0.5 s.", 15., DIM);
}
