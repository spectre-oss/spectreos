// SPDX-License-Identifier: GPL-3.0-only
//! Beryllium (Poco F1, 1080x2246 @ 3x) SpectreOS Lab launcher layout.
use super::*;

pub const HEIGHT: usize = 1720;
pub const COUNT: usize = 17;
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
    ("IR sensor", "OV7251 & LED", GREEN),
    ("Bluetooth", "Scan WCN3990", BLUE),
    ("Wi-Fi", "ath10k & regdb", LILAC),
    ("Proximity", "SLPI / IIO check", GOLD),
    ("Fingerprint", "QSEECOM TEE", BLUE),
    ("NFC", "Controller check", LILAC),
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
        11 => {
            ring(f, 16., 16., 12., 0.);
            ring(f, 16., 16., 5., 0.);
            rect(f, x + 23., y + 3., 6., 6., 3., GOLD);
        }
        12 => {
            line(f, 16., 2., 16., 30.);
            line(f, 16., 2., 25., 10.);
            line(f, 25., 10., 7., 22.);
            line(f, 16., 30., 25., 22.);
            line(f, 25., 22., 7., 10.);
        }
        13 => {
            ring(f, 16., 24., 18., 0.85);
            ring(f, 16., 24., 11., 0.85);
            rect(f, x + 13., y + 21., 6., 6., 3., c);
        }
        14 => {
            outline(f, 4., 4., 24., 24.);
            line(f, 16., 10., 16., 22.);
            line(f, 10., 16., 22., 16.);
        }
        15 => {
            for r in [14., 10., 6.] {
                ring(f, 16., 16., r, 0.7);
            }
            rect(f, x + 14., y + 14., 4., 4., 2., c);
        }
        16 => {
            outline(f, 3., 6., 26., 20.);
            line(f, 10., 11., 22., 21.);
            line(f, 22., 11., 10., 21.);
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
            "Auto-blanks after 120 s idle.".into(),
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
            format!("Panel   Tianma NT36672A"),
            format!("DCS failures   {}", get("dcs_failures=")),
            format!("Prepare failures   {}", get("prepare_failures=")),
        ],
        6 => report
            .lines()
            .filter_map(|s| s.strip_prefix("input=").map(String::from))
            .collect(),
        7 => ["ufshc@1d84000=", "phy@1d87000=", "mmc@8804000="]
            .iter()
            .map(|k| format!("{}   {}", k.trim_end_matches('='), get(k)))
            .collect(),
        11 => vec![
            format!("Camera   {}", get("ir_cam=")),
            format!("IR LED   {}", get("ir_led=")),
            format!("Last     {}", get("ir_last=")),
        ],
        12 => {
            let mut out = vec![
                format!("HCI      {}", get("bt_hci=")),
                format!("FW       {}", get("bt_fw=")),
                format!("Scan     {}", get("bt_scan=")),
            ];
            for dev in report.lines().filter_map(|s| s.strip_prefix("bt_dev=")).take(6) {
                out.push(dev.to_owned());
            }
            out
        }
        13 => vec![
            format!("Driver   {}", get("wifi_drv=")),
            format!("Iface    {}", get("wifi_iface=")),
            format!("RegDB    {}", get("wifi_regdb=")),
            "RF requires mss_pil + wlanmdsp.mbn".into(),
            "in full Stage-4 SpectreOS boot.".into(),
        ],
        14 => vec![
            format!("SLPI     {}", get("prox_slpi=")),
            format!("State    {}", get("prox_state=")),
            format!("Raw      {}", get("prox_raw=")),
            format!("Light    {}", get("prox_lux=")),
            format!("Last     {}", get("prox_last=")),
        ],
        15 => vec![
            format!("TEE      {}", get("fp_tee=")),
            format!("TZ KM    {}", get("fp_km=")),
            format!("GPIO     {}", get("fp_gpio=")),
            format!("Sensor   {}", get("fp_sensor=")),
            format!("Last     {}", get("fp_last=")),
        ],
        16 => vec![
            format!("Status   {}", get("nfc_status=")),
            "Poco F1 hardware ships without an".into(),
            "NFC controller (no DT/I2C node).".into(),
        ],
        _ => vec![
            report.lines().nth(1).unwrap_or("Unavailable").to_owned(),
            "xiaomi,beryllium-tianma / SDM845".into(),
        ],
    }
}

