// SPDX-License-Identifier: GPL-3.0-only
//! CPU-rendered libbhoo frame generator for Xiaomi Poco F1 (beryllium, 1080x2246).
use bhoo::{Color, DrawCommand, Input, Rect, Ui};
use skrifa::{
    FontRef, MetadataProvider,
    instance::{LocationRef, Size},
    outline::{DrawSettings, OutlinePen},
};
use spectre_lab_ui::{View, draw};
use std::io::{self, Read, Write};
use zeno::{Command as ZenoCmd, Mask, Point};

mod launcher;
const W: usize = 1080;
const H: usize = 2246;
const SCALE: f32 = 3.;
const REGULAR: &[u8] =
    include_bytes!("../../../../../../utils/spectre-installer/assets/fonts/Manrope-Regular.ttf");
const BOLD: &[u8] =
    include_bytes!("../../../../../../utils/spectre-installer/assets/fonts/Manrope-Bold.ttf");

// Outline adapter from libbhoo/src/platform/gles/fonts.rs (GPL-3.0-only).
struct ZenoPen {
    cmds: Vec<ZenoCmd>,
}

impl OutlinePen for ZenoPen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.cmds.push(ZenoCmd::MoveTo(Point::new(x, -y)));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.cmds.push(ZenoCmd::LineTo(Point::new(x, -y)));
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.cmds
            .push(ZenoCmd::QuadTo(Point::new(cx0, -cy0), Point::new(x, -y)));
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.cmds.push(ZenoCmd::CurveTo(
            Point::new(cx0, -cy0),
            Point::new(cx1, -cy1),
            Point::new(x, -y),
        ));
    }
    fn close(&mut self) {
        self.cmds.push(ZenoCmd::Close);
    }
}

fn pixel(c: Color) -> u32 {
    u32::from_be_bytes([255, c.0, c.1, c.2])
}

fn render(commands: &[DrawCommand], height: usize) -> Vec<u32> {
    let mut out = vec![0; W * height];
    for cmd in commands {
        match cmd {
            DrawCommand::Clear(c) => out.fill(pixel(*c)),
            DrawCommand::RoundedRect {
                bounds: b,
                radius,
                color,
            } => {
                let r = radius * SCALE;
                let (x, y, w, h) = (b.x * SCALE, b.y * SCALE, b.width * SCALE, b.height * SCALE);
                for j in y as usize..((y + h) as usize).min(height) {
                    for i in x as usize..((x + w) as usize).min(W) {
                        let dx = (i as f32 + 0.5 - x - w / 2.).abs() - w / 2. + r;
                        let dy = (j as f32 + 0.5 - y - h / 2.).abs() - h / 2. + r;
                        if dx.max(0.).powi(2) + dy.max(0.).powi(2) <= r * r {
                            out[j * W + i] = pixel(*color);
                        }
                    }
                }
            }
            DrawCommand::Text {
                bounds: b,
                text,
                color,
                style,
            } => {
                let font = FontRef::new(if style.weight >= 600 { BOLD } else { REGULAR }).unwrap();
                let size = Size::new(style.size * SCALE);
                let loc = LocationRef::default();
                let map = font.charmap();
                let metrics = font.glyph_metrics(size, loc);
                let glyphs = font.outline_glyphs();
                let mut x = b.x * SCALE;
                let y = ((b.y + b.height / 2. + style.size * 0.36) * SCALE).round() as i32;
                for ch in text.chars() {
                    let Some(id) = map.map(ch).or_else(|| map.map('?')) else {
                        continue;
                    };
                    let advance = metrics.advance_width(id).unwrap_or_default();
                    if x + advance > (b.x + b.width) * SCALE {
                        break;
                    }
                    let mut pen = ZenoPen { cmds: vec![] };
                    if let Some(g) = glyphs.get(id) {
                        let _ = g.draw(DrawSettings::unhinted(size, loc), &mut pen);
                    }
                    if !pen.cmds.is_empty() {
                        let (alpha, p) = Mask::new(&pen.cmds).render();
                        for (i, a) in alpha.into_iter().enumerate() {
                            let col = x.round() as i32 + p.left + (i % p.width as usize) as i32;
                            let row = y + p.top + (i / p.width as usize) as i32;
                            if !(0..W as i32).contains(&col) || !(0..height as i32).contains(&row) {
                                continue;
                            }
                            let dst = &mut out[row as usize * W + col as usize];
                            let mut channels = dst.to_be_bytes();
                            for (v, c) in channels[1..].iter_mut().zip([color.0, color.1, color.2])
                            {
                                *v =
                                    ((u32::from(*v) * (255 - a as u32) + c as u32 * a as u32 + 127)
                                        / 255) as u8;
                            }
                            *dst = u32::from_be_bytes(channels);
                        }
                    }
                    x += advance;
                }
            }
            _ => panic!("unsupported Lab command"),
        }
    }
    out
}

fn main() -> io::Result<()> {
    let mut report = String::new();
    io::stdin().take(16385).read_to_string(&mut report)?;
    let arg = std::env::args().nth(1);
    let pixels = match arg.as_deref() {
        None => inventory(&report)?,
        Some("list" | "launcher") => build(&report, true, None, true)?,
        Some("grid") => page(&report, None)?,
        Some(n) => page(
            &report,
            Some(n.parse().map_err(|_| io::Error::other("invalid test"))?),
        )?,
    };
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    let mut write_frame = |frame: Vec<u32>| -> io::Result<()> {
        for p in frame {
            stdout.write_all(&p.to_le_bytes())?;
        }
        Ok(())
    };
    write_frame(pixels)?;
    if arg.as_deref() == Some("launcher") {
        write_frame(page(&report, None)?)?;
        write_frame(render_screen(&report, false, None, false, true)?)?;
    }
    stdout.flush()
}

