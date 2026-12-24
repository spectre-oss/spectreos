// SPDX-License-Identifier: GPL-3.0-only
//! Shared view for Xiaomi Poco F1 (beryllium) Lab UI. No USB side effects.
use bhoo::{Color, DrawCommand, Frame, Rect, TextStyle};

pub enum View<'a> {
    Device {
        kernel: &'a str,
        connectors: &'a [&'a str],
        inputs: &'a [&'a str],
    },
}

const INK: Color = Color(239, 244, 249, 255);
const MUTED: Color = Color(161, 181, 202, 255);
const MINT: Color = Color(108, 233, 196, 255);
const PANEL: Color = Color(25, 37, 52, 255);
const LINE: Color = Color(48, 62, 80, 255);

fn block(f: &mut Frame<'_>, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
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

fn text(f: &mut Frame<'_>, x: f32, y: f32, w: f32, label: &str, size: f32, color: Color) {
    f.styled_text(
        Rect {
            x,
            y,
            width: w,
            height: 24.,
        },
        label,
        color,
        TextStyle {
            size,
            weight: if color == MUTED { 400 } else { 700 },
            ..Default::default()
        },
    );
}

fn field<'a>(lines: &[&'a str], key: &str) -> Option<&'a str> {
    let mut values = lines.iter().filter_map(|s| s.strip_prefix(key));
    let first = values.next()?;
    values.next().is_none().then_some(first)
}

fn display_mode(value: Option<&str>) -> String {
    let Some(value) = value else {
        return "Unknown".into();
    };
    if value == "none" {
        return "None".into();
    }
    let mut parts = value.split(',');
    let size = parts.next().unwrap();
    let hz = parts.next().unwrap_or("").trim_end_matches("Hz");
    format!("{}   /   {} Hz", size.replace('x', " × "), hz)
}

pub fn draw(frame: &mut Frame<'_>, view: View<'_>) {
    frame.clear(Color(12, 20, 31, 255));
    // Leave top notch clear.
    text(frame, 24., 66., 310., "SpectreOS Lab", 31., INK);
    let View::Device {
        kernel,
        connectors,
        inputs,
    } = view;
    text(
        frame,
        25.,
        101.,
        310.,
        "Poco F1    /    beryllium",
        15.,
        MUTED,
    );
    block(frame, 20., 151., 320., 230., 19., PANEL);
    text(frame, 38., 167., 155., "Display", 19., INK);
    let status = match field(connectors, "drm_active=") {
        Some("1") => "Active",
        Some("0") => "Inactive",
        _ => "Unknown",
    };
    text(
        frame,
        253.,
        167.,
        79.,
        status,
        14.,
        if status == "Active" { MINT } else { MUTED },
    );
    block(frame, 38., 207., 284., 1., 0., LINE);
    text(frame, 38., 219., 284., "Configured mode", 13., MUTED);
    text(
        frame,
        38.,
        249.,
        284.,
        &display_mode(field(connectors, "drm_configured=")),
        22.,
        INK,
    );
    text(frame, 38., 295., 284., "Cached modes", 13., MUTED);
    text(
        frame,
        38.,
        320.,
        284.,
        field(connectors, "drm_mode_count=").unwrap_or("Unknown"),
        17.,
        INK,
    );
    if let Some(id) = field(connectors, "drm_dsi=").and_then(|v| v.split(',').nth(1)) {
        text(
            frame,
            194.,
            320.,
            130.,
            &format!("DSI   /   ID {id}"),
            14.,
            MUTED,
        );
    }
    block(frame, 20., 397., 320., 219., 19., PANEL);
    text(frame, 38., 413., 208., "Input devices", 19., INK);
    text(frame, 288., 413., 40., &inputs.len().to_string(), 16., MINT);
    block(frame, 38., 451., 284., 1., 0., LINE);
    if inputs.is_empty() {
        text(frame, 38., 465., 280., "None reported", 15., MUTED);
    }
    for (i, item) in inputs.iter().take(4).enumerate() {
        let y = 465. + i as f32 * 35.;
        block(frame, 39., y + 9., 6., 6., 3., MINT);
        let more = format!("{} more devices", inputs.len().saturating_sub(3));
        text(
            frame,
            58.,
            y,
            260.,
            if i == 3 && inputs.len() > 4 {
                &more
            } else {
                item
            },
            15.,
            INK,
        );
    }
    text(frame, 24., 635., 310., "Kernel release", 13., MUTED);
    text(frame, 24., 661., 310., kernel, 16., INK);
    block(frame, 24., 705., 312., 1., 0., LINE);
    text(
        frame,
        24.,
        715.,
        300.,
        "RAM session    /    CPU rendering",
        13.,
        MUTED,
    );
}
