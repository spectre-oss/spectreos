//! Shared view for the device and a host utility. No USB side effects.
use bhoo::Frame;

pub struct FastbootInfo<'a> {
    pub product: &'a str,
    pub is_userspace: &'a str,
    pub unlocked: &'a str,
}

/// Only classifies getvar replies. Never authorizes a boot.
pub fn identify(devices: &[FastbootInfo<'_>]) -> &'static str {
    match devices {
        [] => "No device",
        [d] if d.product != "sunfish" => "Unknown or unsupported product",
        [d] if d.is_userspace != "no" => "Bootloader mode unconfirmed",
        [d] if d.unlocked != "yes" => "Unlock state unconfirmed or locked",
        [_] => "Pixel 4a detected",
        _ => "Multiple devices",
    }
}

pub enum View<'a> {
    Device {
        kernel: &'a str,
        connectors: &'a [&'a str],
        inputs: &'a [&'a str],
    },
    Host(&'a [FastbootInfo<'a>]),
}

use bhoo::{Color, DrawCommand, Rect, TextStyle};

const INK: Color = Color(239, 244, 249, 255);
const MUTED: Color = Color(161, 181, 202, 255);
const MINT: Color = Color(108, 233, 196, 255);
const PANEL: Color = Color(25, 37, 52, 255);
const LINE: Color = Color(48, 62, 80, 255);

fn block(
    frame: &mut Frame<'_>,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    radius: f32,
    color: Color,
) {
    frame.replay_paint(&[DrawCommand::RoundedRect {
        bounds: Rect {
            x,
            y,
            width,
            height,
        },
        radius,
        color,
    }]);
}

fn text(frame: &mut Frame<'_>, x: f32, y: f32, width: f32, label: &str, size: f32, color: Color) {
    frame.styled_text(
        Rect {
            x,
            y,
            width,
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

fn state(lines: &[&str]) -> &'static str {
    match field(lines, "drm_active=") {
        Some("1") => "Active",
        Some("0") => "Inactive",
        _ => "Unknown",
    }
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
    // Leave the upper-left corner free for the Sunfish camera cutout.
    text(frame, 24., 66., 310., "SpectreOS Lab", 31., INK);
    match view {
        View::Device {
            kernel,
            connectors,
            inputs,
        } => {
            text(
                frame,
                25.,
                101.,
                310.,
                "Pixel 4a    /    sunfish",
                15.,
                MUTED,
            );
            block(frame, 20., 151., 320., 230., 19., PANEL);
            text(frame, 38., 167., 155., "Display", 19., INK);
            let status = state(connectors);
            let accent = if status == "Active" { MINT } else { MUTED };
            text(frame, 253., 167., 79., status, 14., accent);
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
            let modes = field(connectors, "drm_mode_count=").unwrap_or("Unknown");
            text(frame, 38., 320., 284., modes, 17., INK);
            let connector = field(connectors, "drm_dsi=").and_then(|v| v.split(',').nth(1));
            if let Some(id) = connector {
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
            text(frame, 24., 647., 310., "Kernel release", 13., MUTED);
            text(frame, 24., 673., 310., kernel, 16., INK);
            block(frame, 24., 724., 312., 1., 0., LINE);
            text(
                frame,
                24.,
                734.,
                300.,
                "RAM session    /    CPU rendering",
                13.,
                MUTED,
            );
        }
        View::Host(devices) => {
            text(frame, 24., 111., 310., "Fastboot", 17., MINT);
            text(frame, 24., 149., 310., identify(devices), 16., INK);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_one_known_unlocked_bootloader_matches() {
        let good = || FastbootInfo {
            product: "sunfish",
            is_userspace: "no",
            unlocked: "yes",
        };
        let ok = "Pixel 4a detected";
        assert_eq!(identify(&[good()]), ok);
        assert_ne!(identify(&[]), ok);
        assert_ne!(identify(&[good(), good()]), ok);
        for bad in [
            FastbootInfo {
                product: "bramble",
                ..good()
            },
            FastbootInfo {
                is_userspace: "yes",
                ..good()
            },
            FastbootInfo {
                is_userspace: "",
                ..good()
            },
            FastbootInfo {
                unlocked: "no",
                ..good()
            },
            FastbootInfo {
                unlocked: "",
                ..good()
            },
        ] {
            assert_ne!(identify(&[bad]), ok);
        }
    }
}