fn inventory(report: &str) -> io::Result<Vec<u32>> {
    build(report, false, None, false)
}
fn page(report: &str, detail: Option<usize>) -> io::Result<Vec<u32>> {
    build(report, true, detail, false)
}
fn build(report: &str, grid: bool, detail: Option<usize>, list: bool) -> io::Result<Vec<u32>> {
    render_screen(report, grid, detail, list, false)
}

fn render_screen(
    report: &str,
    grid: bool,
    detail: Option<usize>,
    list: bool,
    power: bool,
) -> io::Result<Vec<u32>> {
    if detail.is_some_and(|i| i >= launcher::COUNT) {
        return Err(io::Error::other("unknown test"));
    }
    let height = if grid && detail.is_none() {
        launcher::HEIGHT * 3
    } else {
        H
    };
    let mut lines = report.lines();
    if report.len() > 16384
        || lines.next() != Some("BERYLLIUM_LAB_BEGIN")
        || lines.next_back() != Some("BERYLLIUM_LAB_END")
        || [
            "BERYLLIUM_LAB_BEGIN",
            "BERYLLIUM_LAB_END",
            "SPECTRE_LAB_INVENTORY_END",
        ]
        .iter()
        .any(|marker| report.lines().filter(|l| l == marker).count() != 1)
        || report.lines().any(|l| l.len() > 512)
    {
        return Err(io::Error::other("invalid Beryllium Lab report"));
    }
    let kernel = lines
        .next()
        .ok_or_else(|| io::Error::other("missing release"))?;
    if lines.next() != Some("xiaomi,beryllium-tianma") || lines.next() != Some("qcom,sdm845") {
        return Err(io::Error::other("unexpected device"));
    }
    let connectors: Vec<_> = lines.clone().filter(|l| l.starts_with("drm_")).collect();
    let inputs: Vec<_> = lines.filter_map(|l| l.strip_prefix("input=")).collect();
    let commands = Ui::default().frame(
        Input::default(),
        Rect {
            x: 0.,
            y: 0.,
            width: 360.,
            height: height as f32 / SCALE,
        },
        0.,
        |f| {
            if power {
                return launcher::power_menu(f);
            }
            if grid {
                return launcher::paint(f, report, detail, list);
            }
            draw(
                f,
                View::Device {
                    kernel,
                    connectors: &connectors,
                    inputs: &inputs,
                },
            )
        },
    );
    Ok(render(&commands, height))
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &str = "\
BERYLLIUM_LAB_BEGIN
7.4.0-rc4-beryllium-lab
xiaomi,beryllium-tianma
qcom,sdm845
ufshc@1d84000=disabled
phy@1d87000=disabled
mmc@8804000=disabled
brightness=2047
actual_brightness=2047
max_brightness=4095
status=connected
drm_dsi=0,36,1
drm_mode_count=1
drm_available=1080x2246,60Hz,161331kHz
drm_encoder=35
drm_crtc=85
drm_configured=1080x2246,60Hz,161331kHz
drm_active=1
input=nt36672a-ts
input=pm8941_pwrkey
input=pm8941_resin
input=gpio-keys
ir_cam=ov7251 (17-0060)
ir_led=beryllium-ir-diagno (pulse_ms ok)
bt_hci=hci0 present
bt_fw=crbtfw21.tlv loaded
wifi_drv=18800000.wifi bound
wifi_iface=none (needs Stage-4 mss_pil)
wifi_regdb=regulatory.db present
prox_iio=none
prox_slpi=disabled (fastrpc=no)
fp_tee=impl:5 caps:0x0/0x0
fp_teepriv=/dev/teepriv0 ready
fp_input=none (TEE transport only)
nfc_status=Not present on Poco F1
SPECTRE_LAB_INVENTORY_END
BERYLLIUM_LAB_END";

    #[test]
    fn launcher_pages_and_power_menu() {
        let grid = page(SAMPLE, None).unwrap();
        let list = build(SAMPLE, true, None, true).unwrap();
        let power = render_screen(SAMPLE, false, None, false, true).unwrap();
        assert_eq!(launcher::COUNT, 17);
        assert_eq!(launcher::HEIGHT, 1720);
        assert_eq!(grid.len(), W * launcher::HEIGHT * 3);
        assert_eq!(list.len(), grid.len());
        assert_eq!(power.len(), W * H);
        assert_ne!(list[450 * W + 540], grid[450 * W + 540]);
        for id in 0..launcher::COUNT {
            assert_eq!(page(SAMPLE, Some(id)).unwrap().len(), W * H);
        }
        assert!(page(SAMPLE, Some(launcher::COUNT)).is_err());
    }

    #[test]
    fn invalid_reports_rejected() {
        for bad in [
            SAMPLE.replace("xiaomi,beryllium-tianma", "other"),
            SAMPLE.repeat(2),
            SAMPLE.replace("BERYLLIUM_LAB_END", ""),
            SAMPLE.replace("nt36672a-ts", &"x".repeat(513)),
        ] {
            assert!(inventory(&bad).is_err());
        }
    }

    #[test]
    fn inventory_frame_tracks_drm_active() {
        let on = inventory(SAMPLE).unwrap();
        assert_eq!(on.len(), W * H);
        assert!(on.iter().all(|p| p >> 24 == 255));
        let off = inventory(&SAMPLE.replace("drm_active=1", "drm_active=0")).unwrap();
        assert_ne!(on, off);
    }
}
