use crate::{Detection, Installer, Page};
use bhoo::window::{self, BackgroundOptions, FrameAction, WindowOptions};
use bhoo::{Color, FontFamily, Frame, Image, ImageFit, Key, Rect, Role, TextStyle};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const AURORA_INTERVAL: f64 = 1.0 / 30.0;

pub fn run(
    smoke: bool,
    preview: bool,
    include_prereleases: bool,
    factory_zip: Option<std::path::PathBuf>,
    mut probe: impl FnMut(&'static str) -> Detection + Send + 'static,
) -> Result<(), Box<dyn std::error::Error>> {
    let (requests, work) = mpsc::sync_channel::<(u64, &'static str)>(1);
    let (results, updates) = mpsc::channel();
    std::thread::Builder::new()
        .name("fastboot-usb".into())
        .spawn(move || {
            while let Ok((generation, product)) = work.recv() {
                if results.send((generation, probe(product))).is_err() {
                    break;
                }
            }
        })?;

    let smoke_page = std::env::var("BHOO_SMOKE_PAGE").ok();
    let smoke_archive = smoke && smoke_page.as_deref() == Some("archive");
    let smoke_consent = smoke && smoke_page.as_deref() == Some("consent");
    let smoke_fastboot = smoke && smoke_page.as_deref() == Some("fastboot");
    let smoke_install = smoke && smoke_page.as_deref() == Some("install");
    let start_page = if smoke {
        match smoke_page.as_deref() {
            Some("phone") => Page::Phone,
            Some("version") | Some("archive") => Page::Version,
            Some("fastboot") => Page::Fastboot,
            Some("consent") => Page::Consent,
            Some("install") => Page::Install,
            _ => Page::Intro,
        }
    } else {
        Page::Intro
    };
    let mut installer = Installer {
        page: start_page,
        preview: preview || smoke_consent || smoke_fastboot || smoke_install,
        detection: if smoke_fastboot {
            Detection::DemoReady
        } else {
            Detection::Waiting
        },
        progress: if smoke_install { 62 } else { 0 },
        ..Installer::default()
    };
    let ghost = load_ghost()?;
    let fonts = tempfile::tempdir()?;
    let font = fonts.path().join("Manrope-Regular.ttf");
    std::fs::write(&font, include_bytes!("../assets/fonts/Manrope-Regular.ttf"))?;
    std::fs::write(
        fonts.path().join("Manrope-Bold.ttf"),
        include_bytes!("../assets/fonts/Manrope-Bold.ttf"),
    )?;
    let mut view = View {
        log_open: true,
        log_pinned: true,
        ..View::default()
    };
    let mut production = Production {
        include_prereleases,
        factory_zip,
        looked_up: smoke_archive,
        error: smoke_archive.then(|| {
            "Download the official Pixel 4a TQ3A.230805.001.S2 factory ZIP, then select the ZIP."
                .into()
        }),
        ..Production::default()
    };
    if smoke_consent {
        production.replace_uboot = true;
    }
    let mut generation = 0;
    let mut pending = false;
    let mut next_check = Instant::now();
    let mut next_aurora = 0.0_f64;
    window::run_with_background(
        WindowOptions {
            title: format!("SpectreOS Installer v{}", env!("CARGO_PKG_VERSION")),
            app_id: Some("org.spectreos.Installer".into()),
            size: [1120, 690],
            font: Some(font),
            capture: std::env::var_os("BHOO_CAPTURE").map(Into::into),
            background: BackgroundOptions {
                scale: 0.5,
                update_interval: AURORA_INTERVAL,
            },
            ..WindowOptions::default()
        },
        Some(include_str!("aurora.frag")),
        move |frame| {
            if let Some(exit_at) = view.exit_at
                && frame.time() >= exit_at
            {
                if let Some(page) = installer.pending_page.take() {
                    installer.page = page;
                    if page == Page::Consent {
                        production.consent_accepted = false;
                    }
                    if page != Page::Consent && page != Page::Install {
                        installer.detection = Detection::Waiting;
                    }
                    if page == Page::Install {
                        installer.progress = 0;
                        view.log_pinned = true;
                        view.log_scroll = 0.0;
                    }
                    generation += 1;
                    pending = false;
                    next_check = Instant::now();
                    view.entered = frame.time();
                    view.log_open = true;
                    view.slide = None;
                    view.drag = None;
                    view.scroll = 0.0;
                }
                view.exit_at = None;
            }
            if let Ok((completed, detection)) = updates.try_recv() {
                if completed == generation {
                    installer.detection = detection;
                    pending = false;
                    next_check = Instant::now() + Duration::from_millis(1500);
                }
            }
            if installer.page == Page::Fastboot && installer.preview && frame.time() - view.entered > 2.6 {
                installer.detection = Detection::DemoReady;
            }
            if installer.page == Page::Fastboot
                && !installer.preview
                && !pending
                && Instant::now() >= next_check
                && installer.detection != Detection::Ready
            {
                let product = if installer.poco {
                    "beryllium"
                } else {
                    "sunfish"
                };
                pending = requests.try_send((generation, product)).is_ok();
            }

            if !installer.preview {
                production.poll(&mut installer);
                if installer.page == Page::Version && !installer.poco {
                    production.lookup();
                }
            }
            if installer.page == Page::Install && installer.preview {
                let target_pct = if smoke_install {
                    62
                } else {
                    (((frame.time() - view.entered) / 9.0) * 100.0).clamp(0.0, 100.0) as u32
                };
                installer.progress = target_pct;
            }
            frame.without_input(view.exit_at.is_some(), |frame| {
                view.draw(frame, &mut installer, &ghost, &mut production);
            });
            if installer.pending_page.is_some() && view.exit_at.is_none() {
                view.exit_at = Some(frame.time() + if frame.reduced_motion() { 0.0 } else { 0.16 });
            }
            let entering = !frame.reduced_motion()
                && (frame.time() - view.entered)
                    < if installer.page == Page::Intro {
                        1.0
                    } else {
                        0.3
                    };
            let animating_transition = view.exit_at.is_some() || entering;
            if animating_transition {
                frame.wake_at(frame.time() + 0.001);
            }
            if installer.page == Page::Install && installer.progress < 100 {
                frame.wake_at(frame.time() + 0.125);
            }
            if installer.page == Page::Fastboot
                && preview
                && installer.detection != Detection::DemoReady
            {
                frame.wake_at((view.entered + 2.62).max(frame.time() + 0.05));
            }
            if !preview && production.has_active_job() {
                frame.wake_at(frame.time() + 0.125);
            }
            if !frame.reduced_motion() {
                let now = frame.time();
                if next_aurora <= 0.0 || now >= next_aurora + AURORA_INTERVAL {
                    next_aurora = now + AURORA_INTERVAL;
                } else if now + 0.002 >= next_aurora {
                    next_aurora = (next_aurora + AURORA_INTERVAL).max(now + 0.001);
                }
                frame.wake_at(next_aurora);
            }
            if smoke && frame.time() >= 1.45 {
                return FrameAction::Exit;
            }
            if production.flash.is_some() {
                frame.wake_at(frame.time() + 0.125);
                FrameAction::BlockClose
            } else if animating_transition || smoke {
                FrameAction::Redraw
            } else {
                if installer.page == Page::Fastboot && !preview {
                    let wait = if pending {
                        0.1
                    } else {
                        next_check
                            .saturating_duration_since(Instant::now())
                            .as_secs_f64()
                            .max(0.1)
                    };
                    frame.wake_at(frame.time() + wait);
                }
                FrameAction::Wait
            }
        },
    )
}

const WHITE: Color = Color(235, 235, 237, 255);
const MUTED: Color = Color(197, 197, 205, 255);
const RED_BG: Color = Color(76, 8, 12, 242);
const RED_HEADER: Color = Color(172, 20, 28, 255);
const RED_CARD: Color = Color(108, 14, 20, 246);
const RED_BORDER: Color = Color(245, 72, 72, 255);
const RED_PILL: Color = Color(148, 20, 28, 255);
const RED_BUTTON: Color = Color(220, 32, 38, 255);
const RED_BUTTON_HOVER: Color = Color(244, 52, 58, 255);
const RED_BUTTON_DISABLED: Color = Color(104, 28, 32, 230);
const RED_TEXT: Color = Color(255, 232, 232, 255);
const RED_MUTED: Color = Color(255, 194, 194, 255);

struct View {
    entered: f64,
    search: String,
    log_open: bool,
    log_scroll: f32,
    log_pinned: bool,
    slide: Option<usize>,
    drag: Option<[f32; 2]>,
    exit_at: Option<f64>,
    scroll: f32,
    disk_info: release::CacheDiskInfo,
    disk_checked_at: Option<Instant>,
}

impl Default for View {
    fn default() -> Self {
        Self {
            entered: 0.0,
            search: String::new(),
            log_open: false,
            log_scroll: 0.0,
            log_pinned: false,
            slide: None,
            drag: None,
            exit_at: None,
            scroll: 0.0,
            disk_info: release::cache_disk_info(),
            disk_checked_at: Some(Instant::now()),
        }
    }
}

impl View {
    fn refresh_disk_info(&mut self) {
        let stale = self
            .disk_checked_at
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(2));
        if stale {
            self.disk_info = release::cache_disk_info();
            self.disk_checked_at = Some(Instant::now());
        }
    }
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn title(f: &mut Frame<'_>, bounds: Rect, text: &str, size: f32, centered: bool) {
    f.styled_text(
        bounds,
        text,
        WHITE,
        TextStyle {
            size,
            weight: 600,
            family: FontFamily::Sans,
            align: u8::from(centered),
            letter_spacing: if size >= 26.0 { -0.8 } else { 0.0 },
            ..TextStyle::default()
        },
    );
}

fn body(f: &mut Frame<'_>, bounds: Rect, text: &str) {
    f.paragraph(
        bounds,
        text,
        MUTED,
        TextStyle {
            family: FontFamily::Sans,
            ..TextStyle::default()
        },
        23.0,
    );
}

fn button(
    f: &mut Frame<'_>,
    id: u64,
    bounds: Rect,
    text: &str,
    filled: bool,
    enabled: bool,
) -> bool {
    let r = f.target(id, bounds, text, enabled, Role::Button);
    let background = if !enabled {
        Color(59, 59, 63, 255)
    } else if filled && r.hovered {
        Color(255, 255, 255, 255)
    } else if filled {
        WHITE
    } else {
        Color(41, 41, 46, 220)
    };
    f.paint_rect(bounds, 20.0, background);
    f.styled_text(
        bounds,
        text,
        if filled && enabled {
            Color(15, 15, 16, 255)
        } else {
            WHITE
        },
        TextStyle {
            size: 14.0,
            align: 1,
            ..TextStyle::default()
        },
    );
    r.clicked || (enabled && f.focused_id() == Some(id) && f.pressed_key(Key::Enter))
}

fn danger_button(
    f: &mut Frame<'_>,
    id: u64,
    bounds: Rect,
    text: &str,
    filled: bool,
    enabled: bool,
) -> bool {
    let r = f.target(id, bounds, text, enabled, Role::Button);
    let background = if !enabled {
        RED_BUTTON_DISABLED
    } else if filled && r.hovered {
        RED_BUTTON_HOVER
    } else if filled {
        RED_BUTTON
    } else if r.hovered {
        Color(138, 22, 28, 245)
    } else {
        Color(112, 16, 22, 240)
    };
    if !filled {
        f.paint_rect(bounds, 20.0, Color(235, 88, 92, 210));
        f.paint_rect(bounds.inset(1.0), 19.0, background);
    } else {
        f.paint_rect(bounds, 20.0, background);
    }
    f.styled_text(
        bounds,
        text,
        if enabled {
            Color(255, 250, 250, 255)
        } else {
            Color(225, 168, 168, 210)
        },
        TextStyle {
            size: 14.0,
            weight: if filled { 600 } else { 500 },
            align: 1,
            ..TextStyle::default()
        },
    );
    r.clicked || (enabled && f.focused_id() == Some(id) && f.pressed_key(Key::Enter))
}

fn wrap_log_line(line: &str, max_chars: usize) -> Vec<String> {
    let max_chars = max_chars.max(18);
    if line.chars().count() <= max_chars {
        return vec![line.to_owned()];
    }
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut cur_len = 0usize;
    for word in line.split_whitespace() {
        let wlen = word.chars().count();
        if cur_len > 0 && cur_len + 1 + wlen <= max_chars {
            cur.push(' ');
            cur.push_str(word);
            cur_len += 1 + wlen;
        } else if cur_len == 0 && wlen <= max_chars {
            cur.push_str(word);
            cur_len = wlen;
        } else {
            if cur_len > 0 {
                out.push(std::mem::take(&mut cur));
                cur_len = 0;
            }
            if wlen + 2 <= max_chars {
                cur.push_str("  ");
                cur.push_str(word);
                cur_len = 2 + wlen;
            } else {
                // Single token longer than a line: split cleanly across continuation lines.
                let mut first = true;
                for ch in word.chars() {
                    if cur_len == 0 && !first {
                        cur.push_str("  ");
                        cur_len = 2;
                    }
                    if cur_len >= max_chars {
                        out.push(std::mem::take(&mut cur));
                        cur.push_str("  ");
                        cur_len = 2;
                    }
                    cur.push(ch);
                    cur_len += 1;
                    first = false;
                }
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn log_line_color(line: &str) -> Color {
    let lower = line.to_ascii_lowercase();
    if lower.contains("failed") || lower.contains("error") {
        Color(255, 148, 142, 255)
    } else if lower.contains("warning") || lower.contains("retry") || lower.contains("erasing") {
        Color(246, 206, 134, 255)
    } else if lower.contains(" ok")
        || lower.contains("verified")
        || lower.contains("ready")
        || lower.contains("complete")
        || lower.contains("successfully")
    {
        Color(158, 232, 186, 255)
    } else {
        Color(206, 208, 218, 255)
    }
}

fn disk_status_colors(status: release::CacheDiskStatus) -> (Color, Color, Color) {
    match status {
        release::CacheDiskStatus::Ok => (
            Color(112, 206, 152, 200),
            Color(20, 38, 28, 236),
            Color(178, 240, 202, 255),
        ),
        release::CacheDiskStatus::Tight => (
            Color(238, 188, 92, 215),
            Color(44, 34, 18, 238),
            Color(250, 224, 168, 255),
        ),
        release::CacheDiskStatus::Low => (
            Color(242, 86, 86, 235),
            Color(74, 18, 22, 244),
            Color(255, 206, 206, 255),
        ),
        release::CacheDiskStatus::Unknown => (
            Color(138, 146, 164, 190),
            Color(26, 28, 36, 234),
            WHITE,
        ),
    }
}

fn draw_disk_space_banner(f: &mut Frame<'_>, bounds: Rect, info: &release::CacheDiskInfo) {
    let status = info.status();
    let (border, fill, accent) = disk_status_colors(status);
    f.paint_rect(bounds, 10.0, border);
    f.paint_rect(bounds.inset(1.0), 9.0, fill);
    let headline = match (status, info.available_gib(), info.deficit_gib()) {
        (release::CacheDiskStatus::Ok, Some(avail), _) => format!(
            "Build cache space: {:.1} GiB free ({:.0} GiB required) · OK",
            avail,
            info.required_gib()
        ),
        (release::CacheDiskStatus::Tight, Some(avail), _) => format!(
            "Build cache space tight: {:.1} GiB free ({:.0} GiB required)",
            avail,
            info.required_gib()
        ),
        (release::CacheDiskStatus::Low, Some(avail), Some(deficit)) => format!(
            "Not enough free space: {:.1} GiB free ({:.0} GiB required — free {:.1} GiB)",
            avail,
            info.required_gib(),
            deficit
        ),
        _ => format!(
            "Requires at least {:.0} GiB free disk space for the build cache",
            info.required_gib()
        ),
    };
    let subline = if status == release::CacheDiskStatus::Low {
        format!(
            "Cache path: {} · Free up space before starting",
            info.display_path
        )
    } else {
        format!(
            "Cache path: {} (+ ~2.5 GiB for Google factory ZIP)",
            info.display_path
        )
    };
    f.styled_text(
        rect(bounds.x + 12.0, bounds.y + 8.0, bounds.width - 24.0, 20.0),
        &headline,
        accent,
        TextStyle {
            size: 13.0,
            weight: 600,
            family: FontFamily::Sans,
            ..TextStyle::default()
        },
    );
    f.styled_text(
        rect(bounds.x + 12.0, bounds.y + 30.0, bounds.width - 24.0, 20.0),
        &subline,
        Color(200, 204, 214, 235),
        TextStyle {
            size: 11.8,
            family: FontFamily::Sans,
            ..TextStyle::default()
        },
    );
}

fn draw_disk_activity_notice(f: &mut Frame<'_>, bounds: Rect, info: &release::CacheDiskInfo) {
    f.paint_rect(bounds, 10.0, Color(232, 184, 92, 195));
    f.paint_rect(bounds.inset(1.0), 9.0, Color(42, 34, 18, 236));
    let raw = format!(
        "! Keep PC plugged in & awake. Do not install apps, run updates, or write large files while the ~{:.0} GiB build cache is active.",
        info.required_gib(),
    );
    let max_chars = (((bounds.width - 28.0) / 7.0).floor() as usize).max(32);
    let text = wrap_log_line(&raw, max_chars).join("\n");
    f.paragraph(
        rect(
            bounds.x + 12.0,
            bounds.y + 8.0,
            bounds.width - 24.0,
            bounds.height - 14.0,
        ),
        &text,
        Color(248, 224, 174, 255),
        TextStyle {
            size: 12.2,
            family: FontFamily::Sans,
            ..TextStyle::default()
        },
        16.5,
    );
}

fn draw_log_box(
    f: &mut Frame<'_>,
    bounds: Rect,
    lines: &[String],
    scroll: &mut f32,
    pinned: &mut bool,
) {
    if bounds.height < 48.0 || bounds.width < 120.0 {
        return;
    }
    // Subtle outer border + dark terminal fill
    f.paint_rect(bounds, 12.0, Color(62, 64, 74, 230));
    let inner = bounds.inset(1.0);
    f.paint_rect(inner, 11.0, Color(12, 13, 17, 238));

    let pad_x = 12.0;
    let pad_y = 10.0;
    let line_h = 18.0;
    let text_w = (inner.width - pad_x * 2.0 - 8.0).max(60.0);
    let max_chars = ((text_w / 7.4).floor() as usize).max(20);

    let mut wrapped: Vec<(String, Color)> = Vec::new();
    for raw in lines {
        let color = log_line_color(raw);
        for seg in wrap_log_line(raw, max_chars) {
            wrapped.push((seg, color));
        }
    }
    if wrapped.is_empty() {
        wrapped.push(("Waiting for log output…".into(), MUTED));
    }

    let content_h = wrapped.len() as f32 * line_h + pad_y * 2.0;
    let max_scroll = (content_h - inner.height).max(0.0);
    let delta = f.scroll_y(inner);
    if delta.abs() > 0.01 {
        *scroll = (*scroll + delta).clamp(0.0, max_scroll);
        *pinned = max_scroll <= 1.0 || (*scroll >= max_scroll - 6.0);
    } else if *pinned {
        *scroll = max_scroll;
    } else {
        *scroll = (*scroll).clamp(0.0, max_scroll);
    }

    let scroll_y = *scroll;
    f.within(inner, |f| {
        for (idx, (text, color)) in wrapped.iter().enumerate() {
            let ly = inner.y + pad_y + idx as f32 * line_h - scroll_y;
            if ly + line_h < inner.y || ly > inner.y + inner.height {
                continue;
            }
            f.styled_text(
                rect(inner.x + pad_x, ly, text_w, line_h),
                text,
                *color,
                TextStyle {
                    size: 12.0,
                    family: FontFamily::Monospace,
                    ..TextStyle::default()
                },
            );
        }
        if max_scroll > 1.0 {
            let track_h = (inner.height - 16.0).max(24.0);
            let thumb_h = ((inner.height / content_h) * track_h).clamp(24.0, track_h);
            let frac = (scroll_y / max_scroll).clamp(0.0, 1.0);
            let thumb_y = inner.y + 8.0 + frac * (track_h - thumb_h);
            f.paint_rect(
                rect(inner.x + inner.width - 6.0, thumb_y, 3.0, thumb_h),
                1.5,
                Color(126, 130, 146, 200),
            );
        }
    });
}

fn load_ghost() -> Result<Image, Box<dyn std::error::Error>> {
    let mut png = png::Decoder::new(std::io::Cursor::new(include_bytes!("../web/spectre.png")))
        .read_info()?;
    let mut bytes = vec![0; png.output_buffer_size().ok_or("Invalid ghost dimensions")?];
    let frame = png.next_frame(&mut bytes)?;
    bytes.truncate(frame.buffer_size());
    Image::rgba(frame.width, frame.height, bytes).ok_or_else(|| "Ghost must be RGBA".into())
}

impl View {
    fn draw(
        &mut self,
        f: &mut Frame<'_>,
        app: &mut Installer,
        ghost: &Image,
        production: &mut Production,
    ) {
        let Rect {
            width: w,
            height: h,
            ..
        } = f.viewport();
        let wide = w > 760.0;
        let x = if wide {
            ((w - 1000.0) / 2.0).max(42.0)
        } else {
            24.0
        };
        let y = if wide {
            ((h - 425.0) / 2.0).max(72.0)
        } else {
            72.0
        };
        let width = if wide {
            (w * 0.5).min(500.0)
        } else {
            (w - 48.0).max(0.0)
        };
        let heading_size = if wide { 45.0 } else { 29.0 };
        if app.page == Page::Consent {
            f.paint_rect(rect(0.0, 0.0, w, h), 0.0, RED_BG);
            f.paint_rect(rect(0.0, 0.0, w, 46.0), 0.0, RED_HEADER);
            f.paint_rect(rect(0.0, 46.0, w, 2.0), 0.0, RED_BORDER);
            f.styled_text(
                rect(0.0, 12.0, w, 24.0),
                "!  EXPERIMENTAL SOFTWARE — PROCEED AT YOUR OWN RESPONSIBILITY  !",
                Color(255, 245, 245, 255),
                TextStyle {
                    size: 13.0,
                    weight: 600,
                    align: 1,
                    ..TextStyle::default()
                },
            );
        } else {
            f.styled_text(
                rect(0.0, 17.0, w, 30.0),
                "SpectreOSS",
                WHITE,
                TextStyle {
                    align: 1,
                    ..TextStyle::default()
                },
            );
            f.styled_text(
                rect(w - 112.0, 19.0, 92.0, 24.0),
                &format!("v{}", env!("CARGO_PKG_VERSION")),
                Color(168, 172, 184, 210),
                TextStyle {
                    size: 12.0,
                    align: 2,
                    ..TextStyle::default()
                },
            );
        }
        let t = (f.time() - self.entered).max(0.0);
        let fade = if f.reduced_motion() {
            1.0
        } else {
            (t / if app.page == Page::Intro { 1.0 } else { 0.3 }).min(1.0) as f32
        };
        let fade = fade.min(
            self.exit_at
                .map_or(1.0, |end| ((end - f.time()) / 0.16).clamp(0.0, 1.0) as f32),
        );
        if fade < 1.0 {
            f.push_layer(rect(0.0, 0.0, w, h), 1.0 - (1.0 - fade).powi(3));
        }
        match app.page {
            Page::Intro => {
                self.refresh_disk_info();
                let left_w = if wide {
                    (w * 0.54).clamp(460.0, 590.0)
                } else {
                    (w - 48.0).max(0.0)
                };
                let bullet_step = if wide { 56.0 } else { 68.0 };
                let card_h = 114.0 + 4.0 * bullet_step + 12.0;
                let total_h = 94.0 + card_h + 16.0 + 42.0;
                let scroll = if h < total_h + 72.0 {
                    self.scroll_offset(f, w, h, total_h + 96.0)
                } else {
                    0.0
                };
                let top = if wide {
                    ((h - total_h) / 2.0).max(56.0)
                } else {
                    62.0
                } - scroll;
                title(
                    f,
                    rect(x, top, left_w, 50.0),
                    "SpectreOS",
                    heading_size,
                    false,
                );
                body(
                    f,
                    rect(x, top + 54.0, left_w, 30.0),
                    "An independent Linux operating system for phones.",
                );

                // Upfront storage & safety checklist right at the start of installation
                let card = rect(x, top + 92.0, left_w, card_h);
                let card_border = match self.disk_info.status() {
                    release::CacheDiskStatus::Low => Color(235, 84, 84, 220),
                    release::CacheDiskStatus::Tight => Color(224, 176, 88, 195),
                    _ => Color(78, 84, 98, 210),
                };
                f.paint_rect(card, 14.0, card_border);
                let inner = card.inset(1.5);
                f.paint_rect(inner, 12.5, Color(18, 20, 26, 236));
                let cx = inner.x + 16.0;
                let cw = (inner.width - 32.0).max(100.0);
                f.styled_text(
                    rect(cx, inner.y + 12.0, cw, 22.0),
                    "Before you begin — Storage & safety",
                    WHITE,
                    TextStyle {
                        size: 14.5,
                        weight: 600,
                        family: FontFamily::Sans,
                        ..TextStyle::default()
                    },
                );
                draw_disk_space_banner(f, rect(cx, inner.y + 40.0, cw, 56.0), &self.disk_info);

                let mut by = inner.y + 108.0;
                let max_chars = ((cw / 7.3).floor() as usize).max(32);
                for bullet in [
                    "• Build cache (24 GiB): Preparing the Pixel 4a image needs up to 24 GiB free in your cache folder to download, verify, and build the OS image.",
                    "• Do not use the disk during install: Do not install apps, run updates, or download large files while building or flashing — low space fails it.",
                    "• Power & sleep safety: Plug in this PC, do not sleep, hibernate, or close the lid, and charge the phone to at least 50% before starting.",
                    "• Back up & USB safety: Installation erases userdata on the phone. Use a direct USB data cable and never unplug or reboot once flashing starts.",
                ] {
                    let wrapped = wrap_log_line(bullet, max_chars).join("\n");
                    f.paragraph(
                        rect(cx, by, cw, bullet_step),
                        &wrapped,
                        Color(214, 217, 226, 245),
                        TextStyle {
                            size: 12.5,
                            family: FontFamily::Sans,
                            ..TextStyle::default()
                        },
                        17.5,
                    );
                    by += bullet_step;
                }

                if button(
                    f,
                    2,
                    rect(x, card.y + card.height + 16.0, left_w, 42.0),
                    "I understand, continue",
                    true,
                    true,
                ) {
                    app.pending_page = Some(Page::Phone);
                }

                if wide {
                    let ghost_x = (x + left_w + 48.0).max(w * 0.61);
                    let size = (w - ghost_x - 36.0).clamp(150.0, 360.0).min(h * 0.62);
                    let ghost_y = (h - size) / 2.0;
                    f.paint_tinted_image(
                        rect(ghost_x, ghost_y + (1.0 - fade) * 22.0, size, size),
                        ghost,
                        ImageFit::Contain,
                        0.0,
                        Color(255, 255, 255, 220),
                    );
                }
            }
            Page::Phone => self.phone_picker(f, app, w, h, heading_size),
            Page::Version if !app.preview => {
                self.refresh_disk_info();
                production.draw_versions(
                    f,
                    app,
                    rect(x, y.min(76.0), width, (h - y.min(76.0) - 66.0).max(200.0)),
                    heading_size,
                    &self.disk_info,
                    &mut self.log_scroll,
                    &mut self.log_pinned,
                );
            }
            Page::Version => {
                self.refresh_disk_info();
                title(
                    f,
                    rect(x, y, width, 54.0),
                    "Select a version",
                    heading_size,
                    false,
                );
                body(
                    f,
                    rect(x, y + 68.0, width, 60.0),
                    &format!("Choose a SpectreOS version for {}.", app.phone_name()),
                );
                body(
                    f,
                    rect(x, y + 120.0, width, 66.0),
                    "This preview shows the installer flow with the current build version.",
                );
                let version = include_str!("../assets/preview-version").trim();
                if button(
                    f,
                    5,
                    rect(x, y + 192.0, width, 40.0),
                    &format!("SpectreOS {version} · Preview"),
                    true,
                    true,
                ) {
                    app.pending_page = Some(Page::Fastboot);
                }
                draw_disk_space_banner(f, rect(x, y + 252.0, width, 56.0), &self.disk_info);
                draw_disk_activity_notice(f, rect(x, y + 318.0, width, 52.0), &self.disk_info);
            }
            Page::Fastboot => {
                let scroll = if wide {
                    0.0
                } else {
                    self.scroll_offset(f, w, h, 780.0)
                };
                let top = if wide {
                    ((h - 540.0) / 2.0).max(60.0)
                } else {
                    68.0
                } - scroll;
                title(
                    f,
                    rect(x, top, width, 54.0),
                    "Enter Fastboot Mode",
                    heading_size,
                    false,
                );
                body(
                    f,
                    rect(x, top + 60.0, width, 34.0),
                    &format!("1. Power off your {}.", app.phone_name()),
                );
                body(
                    f,
                    rect(x, top + 96.0, width, 46.0),
                    "2. Hold Volume Down and Power together until Fastboot appears.",
                );
                body(
                    f,
                    rect(x, top + 144.0, width, 34.0),
                    "3. Connect a USB data cable to this computer.",
                );
                body(f, rect(x, top + 184.0, width, 46.0), app.fastboot_status());

                let ready_for_options = if app.preview {
                    app.detection == Detection::DemoReady
                } else {
                    app.detection == Detection::Ready && production.image.is_some()
                };
                if ready_for_options {
                    let uboot_available = app.preview || production.has_uboot();
                    if !uboot_available {
                        production.replace_uboot = false;
                    }
                    f.styled_text(
                        rect(x, top + 234.0, width, 24.0),
                        "Bootloader option (U-Boot)",
                        WHITE,
                        TextStyle {
                            size: 14.0,
                            weight: 600,
                            family: FontFamily::Sans,
                            ..TextStyle::default()
                        },
                    );
                    let keep_bounds = rect(x, top + 262.0, width, 66.0);
                    let keep_resp = f.target(
                        11,
                        keep_bounds,
                        "Keep existing U-Boot (do not replace)",
                        true,
                        Role::Button,
                    );
                    if keep_resp.clicked {
                        production.replace_uboot = false;
                    }
                    let keep_selected = !production.replace_uboot;
                    f.paint_rect(
                        keep_bounds,
                        12.0,
                        if keep_selected {
                            Color(156, 230, 184, 210)
                        } else {
                            Color(64, 66, 76, 200)
                        },
                    );
                    f.paint_rect(
                        keep_bounds.inset(1.5),
                        10.5,
                        if keep_resp.hovered {
                            Color(36, 40, 44, 236)
                        } else if keep_selected {
                            Color(24, 34, 30, 236)
                        } else {
                            Color(22, 23, 28, 224)
                        },
                    );
                    f.styled_text(
                        rect(keep_bounds.x + 14.0, keep_bounds.y + 10.0, width - 28.0, 22.0),
                        if keep_selected {
                            "●  Keep existing U-Boot (do not replace)"
                        } else {
                            "○  Keep existing U-Boot (do not replace)"
                        },
                        WHITE,
                        TextStyle {
                            size: 14.0,
                            weight: 600,
                            family: FontFamily::Sans,
                            ..TextStyle::default()
                        },
                    );
                    f.paragraph(
                        rect(keep_bounds.x + 14.0, keep_bounds.y + 34.0, width - 28.0, 28.0),
                        "Writes userdata only. Does not touch boot or dtbo.",
                        MUTED,
                        TextStyle {
                            size: 12.5,
                            family: FontFamily::Sans,
                            ..TextStyle::default()
                        },
                        16.0,
                    );

                    let replace_bounds = rect(x, top + 336.0, width, 74.0);
                    let replace_resp = f.target(
                        12,
                        replace_bounds,
                        "Install / replace U-Boot on boot partition",
                        uboot_available,
                        Role::Button,
                    );
                    if replace_resp.clicked && uboot_available {
                        production.replace_uboot = true;
                    }
                    let replace_selected = production.replace_uboot && uboot_available;
                    f.paint_rect(
                        replace_bounds,
                        12.0,
                        if replace_selected {
                            Color(242, 198, 120, 225)
                        } else {
                            Color(64, 66, 76, 200)
                        },
                    );
                    f.paint_rect(
                        replace_bounds.inset(1.5),
                        10.5,
                        if !uboot_available {
                            Color(26, 26, 30, 190)
                        } else if replace_resp.hovered {
                            Color(46, 40, 32, 236)
                        } else if replace_selected {
                            Color(40, 32, 22, 236)
                        } else {
                            Color(22, 23, 28, 224)
                        },
                    );
                    f.styled_text(
                        rect(
                            replace_bounds.x + 14.0,
                            replace_bounds.y + 10.0,
                            width - 28.0,
                            22.0,
                        ),
                        if replace_selected {
                            "●  Install / replace U-Boot (active boot + erase dtbo)"
                        } else {
                            "○  Install / replace U-Boot (active boot + erase dtbo)"
                        },
                        if uboot_available {
                            WHITE
                        } else {
                            Color(136, 138, 146, 255)
                        },
                        TextStyle {
                            size: 14.0,
                            weight: 600,
                            family: FontFamily::Sans,
                            ..TextStyle::default()
                        },
                    );
                    let replace_desc = if !uboot_available {
                        "No verified Pixel 4a U-Boot image is bundled in this build."
                    } else if let Some((info, _)) = production.uboot_summary() {
                        if info.image_bytes > 0 {
                            "Verified SpectreOS U-Boot from codes/u-boot. Stock Fastboot (abl) stays untouched."
                        } else {
                            "Verified SpectreOS U-Boot. Stock Fastboot (abl) stays untouched."
                        }
                    } else {
                        "Erases active dtbo and flashes verified SpectreOS U-Boot to active boot slot. Stock Fastboot (abl) stays untouched."
                    };
                    f.paragraph(
                        rect(
                            replace_bounds.x + 14.0,
                            replace_bounds.y + 34.0,
                            width - 28.0,
                            36.0,
                        ),
                        replace_desc,
                        if uboot_available {
                            MUTED
                        } else {
                            Color(126, 128, 136, 255)
                        },
                        TextStyle {
                            size: 12.5,
                            family: FontFamily::Sans,
                            ..TextStyle::default()
                        },
                        16.0,
                    );

                    if button(
                        f,
                        10,
                        rect(x, top + 422.0, width, 42.0),
                        "Continue to risk warning",
                        true,
                        true,
                    ) {
                        app.pending_page = Some(Page::Consent);
                    }
                }
                let scale = if wide {
                    (h / 405.0).clamp(0.7, 1.6)
                } else {
                    0.68
                };
                let phase = if f.reduced_motion() { 5.0 } else { t % 7.0 };
                let phone = phone(
                    f,
                    if wide { w * 0.78 } else { w * 0.5 },
                    if wide {
                        (h * 0.64).min(h - 82.0)
                    } else {
                        top + 615.0
                    },
                    scale,
                    app.poco,
                    Some(phase),
                );
                title(
                    f,
                    rect(
                        phone.x - 60.0,
                        phone.y + phone.height + 22.0,
                        phone.width + 120.0,
                        26.0,
                    ),
                    "Hold Volume Down + Power",
                    13.0,
                    true,
                );
            }
            Page::Consent => self.consent(f, app, w, h, wide, production),
            Page::Install => self.install(f, app, ghost, w, h, wide, production),
        }
        if fade < 1.0 {
            f.pop_layer();
        }
        if app.page != Page::Intro {
            let footer = rect(0.0, (h - 54.0).max(0.0), w, 54.0);
            if app.page == Page::Consent {
                f.paint_rect(footer, 0.0, Color(62, 8, 12, 255));
                f.paint_rect(rect(0.0, footer.y, w, 2.0), 0.0, RED_BORDER);
            } else {
                f.paint_rect(footer, 0.0, Color(20, 20, 23, 255));
                f.paint_rect(rect(0.0, footer.y, w, 1.0), 0.0, Color(84, 84, 91, 255));
            }
            if app.page == Page::Install {
                if app.progress < 100 && production.flash_error.is_none() {
                    f.paragraph(rect(x, footer.y + 6.0, (w - 2.0 * x).max(0.0), 46.0),
                        "Do not unplug USB, power off the phone, sleep this PC, or run heavy disk/update tasks — interrupting midway can leave the phone unable to boot.",
                        Color(238, 207, 153, 255), TextStyle { size: 13.0, family: FontFamily::Sans, ..TextStyle::default() }, 17.0);
                } else if button(
                    f,
                    8,
                    rect(x, footer.y + 8.0, 112.0, 38.0),
                    if production.flash_error.is_some() && production.image.is_some() {
                        "Retry setup"
                    } else {
                        "Start over"
                    },
                    true,
                    true,
                ) {
                    app.pending_page = Some(
                        if production.flash_error.take().is_some() && production.image.is_some() {
                            Page::Fastboot
                        } else {
                            Page::Intro
                        },
                    );
                }
                return;
            }
            let previous = match app.page {
                Page::Phone => Some(Page::Intro),
                Page::Version
                    if production.download.is_none() && production.archive_picker.is_none() =>
                {
                    Some(Page::Phone)
                }
                Page::Fastboot => Some(Page::Version),
                Page::Consent => Some(Page::Fastboot),
                _ => None,
            };
            let clicked_back = if app.page == Page::Consent {
                danger_button(
                    f,
                    3,
                    rect(x, footer.y + 8.0, 120.0, 38.0),
                    "Back (Cancel)",
                    false,
                    previous.is_some(),
                )
            } else {
                button(
                    f,
                    3,
                    rect(x, footer.y + 8.0, 75.0, 38.0),
                    "Back",
                    false,
                    previous.is_some(),
                )
            };
            if clicked_back {
                app.pending_page = previous;
            }
        }
    }

    fn phone_picker(&mut self, f: &mut Frame<'_>, app: &mut Installer, w: f32, h: f32, size: f32) {
        let x = (w * 0.07).clamp(24.0, 110.0);
        let width = (w - x * 2.0).min(460.0).max(0.0);
        let y = if h < 510.0 { 55.0 } else { 78.0 };
        title(f, rect(x, y, width, 52.0), "Select your phone", size, false);
        f.text_field_at(
            20,
            rect(x, y + 60.0, width, 48.0),
            "Search phones",
            &self.search,
            false,
            false,
        );
        if f.focused_id() == Some(20)
            && let Some(input) = f.input().key.filter(|key| key.pressed)
        {
            match input.key {
                Key::Character('\u{8}') => {
                    self.search.pop();
                }
                Key::Character(c) if !c.is_control() && self.search.len() < 80 => {
                    self.search.push(c)
                }
                Key::Space if self.search.len() < 80 => self.search.push(' '),
                _ => {}
            }
        }
        let card_width = ((width - 20.0) / 2.0).min(185.0);
        let card_y = y + 128.0;
        let card_height = (h - card_y - 75.0).clamp(115.0, 320.0);
        let scale = ((card_height - 56.0) / 155.5).min((card_width - 16.0) / 75.2);
        let mut shown = 0;
        for (poco, name, aliases) in [
            (false, "Google Pixel 4a", "google pixel 4a sunfish"),
            (true, "Poco F1", "xiaomi poco f1 pocophone beryllium"),
        ] {
            if !self
                .search
                .to_lowercase()
                .split_whitespace()
                .all(|term| aliases.contains(term))
            {
                continue;
            }
            let card = rect(
                x + shown as f32 * (card_width + 20.0),
                card_y,
                card_width,
                card_height,
            );
            let response = f.target(if poco { 22 } else { 21 }, card, name, true, Role::Button);
            f.paint_rect(
                card,
                16.0,
                if response.hovered {
                    Color(45, 45, 49, 220)
                } else {
                    Color(26, 26, 29, 218)
                },
            );
            phone(
                f,
                card.x + card.width / 2.0,
                card.y + card.height - 40.0,
                scale,
                poco,
                None,
            );
            title(
                f,
                rect(card.x, card.y + card.height - 36.0, card.width, 30.0),
                name,
                14.0,
                true,
            );
            if response.clicked {
                app.poco = poco;
                app.pending_page = Some(Page::Version);
            }
            shown += 1;
        }
        if shown == 0 {
            body(f, rect(x, card_y, width, 32.0), "No matching phones.");
        }
    }

    fn scroll_offset(&mut self, frame: &Frame<'_>, width: f32, height: f32, extent: f32) -> f32 {
        self.scroll = (self.scroll
            + frame.scroll_y(rect(0.0, 0.0, width, (height - 54.0).max(0.0))))
        .clamp(0.0, (extent - height).max(0.0));
        self.scroll
    }

    fn consent(
        &mut self,
        f: &mut Frame<'_>,
        app: &mut Installer,
        w: f32,
        h: f32,
        wide: bool,
        production: &mut Production,
    ) {
        let card_w = if wide {
            (w - 120.0).clamp(520.0, 820.0)
        } else {
            (w - 36.0).max(240.0)
        };
        let card_h = if wide { 496.0 } else { 540.0 };
        let offset = if h < card_h + 126.0 {
            self.scroll_offset(f, w, h, card_h + 136.0)
        } else {
            0.0
        };
        let card_x = ((w - card_w) / 2.0).max(18.0);
        let card_y = (((h - 54.0 - 48.0 - card_h) / 2.0) + 48.0).max(62.0) - offset;
        let card = rect(card_x, card_y, card_w, card_h);

        // Bright red outer border + deep crimson warning card
        f.paint_rect(card, 18.0, RED_BORDER);
        let inner = card.inset(2.0);
        f.paint_rect(inner, 16.0, RED_CARD);

        let pad = 26.0;
        let cw = inner.width - pad * 2.0;
        let cx = inner.x + pad;
        let mut cy = inner.y + 22.0;

        // Red alert badge pill
        let badge = rect(cx, cy, 290.0_f32.min(cw), 28.0);
        f.paint_rect(badge, 14.0, RED_BUTTON);
        f.styled_text(
            badge,
            "EXPERIMENTAL SOFTWARE WARNING",
            Color(255, 248, 248, 255),
            TextStyle {
                size: 12.0,
                weight: 600,
                align: 1,
                ..TextStyle::default()
            },
        );
        cy += 40.0;

        f.styled_text(
            rect(cx, cy, cw, 40.0),
            "You can break your phone — your responsibility",
            Color(255, 245, 245, 255),
            TextStyle {
                size: if wide { 28.0 } else { 22.0 },
                weight: 600,
                family: FontFamily::Sans,
                letter_spacing: -0.5,
                ..TextStyle::default()
            },
        );
        cy += 48.0;

        for bullet in [
            "• SpectreOS is experimental software. Installing it can break or brick your\n  phone, cause boot failures, or make hardware stop working.",
            "• Whatever happens to your phone, warranty, or data is strictly on your own\n  responsibility.",
            "• All personal data on userdata will be permanently erased. Keep this PC\n  plugged in/awake, avoid disk updates, and never unplug USB while flashing.",
        ] {
            f.paragraph(
                rect(cx, cy, cw, 44.0),
                bullet,
                RED_TEXT,
                TextStyle {
                    size: 13.5,
                    family: FontFamily::Sans,
                    ..TextStyle::default()
                },
                19.0,
            );
            cy += if wide { 44.0 } else { 54.0 };
        }

        // Dynamic red partition action box showing exact U-Boot decision
        let part_box = rect(cx, cy + 4.0, cw, if wide { 70.0 } else { 82.0 });
        f.paint_rect(part_box, 12.0, RED_BORDER);
        f.paint_rect(part_box.inset(1.0), 11.0, RED_PILL);
        let part_title = if production.replace_uboot {
            "Selected action: REPLACE U-Boot + flash SpectreOS userdata"
        } else {
            "Selected action: KEEP existing U-Boot + flash SpectreOS userdata only"
        };
        let part_detail = if production.replace_uboot {
            "Erases active dtbo slot, flashes verified U-Boot to active boot slot,\nand flashes userdata. Stock Fastboot (abl) is never modified."
        } else {
            "Flashes userdata ONLY. Existing U-Boot on boot and dtbo partitions\nwill NOT be modified."
        };
        f.styled_text(
            rect(part_box.x + 14.0, part_box.y + 10.0, part_box.width - 28.0, 20.0),
            part_title,
            Color(255, 248, 248, 255),
            TextStyle {
                size: 13.5,
                weight: 600,
                family: FontFamily::Sans,
                ..TextStyle::default()
            },
        );
        f.paragraph(
            rect(part_box.x + 14.0, part_box.y + 32.0, part_box.width - 28.0, 40.0),
            part_detail,
            RED_MUTED,
            TextStyle {
                size: 12.5,
                family: FontFamily::Sans,
                ..TextStyle::default()
            },
            16.5,
        );
        cy = part_box.y + part_box.height + 14.0;

        // Required red consent checkbox
        let check_bounds = rect(cx, cy, cw, 56.0);
        let check_resp = f.target(
            42,
            check_bounds,
            "Accept experimental software risk and full responsibility",
            true,
            Role::Button,
        );
        if check_resp.clicked
            || (f.focused_id() == Some(42)
                && (f.pressed_key(Key::Enter) || f.pressed_key(Key::Space)))
        {
            production.consent_accepted = !production.consent_accepted;
        }
        f.paint_rect(
            check_bounds,
            12.0,
            if production.consent_accepted {
                Color(255, 110, 110, 255)
            } else {
                Color(215, 62, 68, 220)
            },
        );
        f.paint_rect(
            check_bounds.inset(1.5),
            10.5,
            if check_resp.hovered {
                Color(148, 22, 28, 250)
            } else if production.consent_accepted {
                Color(136, 18, 24, 250)
            } else {
                Color(92, 12, 16, 246)
            },
        );
        let box_rect = rect(check_bounds.x + 14.0, check_bounds.y + 16.0, 24.0, 24.0);
        f.paint_rect(box_rect, 6.0, RED_BORDER);
        f.paint_rect(
            box_rect.inset(2.0),
            4.0,
            if production.consent_accepted {
                RED_BUTTON
            } else {
                Color(74, 10, 14, 255)
            },
        );
        if production.consent_accepted {
            f.styled_text(
                box_rect,
                "✓",
                Color(255, 250, 250, 255),
                TextStyle {
                    size: 16.0,
                    weight: 600,
                    align: 1,
                    ..TextStyle::default()
                },
            );
        }
        f.paragraph(
            rect(
                check_bounds.x + 50.0,
                check_bounds.y + 10.0,
                check_bounds.width - 64.0,
                40.0,
            ),
            "I understand this is experimental software, it can break my phone,\nand whatever happens is strictly my own responsibility.",
            Color(255, 245, 245, 255),
            TextStyle {
                size: 13.5,
                weight: 600,
                family: FontFamily::Sans,
                ..TextStyle::default()
            },
            18.5,
        );
        cy = check_bounds.y + check_bounds.height + 16.0;

        let action_label = if app.preview {
            "I Accept All Risk — Simulate installation"
        } else if production.replace_uboot {
            "I Accept All Risk — Replace U-Boot & Install SpectreOS"
        } else {
            "I Accept All Risk — Erase userdata & Install SpectreOS"
        };
        if danger_button(
            f,
            43,
            rect(cx, cy, cw, 44.0),
            action_label,
            true,
            production.consent_accepted,
        ) {
            if app.preview {
                production.consent_accepted = false;
                app.pending_page = Some(Page::Install);
            } else if production.begin_flash() {
                app.pending_page = Some(Page::Install);
            }
        }
    }

    fn install(
        &mut self,
        f: &mut Frame<'_>,
        app: &mut Installer,
        ghost: &Image,
        w: f32,
        h: f32,
        wide: bool,
        production: &Production,
    ) {
        let log_box_h = if wide {
            (h - 374.0).max(160.0)
        } else {
            210.0
        };
        let narrow_extent = 300.0 + if self.log_open { log_box_h + 14.0 } else { 0.0 } + 300.0;
        let offset = if wide {
            0.0
        } else {
            self.scroll_offset(f, w, h, narrow_extent)
        };
        let x = (w * 0.045).clamp(24.0, 68.0);
        let width = if wide { w * 0.45 - x } else { w - x * 2.0 };
        let heading = if production.flash_error.is_some() {
            "Installation failed"
        } else if app.progress == 100 {
            if app.preview {
                "Preview complete"
            } else {
                "Installation complete"
            }
        } else {
            "Installing SpectreOS"
        };
        title(f, rect(x, 60.0 - offset, width, 44.0), heading, 29.0, false);

        let status_text = if let Some(error) = &production.flash_error {
            error.as_str()
        } else if app.preview {
            preview_install_status(app.progress, production.replace_uboot)
        } else if app.progress == 100 {
            "Reboot the phone to start SpectreOS."
        } else if !production.flash_status.is_empty() {
            production.flash_status.as_str()
        } else {
            "Writing the verified SpectreOS image to Pixel 4a."
        };
        body(f, rect(x, 114.0 - offset, width, 54.0), status_text);

        let mode_badge = if production.replace_uboot {
            "U-Boot: Replace active boot + erase dtbo"
        } else {
            "U-Boot: Keep existing (userdata only)"
        };
        f.styled_text(
            rect(x, 170.0 - offset, width, 22.0),
            mode_badge,
            if production.replace_uboot {
                Color(246, 206, 134, 255)
            } else {
                Color(158, 232, 186, 255)
            },
            TextStyle {
                size: 12.5,
                weight: 600,
                family: FontFamily::Sans,
                ..TextStyle::default()
            },
        );

        body(
            f,
            rect(x, 198.0 - offset, width, 26.0),
            &format!("Progress · {}%", app.progress),
        );
        f.paint_rect(
            rect(x, 228.0 - offset, width, 5.0),
            2.5,
            Color(58, 58, 64, 255),
        );
        f.paint_rect(
            rect(x, 228.0 - offset, width * app.progress as f32 / 100.0, 5.0),
            2.5,
            if production.flash_error.is_some() {
                RED_BORDER
            } else {
                WHITE
            },
        );

        let preview_logs;
        let active_logs: &[String] = if app.preview {
            preview_logs = preview_install_logs(app.progress, production.replace_uboot);
            &preview_logs
        } else {
            &production.logs
        };
        let toggle = if self.log_open {
            format!("−  Installation log ({} lines)", active_logs.len())
        } else {
            format!("+  Installation log ({} lines)", active_logs.len())
        };
        if button(
            f,
            30,
            rect(x, 248.0 - offset, width, 34.0),
            &toggle,
            false,
            true,
        ) {
            self.log_open = !self.log_open;
        }
        let mut bottom = 290.0 - offset;
        if self.log_open {
            let log_rect = rect(x, bottom, width, log_box_h);
            draw_log_box(
                f,
                log_rect,
                active_logs,
                &mut self.log_scroll,
                &mut self.log_pinned,
            );
            bottom = log_rect.y + log_rect.height + 10.0;
        }
        let panel = if wide {
            rect(w * 0.48, 60.0, w * 0.475, h - 134.0)
        } else {
            rect(x, bottom + 8.0, width, (h - bottom - 70.0).max(225.0))
        };
        if panel.height < 80.0 {
            return;
        }
        f.paint_rect(panel, 22.0, Color(14, 15, 18, 218));
        let index = self.slide.unwrap_or((app.progress / 34) as usize);
        let input = f.input();
        if input.pressed && f.pointer_in(panel) {
            self.drag = input.pointer;
        }
        if input.cancelled {
            self.drag = None;
        }
        if input.released
            && let Some([from, from_y]) = self.drag.take()
            && let Some([to, to_y]) = input.pointer
        {
            if (to - from).abs() >= (panel.width * 0.055).clamp(14.0, 24.0)
                && (to - from).abs() > (to_y - from_y).abs()
            {
                self.slide =
                    Some((index as i32 - (to - from).signum() as i32).clamp(0, 2) as usize);
            }
        }
        let offset = self
            .drag
            .zip(input.pointer)
            .map_or(0.0, |([from, _], [to, _])| (to - from) * 0.9);
        let (heading, description) = [
            (
                "Open software",
                "SpectreOS brings an independent Linux system to phones.",
            ),
            (
                "Existing hardware",
                "Keep using a phone you already own with a new operating system.",
            ),
            (
                "Built for phones",
                "A touch-friendly interface keeps everyday tools close at hand.",
            ),
        ][index];
        f.within(panel, |f| {
            let left = panel.x + 22.0 + offset;
            let top = panel.y + (panel.height * 0.2).min(90.0);
            let art = (panel.height * 0.28).clamp(0.0, 145.0);
            if panel.height > 170.0 {
                f.paint_image(rect(left, top, art, art), ghost, ImageFit::Contain, 0.0);
            }
            let text_top = if panel.height > 170.0 {
                top + art + 9.0
            } else {
                panel.y + 7.0
            };
            title(
                f,
                rect(left, text_top, panel.width - 44.0, 36.0),
                heading,
                26.0,
                false,
            );
            body(
                f,
                rect(left, text_top + 38.0, panel.width - 44.0, 66.0),
                description,
            );
            body(
                f,
                rect(panel.x + 22.0, panel.y + panel.height - 29.0, 90.0, 23.0),
                &format!("{} / 3", index + 1),
            );
        });
    }
}

fn phone(
    f: &mut Frame<'_>,
    center: f32,
    bottom: f32,
    scale: f32,
    poco: bool,
    fastboot: Option<f64>,
) -> Rect {
    let (width, height) = if poco { (75.2, 155.5) } else { (69.4, 144.0) };
    let bounds = rect(
        center - width * scale / 2.0,
        bottom - height * scale,
        width * scale,
        height * scale,
    );
    let radius = if poco {
        bounds.width * 0.10
    } else {
        bounds.width * 0.13
    };
    f.paint_rect(bounds, radius, Color(111, 113, 124, 255));
    f.paint_rect(bounds.inset(1.0), radius - 1.0, Color(34, 35, 41, 255));
    let mut screen = bounds.inset(4.5);
    if poco {
        screen.height -= 3.0;
    }
    f.paint_rect(screen, (radius - 4.0).max(0.0), Color(18, 19, 25, 255));
    if poco {
        f.paint_rect(
            rect(
                center - screen.width * 0.23,
                screen.y,
                screen.width * 0.46,
                screen.height * 0.065,
            ),
            3.0,
            Color(5, 5, 7, 255),
        );
    } else {
        f.paint_rect(
            rect(screen.x + 6.0, screen.y + 6.0, 6.0, 6.0),
            3.0,
            Color(5, 5, 7, 255),
        );
    }
    if let Some(phase) = fastboot {
        let pressing = (1.1..3.2).contains(&phase);
        for (pos, active, length) in if poco {
            [
                (0.21, false, 0.08),
                (0.295, pressing, 0.08),
                (0.43, pressing, 0.11),
            ]
        } else {
            [
                (0.24, pressing, 0.11),
                (0.34, false, 0.08),
                (0.425, pressing, 0.08),
            ]
        } {
            f.paint_rect(
                rect(
                    bounds.x + bounds.width,
                    bounds.y + bounds.height * pos,
                    4.0,
                    bounds.height * length,
                ),
                2.0,
                if active {
                    WHITE
                } else {
                    Color(106, 108, 116, 255)
                },
            );
        }
        if phase >= 3.0 {
            title(
                f,
                rect(
                    screen.x,
                    screen.y + screen.height / 2.0 - 12.0,
                    screen.width,
                    24.0,
                ),
                "FASTBOOT",
                12.0,
                true,
            );
        }
        if phase >= 4.0 {
            f.paint_rect(rect(center - 2.0, bottom, 4.0, 19.0), 2.0, MUTED);
        }
    } else {
        f.paint_rect(
            rect(
                center - screen.width * 0.17,
                screen.y + screen.height - 8.0,
                screen.width * 0.34,
                2.0,
            ),
            1.0,
            MUTED,
        );
    }
    bounds
}

use crate::release;
use crate::sunfish_firmware::FACTORY_DOWNLOAD_PAGE;

struct Job<T, P = u32> {
    done: mpsc::Receiver<Result<T, String>>,
    progress: mpsc::Receiver<P>,
}

impl<T: Send + 'static, P: Send + 'static> Job<T, P> {
    fn start(work: impl FnOnce(mpsc::Sender<P>) -> Result<T, String> + Send + 'static) -> Self {
        let (done_tx, done) = mpsc::channel();
        let (progress_tx, progress) = mpsc::channel();
        std::thread::spawn(move || {
            let result = work(progress_tx);
            let _ = done_tx.send(result);
        });
        Self { done, progress }
    }

    fn poll(slot: &mut Option<Self>) -> Option<Result<T, String>> {
        let result = match slot.as_ref()?.done.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("Background task stopped unexpectedly".into())
            }
        };
        *slot = None;
        Some(result)
    }
}

fn open_external_url(url: &str) -> bool {
    use std::process::{Command, Stdio};
    Command::new("xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok()
}

fn preview_install_status(progress: u32, replace_uboot: bool) -> &'static str {
    if progress >= 100 {
        "Offline walkthrough complete. No device or files were changed."
    } else if progress < 12 && replace_uboot {
        "Simulated: erasing dtbo_b and writing verified U-Boot to boot_b…"
    } else if progress < 12 {
        "Simulated: verifying Fastboot device (keeping existing U-Boot)…"
    } else if progress < 88 {
        "Simulated: uploading and flashing sparse userdata splits…"
    } else {
        "Simulated: verifying final userdata split completion…"
    }
}

fn preview_install_logs(progress: u32, replace_uboot: bool) -> Vec<String> {
    let mut lines = Vec::new();
    let base: &[(u32, &str)] = &[
        (0, "[00:00] Offline preview mode — no USB commands are sent"),
        (
            2,
            "[00:01] Verified device: product=sunfish, is-userspace=no, unlocked=yes",
        ),
        (
            4,
            "[00:01] Active slot: b · max-download-size: 256 MiB · userdata: 117.7 GiB",
        ),
    ];
    for &(t, line) in base {
        if progress >= t {
            lines.push((*line).to_owned());
        }
    }
    if replace_uboot {
        for &(t, line) in &[
            (
                6,
                "[00:02] Validated bundled U-Boot (622,592 B, ARM64 + google,sunfish DTB)",
            ),
            (8, "[00:02] Erasing dtbo_b… Erased dtbo_b OK"),
            (
                10,
                "[00:03] Downloading U-Boot (608 KiB) -> Flashing boot_b OK",
            ),
        ] {
            if progress >= t {
                lines.push((*line).to_owned());
            }
        }
    } else if progress >= 6 {
        lines.push(
            "[00:02] Keeping existing U-Boot (boot and dtbo partitions untouched)".to_owned(),
        );
    }
    for &(t, line) in &[
        (
            14,
            "[00:03] Starting userdata flash: 12 splits (0.74 GiB total transfer)",
        ),
        (
            24,
            "[00:04] [2/12] Flashed userdata OK (0.12/0.74 GiB)",
        ),
        (
            42,
            "[00:05] [5/12] Flashed userdata OK (0.31/0.74 GiB)",
        ),
        (
            60,
            "[00:06] [7/12] Downloading 64.0 MiB sparse split to bootloader…",
        ),
        (
            78,
            "[00:07] [10/12] Flashed userdata OK (0.62/0.74 GiB)",
        ),
        (
            94,
            "[00:08] [12/12] Flashed userdata OK (0.74/0.74 GiB)",
        ),
        (100, "[00:09] Simulation complete — no device modified"),
    ] {
        if progress >= t {
            lines.push((*line).to_owned());
        }
    }
    lines
}

#[derive(Default)]
struct Production {
    factory_zip: Option<std::path::PathBuf>,
    archive_picker: Option<Job<Option<std::path::PathBuf>>>,
    browser_note: Option<&'static str>,
    selected_release: Option<release::Release>,
    include_prereleases: bool,
    releases: Vec<release::Release>,
    lookup: Option<Job<Vec<release::Release>>>,
    looked_up: bool,
    download: Option<Job<release::Image, release::Progress>>,
    download_progress: u32,
    download_status: String,
    image: Option<release::Image>,
    replace_uboot: bool,
    consent_accepted: bool,
    flash: Option<Job<(), release::Progress>>,
    flash_status: String,
    flash_error: Option<String>,
    logs: Vec<String>,
    log_started: Option<Instant>,
    error: Option<String>,
}

impl Production {
    fn has_active_job(&self) -> bool {
        self.lookup.is_some()
            || self.download.is_some()
            || self.archive_picker.is_some()
            || self.flash.is_some()
    }

    fn has_uboot(&self) -> bool {
        self.image
            .as_ref()
            .and_then(|img| img.uboot_info())
            .is_some()
    }

    fn uboot_summary(&self) -> Option<(&crate::sunfish_uboot::UBootInfo, &'static str)> {
        self.image.as_ref().and_then(|img| img.uboot_info())
    }

    fn push_log(&mut self, msg: &str) {
        let trimmed = msg.trim();
        if trimmed.is_empty() {
            return;
        }
        let started = *self.log_started.get_or_insert_with(Instant::now);
        let secs = started.elapsed().as_secs();
        let entry = format!("[{:02}:{:02}] {trimmed}", secs / 60, secs % 60);
        if self
            .logs
            .last()
            .is_some_and(|prev| prev.get(8..) == Some(trimmed))
        {
            return;
        }
        if self.logs.len() >= 250 {
            self.logs.remove(0);
        }
        self.logs.push(entry);
    }

    fn lookup(&mut self) {
        if !self.looked_up {
            self.looked_up = true;
            let include_prereleases = self.include_prereleases;
            self.lookup = Some(Job::start(move |_| {
                release::list(include_prereleases).map_err(|e| e.to_string())
            }));
        }
    }

    fn poll(&mut self, app: &mut Installer) {
        if let Some(result) = Job::poll(&mut self.lookup) {
            match result {
                Ok(items) => self.releases = items,
                Err(error) => self.error = Some(error),
            }
        }
        let mut download_events = Vec::new();
        if let Some(job) = &self.download {
            download_events.extend(job.progress.try_iter());
        }
        for progress in download_events {
            self.download_progress = progress.percent.min(100);
            if !progress.status.is_empty() {
                self.download_status = progress.status;
            }
            if let Some(line) = progress.log {
                self.push_log(&line);
            }
        }
        if let Some(result) = Job::poll(&mut self.archive_picker) {
            match result {
                Ok(Some(path)) => {
                    self.factory_zip = Some(path);
                    self.browser_note = None;
                    if let Some(release) = self.selected_release.clone() {
                        self.prepare_release(release);
                    }
                }
                Ok(None) => {}
                Err(error) => self.error = Some(error),
            }
        }
        if let Some(result) = Job::poll(&mut self.download) {
            match result {
                Ok(image) => {
                    self.image = Some(image);
                    self.replace_uboot = false;
                    self.consent_accepted = false;
                    app.pending_page = Some(Page::Fastboot);
                }
                Err(error) => {
                    self.push_log(&format!("Error: {error}"));
                    self.error = Some(error);
                }
            }
        }
        let mut flash_events = Vec::new();
        if let Some(job) = &self.flash {
            flash_events.extend(job.progress.try_iter());
        }
        for progress in flash_events {
            app.progress = progress.percent.min(99);
            if !progress.status.is_empty() {
                self.flash_status = progress.status;
            }
            if let Some(line) = progress.log {
                self.push_log(&line);
            }
        }
        if let Some(result) = Job::poll(&mut self.flash) {
            match result {
                Ok(()) => {
                    app.progress = 100;
                    self.flash_status = "Installation complete".into();
                    self.image = None;
                }
                Err(error) => {
                    self.push_log(&format!("Error: {error}"));
                    self.flash_error = Some(error);
                }
            }
        }
    }

    fn begin_flash(&mut self) -> bool {
        let Some(cloned) = self.image.as_ref().map(|image| image.for_transfer()) else {
            return false;
        };
        self.flash_error = None;
        self.consent_accepted = false;
        self.flash_status = "Starting Fastboot installation…".into();
        let options = release::FlashOptions {
            replace_uboot: self.replace_uboot,
        };
        self.push_log(if options.replace_uboot {
            "User accepted experimental risk — starting U-Boot + userdata installation"
        } else {
            "User accepted experimental risk — starting userdata installation (keeping existing U-Boot)"
        });
        let image = match cloned {
            Ok(image) => image,
            Err(error) => {
                self.push_log(&format!("Error: {error}"));
                self.flash_error = Some(error.to_string());
                return true;
            }
        };
        self.flash = Some(Job::start(move |progress| {
            release::flash(image, options, progress).map_err(|e| e.to_string())
        }));
        true
    }

    fn prepare_release(&mut self, release: release::Release) {
        self.selected_release = Some(release.clone());
        let factory_zip = self.factory_zip.clone();
        self.error = None;
        self.browser_note = None;
        self.image = None;
        self.replace_uboot = false;
        self.consent_accepted = false;
        self.download_progress = 0;
        self.download_status = "Preparing and verifying the SpectreOS image…".into();
        self.logs.clear();
        self.log_started = Some(Instant::now());
        self.push_log(&format!("Selected release {}", release.tag_name));
        self.download = Some(Job::start(move |progress| {
            release::download(release, progress, factory_zip).map_err(|e| e.to_string())
        }));
    }

    fn draw_versions(
        &mut self,
        f: &mut Frame<'_>,
        app: &Installer,
        b: Rect,
        size: f32,
        disk_info: &release::CacheDiskInfo,
        log_scroll: &mut f32,
        log_pinned: &mut bool,
    ) {
        title(
            f,
            rect(b.x, b.y, b.width, 54.0),
            if self.download.is_some() {
                "Preparing SpectreOS"
            } else {
                "Select a version"
            },
            size,
            false,
        );
        let status = if app.poco {
            "No Poco F1 image is available through this installer."
        } else if self.lookup.is_some() {
            "Checking GitHub for Pixel 4a releases…"
        } else if self.download.is_some() {
            if self.download_status.is_empty() {
                "Preparing and verifying the SpectreOS image…"
            } else {
                self.download_status.as_str()
            }
        } else if let Some(error) = &self.error {
            error
        } else if self.releases.is_empty() {
            "No installable Pixel 4a release has been published yet."
        } else {
            "Choose an official Pixel 4a release to download."
        };
        body(f, rect(b.x, b.y + 66.0, b.width, 65.0), status);
        if app.poco {
            return;
        }
        if self.download.is_some() {
            let y = b.y + 136.0;
            body(
                f,
                rect(b.x, y, b.width, 26.0),
                &format!("Progress · {}%", self.download_progress),
            );
            f.paint_rect(
                rect(b.x, y + 30.0, b.width, 5.0),
                2.5,
                Color(58, 58, 64, 255),
            );
            f.paint_rect(
                rect(
                    b.x,
                    y + 30.0,
                    b.width * self.download_progress as f32 / 100.0,
                    5.0,
                ),
                2.5,
                WHITE,
            );
            let log_w = (f.viewport().width - b.x * 2.0).clamp(b.width, 860.0);
            let notice_y = y + 46.0;
            draw_disk_activity_notice(f, rect(b.x, notice_y, log_w, 48.0), disk_info);
            let log_y = notice_y + 58.0;
            let log_h = (b.y + b.height - log_y).clamp(130.0, 290.0);
            draw_log_box(
                f,
                rect(b.x, log_y, log_w, log_h),
                &self.logs,
                log_scroll,
                log_pinned,
            );
            return;
        }
        let needs_archive = self.error.as_deref().is_some_and(|error| {
            error.starts_with("Download the official Pixel 4a")
                || error.starts_with("Expected the Google Pixel 4a")
        });
        if needs_archive {
            let open = self.archive_picker.is_some();
            if button(
                f,
                56,
                rect(b.x, b.y + 130.0, b.width, 40.0),
                if open {
                    "Waiting for file selection…"
                } else {
                    "Choose factory ZIP…"
                },
                true,
                !open,
            ) && !open
            {
                self.archive_picker = Some(Job::start(|_| {
                    Ok(rfd::FileDialog::new()
                        .set_title("Select the Google Pixel 4a factory ZIP")
                        .add_filter("Factory ZIP", &["zip"])
                        .pick_file())
                }));
            }
            if button(
                f,
                57,
                rect(b.x, b.y + 180.0, b.width, 40.0),
                "Open Google Factory Images",
                false,
                true,
            ) {
                self.browser_note = Some(if open_external_url(FACTORY_DOWNLOAD_PAGE) {
                    "Opened developers.google.com/android/images#sunfish in your browser. Click Acknowledge and download 13.0.0 (TQ3A.230805.001.S2)."
                } else {
                    "Open https://developers.google.com/android/images#sunfish in your browser, click Acknowledge, and download 13.0.0 (TQ3A.230805.001.S2)."
                });
            }
            let note = self.browser_note.unwrap_or(
                "Official page: developers.google.com/android/images#sunfish\nOnly the required Pixel 4a firmware blobs are extracted and cached locally.",
            );
            f.paragraph(
                rect(b.x, b.y + 234.0, b.width, 96.0),
                note,
                Color(162, 165, 174, 255),
                TextStyle {
                    size: 13.0,
                    family: FontFamily::Sans,
                    ..TextStyle::default()
                },
                19.0,
            );
            return;
        }
        for (i, release) in self.releases.iter().enumerate() {
            let tag = release.tag_name.trim_start_matches("sunfish-v");
            let prerelease_label;
            let label = if release.prerelease {
                prerelease_label = format!("{tag} · Prerelease");
                prerelease_label.as_str()
            } else {
                tag
            };
            if button(
                f,
                50 + i as u64,
                rect(b.x, b.y + 133.0 + i as f32 * 48.0, b.width, 40.0),
                label,
                true,
                true,
            ) {
                self.prepare_release(release.clone());
                return;
            }
        }
        let after_list_y = b.y + 133.0 + self.releases.len().max(1) as f32 * 48.0 + 12.0;
        let notice_w = (f.viewport().width - b.x * 2.0).clamp(b.width, 640.0);
        if after_list_y + 116.0 <= b.y + b.height + 10.0 {
            draw_disk_space_banner(f, rect(b.x, after_list_y, notice_w, 56.0), disk_info);
            draw_disk_activity_notice(
                f,
                rect(b.x, after_list_y + 64.0, notice_w, 48.0),
                disk_info,
            );
        }
        if self.lookup.is_none()
            && self.error.is_some()
            && self.releases.is_empty()
            && button(
                f,
                55,
                rect(b.x, b.y + 133.0, b.width, 40.0),
                "Retry",
                true,
                true,
            )
        {
            self.looked_up = false;
            self.error = None;
        }
    }
}