fn touch_intro(f: &mut bhoo::Frame) {
    label(f, 48., 32., "Touchscreen", 18., WHITE);
    label(f, 270., 32., "All tests", 15., GREEN);
    rect(f, 20., 76., 320., 1., 0., CARDS);
    label(f, 20., 113., "Trace the dots", 28., WHITE);
    label(
        f,
        20.,
        161.,
        "Follow all four edges with one finger.",
        16.,
        DIM,
    );
    label(f, 20., 187., "Then draw both diagonals.", 16., DIM);
    label(f, 20., 213., "Look for gaps in the mint trail.", 16., DIM);
    rect(f, 20., 273., 320., 221., 20., CARDS);
    rect(f, 132., 291., 96., 185., 15., DIM);
    rect(f, 134., 293., 92., 181., 13., BG);
    for j in 0..=20 {
        let t = j as f32 / 20.;
        for x in [142., 218., 142. + 76. * t, 218. - 76. * t] {
            rect(
                f,
                x - 1.6,
                303. + 160. * t - 1.6,
                3.2,
                3.2,
                1.6,
                if j < 10 && x == 142. { GREEN } else { DIM },
            );
        }
    }
    for j in 1..10 {
        for y in [303., 463.] {
            rect(f, 140.4 + 7.6 * j as f32, y - 1.6, 3.2, 3.2, 1.6, DIM);
        }
    }
    rect(f, 140., 301., 4., 75., 2., GREEN);
    rect(f, 136., 370., 12., 12., 6., GREEN);
    label(f, 20., 530., "Hold Power for 0.5 s to exit.", 16., WHITE);
    rect(f, 20., 590., 320., 56., 18., GREEN);
    label(f, 159., 606., "Start", 18., BG);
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
            rect(f, 20., 370., 320., 60., 18., CARDS);
            label(f, 57., 388., "Test torch / Stop", 18., WHITE);
            label(f, 20., 464., "Amber means on. Red means error.", 15., DIM);
            return;
        }
        if i == 11 {
            label(f, 20., 151., "INTERACTIVE · OV7251 + LM3644", 12., GREEN);
            let lines = details(i, report);
            for (n, s) in lines.iter().enumerate() {
                label(f, 20., 184. + n as f32 * 28., s, 14., WHITE);
            }
            rect(f, 20., 280., 154., 52., 14., GREEN);
            label(f, 36., 294., "Capture IR frame", 14., BG);
            rect(f, 186., 280., 154., 52., 14., GOLD);
            label(f, 204., 294., "IR + 200 ms LED", 14., BG);
            rect(f, 20., 360., 320., 240., 12., CARDS);
            label(f, 92., 468., "IR preview (640x480)", 14., DIM);
            label(f, 20., 616., "Bounded 200 ms pulse auto-offs.", 13., DIM);
            return;
        }
        if i == 12 {
            label(f, 20., 151., "INTERACTIVE · WCN3990 MGMT", 12., BLUE);
            let lines = details(i, report);
            for (n, s) in lines.iter().take(3).enumerate() {
                label(f, 20., 184. + n as f32 * 28., s, 14., WHITE);
            }
            rect(f, 20., 280., 320., 56., 16., BLUE);
            label(f, 98., 296., "Scan BT / BLE (5 s)", 17., BG);
            if lines.len() == 3 {
                label(f, 20., 362., "Tap Scan to discover nearby devices.", 14., DIM);
            }
            for (n, s) in lines.iter().skip(3).enumerate() {
                label(f, 20., 360. + n as f32 * 34., s, 13., WHITE);
            }
            return;
        }
        if i == 14 {
            label(f, 20., 151., "INTERACTIVE · SLPI QRTR 400", 12., GREEN);
            let lines = details(i, report);
            for (n, s) in lines.iter().enumerate() {
                label(f, 20., 188. + n as f32 * 28., s, 14., WHITE);
            }
            rect(f, 20., 340., 320., 56., 16., GREEN);
            label(f, 78., 356., "Read Proximity (5 s)", 17., BG);
            label(f, 20., 420., "Wave hand over earpiece while reading.", 14., DIM);
            return;
        }
        if i == 15 {
            label(f, 20., 151., "INTERACTIVE · QSEECOM + GPIO", 12., BLUE);
            let lines = details(i, report);
            for (n, s) in lines.iter().enumerate() {
                label(f, 20., 188. + n as f32 * 28., s, 14., WHITE);
            }
            rect(f, 20., 340., 320., 56., 16., BLUE);
            label(f, 66., 356., "Probe TEE + Sensor GPIO", 17., BG);
            label(f, 20., 420., "Checks TZ Keymaster, TLMM 94/37/121,", 13., DIM);
            label(f, 20., 442., "and gfdip TA (if blob is bundled).", 13., DIM);
            return;
        }
        label(
            f,
            20.,
            151.,
            if matches!(i, 0 | 1 | 2 | 9) {
                "INTERACTIVE"
            } else if i == 16 {
                "HARDWARE CHECK"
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
    // Keep top notch clear above the header.
    label(f, 20., 32., "SpectreOS Lab", 15., WHITE);
    label(f, 218., 32., "Poco F1", 14., DIM);
    rect(f, 300., 26., 44., 44., 22., CARDS);
    if list {
        for a in [312., 324.] {
            for b in [38., 50.] {
                rect(f, a, b, 8., 8., 2., GREEN);
            }
        }
    } else {
        for b in [40., 47., 54.] {
            rect(f, 311., b, 3., 3., 1., GREEN);
            rect(f, 317., b, 16., 3., 1., GREEN);
        }
    }
    label(f, 18., 76., "Hardware tests", 27., WHITE);
    label(f, 283., 78., &format!("{COUNT} tests"), 13., DIM);
    for (i, (name, hint, accent)) in TESTS.iter().copied().enumerate() {
        if list {
            let y = 122. + 56. * i as f32;
            rect(f, 16., y, 328., 50., 13., CARDS);
            icon(f, i, 30., y + 9., accent);
            label(f, 77., y + 4., name, 16., WHITE);
            label(f, 77., y + 23., hint, 12., DIM);
            for j in 0..=7 {
                let t = j as f32;
                rect(f, 312. + t, y + 19. + t, 2., 2., 1., DIM);
                rect(f, 312. + t, y + 33. - t, 2., 2., 1., DIM);
            }
            continue;
        }
        let x = 16. + 170. * (i % 2) as f32;
        let y = 122. + 176. * (i / 2) as f32;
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
    ]
    .iter()
    .enumerate()
    {
        let y = 270. + 78. * i as f32;
        rect(f, 32., y, 296., 64., 16., CARDS);
        label(f, 58., y + 20., name, 20., *color);
    }
    label(f, 32., 625., "Volume moves the highlight.", 15., DIM);
    label(f, 32., 651., "Tap an option or hold Power for 0.5 s.", 15., DIM);
}
