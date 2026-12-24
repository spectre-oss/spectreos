//! Composable phone 8 page chrome and list templates. Bounds are logical units.
use super::super::{Color, D, MUTED, SURFACE, center, controls::Plane, layout::MetroPage};
use super::{Phone, Rect, Symbol, WHITE, command, rect, square_switch};

/// Pass the safe area, e.g. MetroPage::phone(w,h).content.
pub struct PageLayout {
    pub header: Rect,
    pub body: Rect,
    pub bar: Rect,
}
impl PageLayout {
    pub fn new(view: Rect, header: f32, bar: f32) -> Self {
        let header = header.clamp(0., view.height.max(0.));
        let bar = bar.clamp(0., (view.height - header).max(0.));
        let page = MetroPage::new(view, Default::default(), header, bar, 0.);
        Self {
            header: rect(view.x, view.y, view.width, header),
            body: page.content,
            bar: page.commands,
        }
    }
    pub fn heading<A>(&self, u: &mut Phone<A>, identity: &str, title: &str, plane: Plane) {
        let r = self.header;
        let width = (r.width - 30.).max(0.);
        u.text(
            rect(r.x + 15., r.y, width, 28.),
            identity,
            15.,
            plane.ink(),
            0,
        );
        u.text(
            rect(r.x + 13., r.y + 22., width, 66.),
            title,
            49.,
            plane.ink(),
            0,
        );
    }
}

pub struct AppBar(pub Rect);
impl AppBar {
    pub fn slot(&self, index: usize, count: usize) -> Option<Rect> {
        if index >= count {
            return None;
        }
        let r = self.0;
        let w = (r.width / count as f32).min(66.);
        Some(rect(
            r.x + (r.width - w * count as f32) * 0.5 + w * index as f32,
            r.y,
            w,
            r.height,
        ))
    }
    /// Commands share the center of the bar. Overflow occupies the trailing edge.
    pub fn show<A: Copy>(
        &self,
        u: &mut Phone<A>,
        items: &[(&str, Symbol<'_>, A)],
        overflow: Option<(&str, A)>,
    ) {
        let r = self.0;
        u.fill(r, SURFACE);
        let edge = if overflow.is_some() {
            r.height.min(r.width * 0.25)
        } else {
            0.
        };
        let group = AppBar(rect(r.x + edge, r.y, r.width - 2. * edge, r.height));
        for (i, &(label, icon, action)) in items.iter().enumerate() {
            command(u, group.slot(i, items.len()).unwrap(), label, icon, action);
        }
        if let Some((label, action)) = overflow {
            let slot = rect(r.x + r.width - edge, r.y, edge, r.height);
            u.with_press(slot, |u, down| {
                for dx in [-7., 0., 7.] {
                    let mut dot = center(slot, 3.5);
                    dot.x += dx;
                    u.commands.push(D::Ellipse {
                        bounds: dot,
                        color: if down { u.accent } else { WHITE },
                    });
                }
                u.target(slot, label, action)
            });
        }
    }
}

pub fn settings_row<A>(
    u: &mut Phone<A>,
    r: Rect,
    name: &str,
    detail: &str,
    plane: Plane,
    action: A,
) {
    let w = (r.width - 34.).max(0.);
    u.text(rect(r.x + 16., r.y, w, 34.), name, 26., plane.ink(), 0);
    u.text(
        rect(r.x + 17., r.y + 32., w, 22.),
        detail,
        14.,
        plane.muted(),
        0,
    );
    u.target(r, name, action);
}
pub struct AlarmRow<'a> {
    pub time: &'a str,
    pub description: &'a str,
    pub repeat: &'a str,
    pub enabled: bool,
    pub position: f32,
}
impl AlarmRow<'_> {
    pub fn show<A>(&self, u: &mut Phone<A>, r: Rect, edit: A, toggle: A) {
        let width = (r.width - 110.).max(0.);
        for (text, y, h, size, color) in [
            (self.time, 0., 36., 25., WHITE),
            (self.description, 31., 22., 15., WHITE),
            (self.repeat, 52., 19., 14., MUTED),
        ] {
            u.text(
                rect(r.x + 16., r.y + y, (width - 20.).max(0.), h),
                text,
                size,
                color,
                0,
            );
        }
        u.target(
            rect(r.x, r.y, width, r.height.min(90.)),
            &format!("Edit {}", self.time),
            edit,
        );
        square_switch(
            u,
            rect(r.x + width, r.y, 103., 64.),
            self.time,
            self.enabled,
            self.position,
            toggle,
        );
    }
}
pub fn story_row<A>(
    u: &mut Phone<A>,
    r: Rect,
    title: &str,
    category: &str,
    source: &str,
    accent: Color,
    action: A,
) {
    for (text, y, h, size, color) in [
        (title, 0., 38., 22., WHITE),
        (category, 38., 26., 16., accent),
        (source, 65., 19., 13., MUTED),
    ] {
        u.text(
            rect(r.x + 16., r.y + y, (r.width - 32.).max(0.), h),
            text,
            size,
            color,
            0,
        );
    }
    u.target(r, title, action)
}
pub fn app_row<A>(u: &mut Phone<A>, row: Rect, label: &str, symbol: Symbol<'_>) {
    let b = rect(row.x, row.y + (row.height - 45.) * 0.5, 45., 45.);
    u.fill(b, u.accent);
    u.symbol(center(b, 27.), symbol, WHITE);
    u.text(
        rect(row.x + 55., row.y, (row.width - 55.).max(0.), row.height),
        label,
        19.,
        WHITE,
        0,
    )
}
pub struct ForecastDay<'a> {
    pub label: &'a str,
    pub high: i32,
    pub low: i32,
    pub cloudy: bool,
}
pub fn forecast<A>(u: &mut Phone<A>, r: Rect, days: &[ForecastDay<'_>]) {
    if days.is_empty() {
        return;
    }
    let w = r.width / days.len() as f32;
    let h = r.height;
    for (
        i,
        ForecastDay {
            label,
            high,
            low,
            cloudy,
        },
    ) in days.iter().enumerate()
    {
        let x = r.x + i as f32 * w;
        for (t, s) in [
            (0., label.to_string()),
            (0.52, format!("{high}°")),
            (0.75, format!("{low}°")),
        ] {
            u.text(
                rect(x, r.y + h * t, w, h * 0.22),
                &s,
                (w * 0.225).min(16.),
                WHITE,
                1,
            );
        }
        let sun = center(rect(x, r.y + h * 0.22, w, h * 0.3), w * 0.29);
        u.commands.push(D::Ellipse {
            bounds: sun,
            color: Color(255, 214, 44, 255),
        });
        if *cloudy {
            for dx in [-0.1, 0., 0.12] {
                u.commands.push(D::Ellipse {
                    bounds: rect(sun.x + dx * w, sun.y + w * 0.14, w * 0.21, w * 0.16),
                    color: WHITE,
                });
            }
        }
    }
}
use crate::Image;
pub fn store_bag() -> Image {
    static ICON: std::sync::OnceLock<Image> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        let mut pixels = Vec::new();
        for y in 0..96 {
            for x in 0..96 {
                let dx = (x as f32 - 48.).abs();
                let handle = (13. ..18.).contains(&dx.hypot(y as f32 - 28.)) && y <= 28;
                let body = (27..86).contains(&y) && dx < 31. + (y - 27) as f32 * 0.05;
                let cut = dx > 1.5 && dx < 15. && (2..16).contains(&(y - 56i32).abs());
                pixels.extend([255, 255, 255, if handle || body && !cut { 255 } else { 0 }])
            }
        }
        Image::rgba(96, 96, pixels).unwrap()
    })
    .clone()
}

