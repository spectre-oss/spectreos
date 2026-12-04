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

    let smoke_archive = smoke && std::env::var("BHOO_SMOKE_PAGE").as_deref() == Ok("archive");
    let start_page = if smoke {
        match std::env::var("BHOO_SMOKE_PAGE").as_deref() {
            Ok("phone") => Page::Phone,
            Ok("version") | Ok("archive") => Page::Version,
            Ok("fastboot") => Page::Fastboot,
            Ok("install") => Page::Install,
            _ => Page::Intro,
        }
    } else {
        Page::Intro
    };
    let mut installer = Installer {
        page: start_page,
        preview,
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
    let mut generation = 0;
    let mut pending = false;
    let mut next_check = Instant::now();
    let mut next_aurora = 0.0_f64;
    window::run_with_background(
        WindowOptions {
            title: "SpectreOS Installer".into(),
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
                    installer.progress = 0;
                    installer.detection = Detection::Waiting;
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
            if installer.page == Page::Fastboot && preview && frame.time() - view.entered > 2.6 {
                installer.detection = Detection::DemoReady;
            }
            if installer.page == Page::Fastboot
                && !preview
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

            if !preview {
                production.poll(&mut installer);
                if installer.page == Page::Version && !installer.poco {
                    production.lookup();
                }
            }
            if installer.page == Page::Install && preview {
                installer.progress =
                    (((frame.time() - view.entered) / 9.0) * 100.0).clamp(0.0, 100.0) as u32;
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

#[derive(Default)]
struct View {
    entered: f64,
    search: String,
    log_open: bool,
    slide: Option<usize>,
    drag: Option<[f32; 2]>,
    exit_at: Option<f64>,
    scroll: f32,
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
        f.styled_text(
            rect(0.0, 17.0, w, 30.0),
            "SpectreOSS",
            WHITE,
            TextStyle {
                align: 1,
                ..TextStyle::default()
            },
        );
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
                title(f, rect(x, y, width, 54.0), "SpectreOS", heading_size, false);
                body(
                    f,
                    rect(x, y + 65.0, width, 55.0),
                    "An independent Linux operating system for phones.",
                );
                body(
                    f,
                    rect(x, y + 113.0, width, 55.0),
                    "Open software for the hardware you already own.",
                );
                if button(
                    f,
                    2,
                    rect(x, y + 176.0, width, 40.0),
                    "Continue",
                    true,
                    true,
                ) {
                    app.pending_page = Some(Page::Phone);
                }
                let size = if wide {
                    (w * 0.33).min(420.0).min(h * 0.72)
                } else {
                    125.0
                };
                let ghost_y = if wide {
                    (h - size) / 2.0
                } else {
                    (y + 230.0).min(h - size - 15.0)
                };
                let ghost_x = if wide {
                    (w * 0.57).max(w / 2.0 + 50.0)
                } else {
                    w - size - 25.0
                };
                f.paint_tinted_image(
                    rect(ghost_x, ghost_y + (1.0 - fade) * 22.0, size, size),
                    ghost,
                    ImageFit::Contain,
                    0.0,
                    Color(255, 255, 255, 220),
                );
            }
            Page::Phone => self.phone_picker(f, app, w, h, heading_size),
            Page::Version if !app.preview => {
                production.draw_versions(f, app, rect(x, y, width, h - y), heading_size);
            }
            Page::Version => {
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
            }
            Page::Fastboot => {
                let scroll = if wide {
                    0.0
                } else {
                    self.scroll_offset(f, w, h, 610.0)
                };
                let y = y - scroll;
                title(
                    f,
                    rect(x, y, width, 54.0),
                    "Enter Fastboot Mode",
                    heading_size,
                    false,
                );
                body(
                    f,
                    rect(x, y + 64.0, width, 44.0),
                    &format!("1. Power off your {}.", app.phone_name()),
                );
                body(
                    f,
                    rect(x, y + 108.0, width, 64.0),
                    "2. Hold Volume Down and Power together until Fastboot appears.",
                );
                body(
                    f,
                    rect(x, y + 168.0, width, 48.0),
                    "3. Connect a USB data cable to this computer.",
                );
                body(f, rect(x, y + 222.0, width, 54.0), app.fastboot_status());
                if app.preview
                    && button(
                        f,
                        6,
                        rect(x, y + 276.0, width, 40.0),
                        "Simulate installation",
                        true,
                        app.detection == Detection::DemoReady,
                    )
                {
                    app.pending_page = Some(Page::Install);
                }
                if !app.preview && app.detection == Detection::Ready && production.image.is_some() {
                    let (label, note) = if production.confirm {
                        (
                            "Erase userdata and install",
                            "Existing files will be erased. Do not disconnect the phone during installation.",
                        )
                    } else {
                        (
                            "I have compatible U-Boot installed",
                            "Compatible Sunfish U-Boot must already be installed.",
                        )
                    };
                    body(f, rect(x, y + 267.0, width, 46.0), note);
                    if button(f, 10, rect(x, y + 318.0, width, 40.0), label, true, true) {
                        if production.confirm {
                            if production.begin_flash() {
                                app.pending_page = Some(Page::Install);
                            }
                        } else {
                            production.confirm = true;
                        }
                    }
                } else if !app.preview {
                    production.confirm = false;
                }
                let scale = if wide {
                    (h / 405.0).clamp(0.7, 1.6)
                } else {
                    0.68
                };
                let phase = if f.reduced_motion() { 5.0 } else { t % 7.0 };
                let phone = phone(
                    f,
                    if wide { w * 0.76 } else { w * 0.5 },
                    if wide {
                        (h * 0.64).min(h - 82.0)
                    } else {
                        y + 450.0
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
            Page::Install => self.install(f, app, ghost, w, h, wide, production),
        }
        if fade < 1.0 {
            f.pop_layer();
        }
        if app.page != Page::Intro {
            let footer = rect(0.0, (h - 54.0).max(0.0), w, 54.0);
            f.paint_rect(footer, 0.0, Color(20, 20, 23, 255));
            f.paint_rect(rect(0.0, footer.y, w, 1.0), 0.0, Color(84, 84, 91, 255));
            if app.page == Page::Install {
                if app.progress < 100 && production.flash_error.is_none() {
                    f.paragraph(rect(x, footer.y + 6.0, (w - 2.0 * x).max(0.0), 46.0),
                        "Do not interrupt installation. Stopping midway can leave the phone unable to boot.",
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
                _ => None,
            };
            if button(
                f,
                3,
                rect(x, footer.y + 8.0, 75.0, 38.0),
                "Back",
                false,
                previous.is_some(),
            ) {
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
        let narrow_extent = 280.0 + if self.log_open { 92.0 } else { 0.0 } + 315.0;
        let offset = if wide {
            0.0
        } else {
            self.scroll_offset(f, w, h, narrow_extent)
        };
        let x = (w * 0.05).clamp(24.0, 82.0);
        let width = if wide { w * 0.35 - x } else { w - x * 2.0 };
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
        title(f, rect(x, 66.0 - offset, width, 48.0), heading, 29.0, false);
        body(
            f,
            rect(x, 128.0 - offset, width, 56.0),
            if let Some(error) = &production.flash_error {
                error
            } else if app.preview {
                "Offline walkthrough. No device or files are changed."
            } else if app.progress == 100 {
                "Reboot the phone to start SpectreOS."
            } else {
                "Writing the verified SpectreOS image to Pixel 4a."
            },
        );
        body(
            f,
            rect(x, 184.0 - offset, width, 28.0),
            &format!("Progress · {}%", app.progress),
        );
        f.paint_rect(
            rect(x, 218.0 - offset, width, 4.0),
            2.0,
            Color(58, 58, 64, 255),
        );
        f.paint_rect(
            rect(x, 218.0 - offset, width * app.progress as f32 / 100.0, 4.0),
            2.0,
            WHITE,
        );
        let toggle = if self.log_open {
            "−  Installation log"
        } else {
            "+  Installation log"
        };
        if button(
            f,
            30,
            rect(x, 238.0 - offset, width, 34.0),
            toggle,
            false,
            true,
        ) {
            self.log_open = !self.log_open;
        }
        let mut bottom = 280.0 - offset;
        if self.log_open {
            for (threshold, line) in [
                (0, "Preparing the image"),
                (25, "Writing the system image"),
                (65, "Verifying the installation"),
                (
                    100,
                    if app.preview {
                        "Simulation complete"
                    } else {
                        "Userdata image written"
                    },
                ),
            ] {
                if app.progress >= threshold {
                    f.styled_text(
                        rect(x, bottom, width, 23.0),
                        line,
                        MUTED,
                        TextStyle {
                            size: 13.0,
                            family: FontFamily::Monospace,
                            ..TextStyle::default()
                        },
                    );
                    bottom += 23.0;
                }
            }
        }
        let panel = if wide {
            rect(w * 0.4, 64.0, w * 0.55, h - 138.0)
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
    confirm: bool,
    flash: Option<Job<()>>,
    flash_error: Option<String>,
    error: Option<String>,
}

impl Production {
    fn has_active_job(&self) -> bool {
        self.lookup.is_some()
            || self.download.is_some()
            || self.archive_picker.is_some()
            || self.flash.is_some()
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
        if let Some(job) = &self.download
            && let Some(progress) = job.progress.try_iter().last()
        {
            self.download_progress = progress.percent.min(100);
            if !progress.status.is_empty() {
                self.download_status = progress.status;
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
                    app.pending_page = Some(Page::Fastboot);
                }
                Err(error) => self.error = Some(error),
            }
        }
        if let Some(job) = &self.flash
            && let Some(progress) = job.progress.try_iter().last()
        {
            app.progress = progress.min(99);
        }
        if let Some(result) = Job::poll(&mut self.flash) {
            match result {
                Ok(()) => {
                    app.progress = 100;
                    self.image = None;
                }
                Err(error) => self.flash_error = Some(error),
            }
        }
    }

    fn begin_flash(&mut self) -> bool {
        let Some(image) = &self.image else {
            return false;
        };
        self.flash_error = None;
        self.confirm = false;
        let image = match image.for_transfer() {
            Ok(image) => image,
            Err(error) => {
                self.flash_error = Some(error.to_string());
                return true;
            }
        };
        self.flash = Some(Job::start(move |progress| {
            release::flash(image, progress).map_err(|e| e.to_string())
        }));
        true
    }

    fn prepare_release(&mut self, release: release::Release) {
        self.selected_release = Some(release.clone());
        let factory_zip = self.factory_zip.clone();
        self.error = None;
        self.browser_note = None;
        self.image = None;
        self.download_progress = 0;
        self.download_status = "Preparing and verifying the SpectreOS image…".into();
        self.download = Some(Job::start(move |progress| {
            release::download(release, progress, factory_zip).map_err(|e| e.to_string())
        }));
    }

    fn draw_versions(&mut self, f: &mut Frame<'_>, app: &Installer, b: Rect, size: f32) {
        title(
            f,
            rect(b.x, b.y, b.width, 54.0),
            "Select a version",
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
            let y = b.y + 139.0;
            body(
                f,
                rect(b.x, y, b.width, 28.0),
                &format!("{}%", self.download_progress),
            );
            f.paint_rect(
                rect(b.x, y + 30.0, b.width, 4.0),
                2.0,
                Color(58, 58, 64, 255),
            );
            f.paint_rect(
                rect(
                    b.x,
                    y + 30.0,
                    b.width * self.download_progress as f32 / 100.0,
                    4.0,
                ),
                2.0,
                WHITE,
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
