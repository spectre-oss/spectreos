//! Phone Metro controls. Application state stays with the caller. Replay
//! commands on a Frame, or consume them directly in a platform painter.
use crate::{Color, DrawCommand as D, Image, Rect, SystemIcon, TextStyle};
pub const WHITE: Color = Color(255, 255, 255, 255);
pub const BLACK: Color = Color(0, 0, 0, 255);
pub const MUTED: Color = Color(174, 174, 174, 255);
pub const SURFACE: Color = Color(26, 28, 29, 255);
pub const BLUE: Color = Color(51, 102, 255, 255);
pub fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}
pub fn center(r: Rect, size: f32) -> Rect {
    rect(
        r.x + (r.width - size) / 2.,
        r.y + (r.height - size) / 2.,
        size,
        size,
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Span {
    Small,
    Square,
    Wide,
    Large,
}
impl Span {
    pub fn cells(self) -> (usize, usize) {
        match self {
            Self::Small => (1, 1),
            Self::Square => (2, 2),
            Self::Wide => (4, 2),
            Self::Large => (4, 4),
        }
    }
}
/// Six half-size columns as on the Lumia in "show more tiles" mode.
pub struct Grid {
    pub width: f32,
    pub gap: f32,
}
impl Grid {
    /// Align the repeating pitch before laying out tiles. Rounding each
    /// individual edge would leave intermittent wider gutters.
    pub fn snapped(&self, pixels_per_unit: f32) -> Self {
        let pitch = (self.width + self.gap) / 6.;
        let snap = |v: f32| (v * pixels_per_unit).round() / pixels_per_unit;
        let gap = snap(self.gap);
        Self {
            width: snap(pitch) * 6. - gap,
            gap,
        }
    }
    pub fn at(&self, col: usize, row: usize, size: Span) -> Rect {
        let (w, h) = size.cells();
        let pitch = (self.width + self.gap) / 6.;
        rect(
            col as f32 * pitch,
            row as f32 * pitch,
            w as f32 * pitch - self.gap,
            h as f32 * pitch - self.gap,
        )
    }
}
#[derive(Clone, Copy)]
pub enum Symbol<'a> {
    Bitmap(fn() -> Image),
    Explorer,
    Handset,
    Icon(SystemIcon),
    Glyph(&'a str),
    None,
}
/// Filled Metro handset. The outline uses a 34-unit square so its center
/// stays on the tile center even on hosts that substitute an emoji font.
fn handset(color: Color) -> Image {
    use std::sync::OnceLock;
    static WHITE_HANDSET: OnceLock<Image> = OnceLock::new();
    let raster = || {
        const PATH: &[(f32, f32)] = &[
            (0., 4.7),
            (4.5, 0.2),
            (6.5, 0.),
            (11.9, 4.9),
            (12.3, 7.1),
            (8.5, 11.),
            (9.2, 14.),
            (11., 16.2),
            (18.8, 24.1),
            (21.6, 25.9),
            (26.1, 21.5),
            (28., 21.5),
            (33.7, 26.8),
            (34., 28.8),
            (29.3, 33.3),
            (25., 34.),
            (19., 32.6),
            (13.5, 29.3),
            (8.2, 24.6),
            (4.1, 19.1),
            (1.2, 13.8),
            (0., 10.),
            (0., 4.7),
        ];
        // Odd-even scan conversion at 3× for the expanding launch tile.
        const SIDE: usize = 102;
        let mut pixels = vec![0; SIDE * SIDE * 4];
        let mut intersections = Vec::new();
        for row in 0..SIDE {
            let y = (row as f32 + 0.5) / 3.;
            intersections.clear();
            for pair in PATH.windows(2) {
                let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
                if (y0 > y) != (y1 > y) {
                    intersections
                        .push(((x0 + (x1 - x0) * (y - y0) / (y1 - y0)) * 3.).round() as usize);
                }
            }
            intersections.sort_unstable();
            for span in intersections.chunks_exact(2) {
                for x in span[0]..span[1] {
                    let i = 4 * (row * SIDE + x);
                    pixels[i..i + 4].copy_from_slice(&[color.0, color.1, color.2, color.3]);
                }
            }
        }
        Image::rgba(SIDE as u32, SIDE as u32, pixels).unwrap()
    };
    if color == WHITE {
        WHITE_HANDSET.get_or_init(raster).clone()
    } else {
        raster()
    }
}

pub struct Tile<'a> {
    pub title: &'a str,
    pub symbol: Symbol<'a>,
    pub fill: Color,
    pub count: u32,
}
pub struct Target<A> {
    /// Separate checkbox semantics from the accessible name.
    pub check: Option<controls::Check>,
    pub bounds: Rect,
    pub label: String,
    pub action: A,
}
/// One physical contact. Bounds distinguish controls sharing an action.
/// Inversion follows contact immediately, while compression eases separately.
#[derive(Clone, Copy, Debug)]
pub struct PressFeedback {
    pub bounds: Rect,
    pub down: bool,
    pub compression: f32,
}

pub struct Phone<A> {
    pub press: Option<PressFeedback>,
    pub accent: Color,
    pub commands: Vec<D>,
    pub targets: Vec<Target<A>>,
}
impl<A> Phone<A> {
    pub fn new(accent: Color) -> Self {
        Self {
            accent,
            press: None,
            commands: vec![],
            targets: vec![],
        }
    }
    /// Release the previous scene's resources, retaining command and
    /// hit-target capacity for the next frame.
    pub fn begin_frame(&mut self, accent: Color) {
        self.commands.clear();
        self.targets.clear();
        self.press = None;
        self.accent = accent;
    }
    pub fn hit(&self, p: [f32; 2]) -> Option<&A> {
        self.targets
            .iter()
            .rev()
            .find(|t| t.bounds.contains(p))
            .map(|t| &t.action)
    }
    pub fn target(&mut self, bounds: Rect, label: &str, action: A) {
        self.targets.push(Target {
            check: None,
            bounds,
            label: label.into(),
            action,
        })
    }
    pub fn fill(&mut self, bounds: Rect, color: Color) {
        self.commands.push(D::RoundedRect {
            bounds,
            radius: 0.,
            color,
        })
    }
    pub fn stroke(&mut self, bounds: Rect, color: Color, width: f32) {
        self.commands.push(D::Outline {
            bounds,
            radius: 0.,
            width,
            color,
        })
    }
    pub fn line(&mut self, from: [f32; 2], to: [f32; 2], width: f32, color: Color) {
        self.commands.push(D::Line {
            from,
            to,
            width,
            color,
        })
    }
    pub fn text(&mut self, bounds: Rect, text: &str, size: f32, color: Color, align: u8) {
        self.commands.push(D::Text {
            bounds,
            text: text.into(),
            color,
            style: TextStyle {
                size,
                weight: if size >= 24. { 300 } else { 400 },
                align,
                ..Default::default()
            },
        })
    }
    pub fn image(&mut self, bounds: Rect, image: Image) {
        self.commands.push(D::Image {
            bounds,
            image,
            color: WHITE,
            radius: 0.,
            uv: [0., 0., 1., 1.],
        })
    }
    pub fn symbol(&mut self, r: Rect, s: Symbol, color: Color) {
        match s {
            Symbol::Bitmap(image) => self.image(r, image()),
            Symbol::Icon(i) => self.image(r, crate::icons::system_icon_image(i, color)),
            Symbol::Glyph(g) => self.text(r, g, r.height * 0.86, color, 1),
            Symbol::Handset => self.image(center(r, r.width.min(r.height) * 0.8), handset(color)),
            Symbol::Explorer => {
                let b = |x: f32, y: f32, w: f32, h: f32| {
                    rect(
                        r.x + x * r.width,
                        r.y + y * r.height,
                        w * r.width,
                        h * r.height,
                    )
                };
                self.fill(b(0.04, 0.13, 0.33, 0.07), color);
                self.fill(b(0.04, 0.245, 0.92, 0.14), color);
                for (x, y, w) in [(0.04, 0.38, 0.11), (0.21, 0.45, 0.10), (0.37, 0.62, 0.26)] {
                    self.fill(b(x, y, w, 0.85 - y), color);
                    if x < 0.37 {
                        self.fill(b(1. - w - x, y, w, 0.85 - y), color);
                    }
                }
                self.fill(b(0.31, 0.45, 0.38, 0.10), color);
            }
            Symbol::None => (),
        }
    }
    pub fn tile(&mut self, r: Rect, t: Tile, action: A) {
        self.tile_scaled(r, t, 1., action);
    }
    /// Scale content inside an already contracted tile. Keep the wallpaper
    /// and hit bounds in screen space while the label and icon shrink.
    pub fn tile_scaled(&mut self, r: Rect, t: Tile, scale: f32, action: A) {
        self.fill(r, t.fill);
        let small = r.height < 80. * scale;
        self.symbol(
            center(r, scale * if small { 34. } else { 49. }),
            t.symbol,
            WHITE,
        );
        // The bottom captions clip out of the return wave between
        // samples 68 and 70 (return-to-start.mp4, 450 × 800).
        if !small {
            self.text(
                rect(
                    r.x + 7. * scale,
                    r.y + r.height - 21. * scale,
                    r.width - 12. * scale,
                    21. * scale,
                ),
                t.title,
                12. * scale,
                WHITE,
                0,
            )
        }
        let mut label = t.title.to_owned();
        if t.count > 0 {
            let badge = if t.count > 99 {
                "99+".into()
            } else {
                t.count.to_string()
            };
            self.text(
                rect(r.x, r.y + 2. * scale, r.width - 5. * scale, 18. * scale),
                &badge,
                14. * scale,
                WHITE,
                2,
            );
            label.push_str(&format!(", {}", t.count))
        }
        self.target(r, &label, action)
    }
    /// Draw in final hit geometry. Only the pressed control consumes the
    /// visual feedback, leaving nearby controls with the same action alone.
    pub fn with_press(&mut self, r: Rect, paint: impl FnOnce(&mut Self, bool)) {
        let Some(feedback) = self.press.filter(|p| p.bounds == r) else {
            paint(self, false);
            return;
        };
        self.press = None;
        let k = feedback.compression.clamp(0., 1.);
        if k > 0. {
            self.begin_pose(r, motion::Pose::zoom(1. - 0.02 * k, 1.));
        }
        paint(self, feedback.down);
        if k > 0. {
            self.end_pose();
        }
    }
    pub fn button(&mut self, r: Rect, label: &str, action: A) {
        self.controls(controls::Plane::Dark)
            .surface_button(r, label, action)
    }
    pub fn command(&mut self, r: Rect, label: &str, s: Symbol, action: A) {
        self.with_press(r, |u, down| {
            if down {
                u.fill(r, WHITE);
            }
            u.symbol(center(r, 27.), s, if down { BLACK } else { WHITE });
            u.target(r, label, action)
        })
    }
    pub fn pivot(&mut self, r: Rect, label: &str, s: Symbol, active: bool, action: A) {
        let c = if active { self.accent } else { MUTED };
        self.symbol(center(rect(r.x, r.y, r.width, r.height - 17.), 23.), s, c);
        self.text(
            rect(r.x, r.y + r.height - 23., r.width, 18.),
            label,
            12.,
            c,
            1,
        );
        if active {
            self.fill(rect(r.x, r.y + r.height - 3., r.width, 3.), c)
        }
        self.target(r, label, action)
    }
    pub fn row(&mut self, r: Rect, title: &str, detail: &str, s: Symbol, action: A) {
        self.row_theme(r, title, detail, s, false, action)
    }
    pub fn row_theme(
        &mut self,
        r: Rect,
        title: &str,
        detail: &str,
        s: Symbol,
        light: bool,
        action: A,
    ) {
        self.symbol(center(rect(r.x, r.y, 50., r.height), 35.), s, self.accent);
        self.text(
            rect(r.x + 56., r.y + 9., r.width - 60., 26.),
            title,
            17.,
            if light { BLACK } else { WHITE },
            0,
        );
        self.text(
            rect(r.x + 56., r.y + 34., r.width - 60., 20.),
            detail,
            13.,
            if light { Color(85, 85, 85, 255) } else { MUTED },
            0,
        );
        self.target(r, title, action)
    }
    pub fn search_text_bounds(r: Rect) -> Rect {
        rect(r.x + 10., r.y, r.width - 46., r.height)
    }
    pub fn search(&mut self, r: Rect, hint: &str, value: &str, focused: bool, action: A) {
        self.fill(r, WHITE);
        self.stroke(r, if focused { self.accent } else { MUTED }, 2.);
        self.text(
            Self::search_text_bounds(r),
            if value.is_empty() && !focused {
                hint
            } else {
                value
            },
            16.,
            if value.is_empty() {
                Color(100, 100, 100, 255)
            } else {
                BLACK
            },
            0,
        );
        self.symbol(
            rect(r.x + r.width - 28., r.y + (r.height - 21.) / 2., 21., 21.),
            Symbol::Icon(SystemIcon::Search),
            BLACK,
        );
        self.target(r, hint, action)
    }
    pub fn switch(&mut self, r: Rect, title: &str, on: bool, action: A) {
        self.switch_at(r, title, on, if on { 1. } else { 0. }, action)
    }
    pub fn switch_at(&mut self, r: Rect, title: &str, on: bool, position: f32, action: A) {
        self.controls(controls::Plane::Dark)
            .switch_at(r, title, on, position, action)
    }
    pub fn quick_action(&mut self, r: Rect, title: &str, i: SystemIcon, on: bool, action: A) {
        self.quick_action_theme(r, title, i, on, false, action)
    }
    pub fn quick_action_theme(
        &mut self,
        r: Rect,
        title: &str,
        i: SystemIcon,
        on: bool,
        light: bool,
        action: A,
    ) {
        let ink = if light && !on { BLACK } else { WHITE };
        self.fill(
            r,
            if on {
                self.accent
            } else if light {
                Color(203, 206, 203, 255)
            } else {
                Color(48, 48, 48, 255)
            },
        );
        self.symbol(rect(r.x + 4., r.y + 4., 16., 16.), Symbol::Icon(i), ink);
        self.text(
            rect(r.x + 4., r.y + r.height - 20., r.width - 8., 19.),
            title,
            11.,
            ink,
            0,
        );
        self.target(r, title, action)
    }
    pub fn progress(&mut self, r: Rect, value: f32) {
        self.fill(r, SURFACE);
        self.fill(
            Rect {
                width: r.width * value.clamp(0., 1.),
                ..r
            },
            self.accent,
        )
    }
}
impl Grid {
    /// Place tiles in two-cell bands, filling each 2x2 small-tile group
    /// before the next column. Occupancy is one six-bit mask per row.
    pub fn pack(&self, spans: impl IntoIterator<Item = Span>) -> Vec<Rect> {
        let spans = spans.into_iter().collect::<Vec<_>>();
        Self::pack_cells(spans.iter().copied())
            .into_iter()
            .zip(spans)
            .map(|([x, y], s)| self.at(x, y, s))
            .collect()
    }
    pub fn pack_cells(spans: impl IntoIterator<Item = Span>) -> Vec<edit::Cell> {
        let mut rows = Vec::<u8>::new();
        let mut positions = Vec::new();
        for span in spans {
            let (w, h) = span.cells();
            let mut band = 0;
            'search: loop {
                rows.resize(rows.len().max(band + h + 1), 0);
                for group in [0, 2, 4] {
                    for row in band..band + if h == 1 { 2 } else { 1 } {
                        for col in group..group + if w == 1 { 2 } else { 1 } {
                            if col + w > 6 {
                                continue;
                            }
                            let mask = ((1 << w) - 1) << col;
                            if rows[row..row + h].iter().all(|v| v & mask == 0) {
                                for bits in &mut rows[row..row + h] {
                                    *bits |= mask
                                }
                                positions.push([col, row]);
                                break 'search;
                            }
                        }
                    }
                }
                band += 2;
            }
        }
        positions
    }
}
mod shell;
pub use shell::{Entrance, StatusOffsets};
pub mod browser;
pub mod camera;
pub mod clock;
pub mod controls;
pub mod drawer;
pub mod edit;
pub mod finder;
pub mod folder;
pub mod groups;
pub mod keyboard;
pub mod legacy;
pub mod light_phone;
pub mod menu;
pub mod messaging;
pub mod motion;
pub mod people;
pub mod preview;
pub mod reach;
pub mod slider;
pub mod split_view;
pub mod tasks;
pub mod wp8;

pub mod app;
pub mod layout;
pub mod live;