use super::super::{Span, Span::*, layout};
pub enum TileFace<'a> {
    Mosaic,
    Mail,
    Calendar(u32),
    Icon(Symbol<'a>),
}
impl TileFace<'_> {
    /// Paint over the caller's tile background so wallpaper can remain visible.
    pub fn paint<A>(self, u: &mut Phone<A>, b: Rect, span: Span, fill: Color, caption: &str) {
        match self {
            Self::Mosaic => {
                let mosaic = layout::GridView::new(b, 4, b.height / 4., 0.);
                for j in 0..16 {
                    u.fill(
                        mosaic.cell(j),
                        fill.mix(WHITE, [0.05, 0.28, 0.14, 0.42, 0.18][(j * 7 + j / 4) % 5]),
                    )
                }
            }
            Self::Mail => {
                let r = center(b, 34.);
                let y = r.y + 6.;
                u.stroke(rect(r.x, y, 34., 22.), WHITE, 2.);
                for x in [r.x, r.x + 34.] {
                    u.line([x, y], [r.x + 17., y + 13.], 2., WHITE);
                }
            }
            Self::Calendar(day) => {
                u.text(
                    rect(b.x + 12., b.y + b.height - 81., b.width - 20., 80.),
                    &day.to_string(),
                    68.,
                    WHITE,
                    2,
                );
            }
            Self::Icon(symbol) => u.symbol(
                center(b, if span == Small { 35. } else { 68. }),
                symbol,
                WHITE,
            ),
        }
        if span != Small {
            u.text(
                rect(b.x + 8., b.y + b.height - 27., b.width - 16., 24.),
                caption,
                14.,
                WHITE,
                0,
            )
        }
    }
}
pub struct WeatherTile<'a> {
    pub city: &'a str,
    pub condition: &'a str,
    pub temperature: &'a str,
    pub details: [&'a str; 2],
    pub caption: &'a str,
    pub days: &'a [ForecastDay<'a>],
}
impl WeatherTile<'_> {
    pub fn paint<A>(&self, u: &mut Phone<A>, r: Rect, side: usize) {
        let h = r.height;
        let x = r.x + 9.;
        u.fill(
            r,
            if side == 0 {
                Color(19, 80, 183, 255)
            } else {
                Color(25, 65, 191, 255)
            },
        );
        let wide = r.width > r.height * 1.5;
        if side == 0 {
            u.text(
                rect(x, r.y + 4., r.width - 16., h * 0.18),
                self.city,
                h * 0.108,
                WHITE,
                0,
            );
            u.text(
                rect(x, r.y + h * 0.19, r.width - 16., h * 0.14),
                self.condition,
                h * 0.09,
                WHITE,
                0,
            );
            u.text(
                rect(x, r.y + h * 0.3, h * 0.86, h * 0.51),
                self.temperature,
                h * 0.46,
                WHITE,
                0,
            );
            if wide {
                for (j, t) in self.details.iter().enumerate() {
                    u.text(
                        rect(
                            x + h * 0.9,
                            r.y + h * (0.39 + j as f32 * 0.17),
                            r.width - h * 0.98,
                            h * 0.17,
                        ),
                        t,
                        h * 0.093,
                        WHITE,
                        0,
                    );
                }
            }
        } else {
            forecast(u, rect(x - 5., r.y + 5., r.width - 8., h * 0.77), self.days)
        }
        u.text(
            rect(x, r.y + h * 0.8, r.width - 16., h * 0.2),
            if side == 0 { self.caption } else { self.city },
            h * 0.09,
            WHITE,
            0,
        );
    }
}
