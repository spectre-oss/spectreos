//! Phone 8 layouts. These opt-in timings are fitted to handheld footage,
//! not the projection curves used by the default shell.
mod components;
use super::{
    Phone, Rect, Span, Symbol, WHITE,
    layout::{ContentPresenter, Panorama},
    motion::{IN, OUT},
    rect,
};
use crate::timing::Easing;
pub use components::*;

/// Store walkthrough at 1.3–2.2 s, Lumia 520 at 5.0–6.0 s.
/// Lower rows clear first. The selected tile remains alone before the page opens.
pub const TILE_END: f32 = 350.;
pub const APP_START: f32 = 415.;
pub const LAUNCH_END: f32 = 710.;
pub const RETURN_END: f32 = 640.;
// Use a gentler acceleration than the shell fade. At half time the
// tile has already started folding, while the tapped tile is still flat.
const FOLD: Easing = Easing::Cubic([0.42, 0., 0.78, 0.62]);
const UNFOLD: Easing = Easing::Cubic([0.26, 0.2, 0.34, 1.]);
pub fn departure(ms: f32, view: Rect, tile: Rect, selected: bool) -> f32 {
    let y = ((tile.y - view.y) / view.height.max(1.)).clamp(0., 1.);
    let x = ((tile.x - view.x) / view.width.max(1.)).clamp(0., 1.);
    if selected {
        FOLD.sample((ms - 235.) / (TILE_END - 235.))
    } else {
        let delay = (1. - y) * 62. + (1. - x) * 18.;
        FOLD.sample((ms - delay) / 135.)
    }
}
/// Start returns in columns from the leading edge (Lumia 520, 8.3–8.74 s).
pub fn arrival(ms: f32, view: Rect, tile: Rect) -> f32 {
    let x = ((tile.x - view.x) / view.width.max(1.)).clamp(0., 1.);
    let y = ((tile.y - view.y) / view.height.max(1.)).clamp(0., 1.);
    1. - IN.sample((ms - 165. - x * 158. - y * 55.) / 262.)
}
pub fn app_turn(ms: f32, entering: bool) -> f32 {
    if entering {
        1. - UNFOLD.sample((ms - APP_START) / (LAUNCH_END - APP_START))
    } else {
        OUT.sample(ms / 165.)
    }
}

/// WP8.1 Settings at 2:06.3–2:07.2. Times relative to the first
/// departing tile. Keep the system strip outside these projections.
pub const CLEAR81: f32 = 300.;
pub const START81: f32 = 465.;
pub const ENTRY81: f32 = 183.;
pub const END81: f32 = START81 + 390.;

pub fn departure81(ms: f32, view: Rect, tile: Rect, selected: bool) -> f32 {
    if selected {
        return FOLD.sample((ms - 212.) / (CLEAR81 - 212.));
    }
    let y = ((tile.y - view.y) / view.height.max(1.)).clamp(0., 1.);
    let x = ((tile.x - view.x) / view.width.max(1.)).clamp(0., 1.);
    FOLD.sample((ms - (1. - y) * 157. - (1. - x) * 48.) / 95.)
}

pub fn turn81(elapsed: f32) -> f32 {
    1. - UNFOLD.sample(elapsed / ENTRY81)
}

/// The header leads the list. Only allocate a layer for moving bands.
pub fn entrance_band<A>(
    u: &mut Phone<A>,
    view: Rect,
    band: Rect,
    elapsed: f32,
    index: usize,
    paint: impl FnOnce(&mut Phone<A>),
) {
    let delay = if index == 0 {
        0.
    } else {
        42. + (index - 1).min(10) as f32 * 23.
    };
    let t = 1. - UNFOLD.sample((elapsed - delay) / 118.);
    if t >= 1. {
        return;
    }
    if t == 0. {
        paint(u);
        return;
    }
    // A band turns around its own baseline region, keeping the system strip clear.
    let plane = LaunchPlane::tile(rect(view.x, band.y, view.width, band.height), t);
    plane.show(u, band, paint);
}

/// Tiles turn toward a shared left edge. The app unfolds around the
/// centre of the viewport. Keep the faces solid until nearly edge-on.
pub struct LaunchPlane {
    transform: crate::projective::ProjectiveTransform,
    amount: f32,
}
impl LaunchPlane {
    pub fn tile(view: Rect, amount: f32) -> Self {
        Self::new(view, view.x, amount)
    }
    pub fn app(view: Rect, amount: f32) -> Self {
        Self::new(view, view.x + view.width * 0.5, amount)
    }
    fn new(view: Rect, x: f32, amount: f32) -> Self {
        let amount = amount.clamp(0., 1.);
        let transform = crate::projective::ProjectiveTransform::camera_view(
            [x as f64, (view.y + view.height * 0.5) as f64],
            [0.; 2],
            [
                1. / (1. + 0.25 * (89.9 * amount as f64).to_radians().sin()),
                1.,
            ],
            [0., -89.9 * amount as f64, 0.],
            (view.width.max(1.) * 4.) as f64,
        )
        .unwrap();
        Self { transform, amount }
    }
    pub fn bounds(&self, r: Rect) -> Option<Rect> {
        if self.amount >= 1. {
            return None;
        }
        let [x, y, w, h] =
            self.transform
                .map_rect([r.x as f64, r.y as f64, r.width as f64, r.height as f64])?;
        Some(rect(x as f32, y as f32, w as f32, h as f32))
    }
    /// Pair with Phone::end_pose. Only buffer the individual tile.
    pub fn begin<A>(&self, u: &mut Phone<A>, bounds: Rect) {
        if self.amount == 0. || self.amount == 1. {
            u.begin_pose(bounds, super::motion::Pose::fade(1. - self.amount));
            return;
        }
        let matrix = self
            .transform
            .coefficients()
            .map(|row| row.map(|v| v as f32));
        u.commands.push(super::D::PushProjective { matrix });
        u.commands.push(super::D::PushLayer {
            bounds,
            alpha: ((1. - self.amount) * 4.).min(1.),
        });
    }
}

/// Four half-width cells rather than the six used by the newer Start screen.
/// First-fit packing fills holes left by resized tiles in stable pin order.
pub struct StartGrid {
    pub area: Rect,
    pub gap: f32,
}
impl StartGrid {
    pub fn pack(&self, items: impl IntoIterator<Item = Span>) -> Vec<Rect> {
        let pitch = (self.area.width + self.gap) / 4.;
        let mut rows: Vec<u8> = Vec::new();
        let mut result = Vec::new();
        for size in items {
            let (w, h) = size.cells();
            let mask = (1u8 << w) - 1;
            let mut y = 0;
            let x = loop {
                rows.resize(rows.len().max(y + h), 0);
                if let Some(x) =
                    (0..=4 - w).find(|x| rows[y..y + h].iter().all(|row| row & (mask << x) == 0))
                {
                    break x;
                }
                y += 1;
            };
            for row in &mut rows[y..y + h] {
                *row |= mask << x
            }
            result.push(rect(
                self.area.x + x as f32 * pitch,
                self.area.y + y as f32 * pitch,
                w as f32 * pitch - self.gap,
                h as f32 * pitch - self.gap,
            ));
        }
        result
    }
}

/// Store walkthrough (ZHoH-dNMm98, 1.70–2.45 s). The compressed face
/// opens first, then the panorama coasts left under the faster title.
pub const HUB_START: f32 = 420.;
pub const HUB_DURATION: f32 = 750.;
#[derive(Clone, Copy, Debug)]
pub struct HubEntrance {
    pub scale: [f32; 2],
    pub title: f32,
    pub section: f32,
    pub command: f32,
}
impl HubEntrance {
    pub fn at(ms: f32) -> Self {
        // Normalized screen dimensions sampled from the handheld clip.
        const KEYS: [(f32, [f32; 4]); 9] = [
            (0., [0.05, 0.40, 0.90, 0.79]),
            (50., [0.42, 0.55, 0.90, 0.79]),
            (100., [0.78, 0.66, 0.90, 0.77]),
            (167., [0.93, 0.80, 0.89, 0.69]),
            (233., [0.98, 0.89, 0.78, 0.56]),
            (333., [1., 0.97, 0.52, 0.36]),
            (466., [1., 1., 0.20, 0.135]),
            (600., [1., 1., 0.046, 0.032]),
            (750., [1., 1., 0., 0.]),
        ];
        let i = KEYS
            .partition_point(|(time, _)| *time < ms)
            .clamp(1, KEYS.len() - 1);
        let (a, from) = KEYS[i - 1];
        let (b, to) = KEYS[i];
        let t = ((ms - a) / (b - a)).clamp(0., 1.);
        let [x, y, title, section]: [f32; 4] =
            std::array::from_fn(|j| from[j] + (to[j] - from[j]) * t);
        Self {
            scale: [x, y],
            title,
            section,
            command: 1. - UNFOLD.sample((ms - 91.) / 125.),
        }
    }
}
/// A panorama title travels more slowly than its sections. The next
/// section is intentionally visible and interactive inside the viewport.
pub struct Hub {
    pub view: Rect,
    pub position: f32,
    pub peek: f32,
}
impl Hub {
    pub fn show<A>(
        &self,
        u: &mut Phone<A>,
        title: &str,
        sections: &[&str],
        paint: impl FnMut(&mut Phone<A>, usize, Rect),
    ) {
        self.show_entering(u, title, sections, HubEntrance::at(HUB_DURATION), paint)
    }
    pub fn show_entering<A>(
        &self,
        u: &mut Phone<A>,
        title: &str,
        sections: &[&str],
        entry: HubEntrance,
        mut paint: impl FnMut(&mut Phone<A>, usize, Rect),
    ) {
        let r = self.view;
        ContentPresenter(r).show(u, |u, r| {
            let first = u.targets.len();
            let growing = entry.scale != [1., 1.];
            if growing {
                u.commands.push(super::D::PushTransform {
                    origin: [r.x + r.width * 0.36, r.y + r.height * 0.36],
                    translate: [0., 0.],
                    scale: entry.scale,
                    rotation_rad: 0.,
                });
            }
            let x = r.x + 16. - self.position * 38. + entry.title * r.width;
            u.text(rect(x, r.y - 17., r.width * 3., 122.), title, 92., WHITE, 0);
            let area = rect(r.x, r.y + 103., r.width, (r.height - 103.).max(0.));
            let pitch = (r.width - self.peek).max(1.);
            let offset = entry.section * r.width;
            if offset > 0.
                && let Some(previous) = sections.last()
            {
                let left = area.x + offset - pitch + 17.;
                u.text(
                    rect(left, area.y, pitch - 17., 51.),
                    previous,
                    36.,
                    WHITE,
                    0,
                );
                u.text(
                    rect(left, area.y + 60., pitch - 17., 32.),
                    "Loading...",
                    20.,
                    WHITE,
                    0,
                );
            }
            Panorama::sections(area, self.position - offset / pitch, self.peek).show(
                u,
                sections.len(),
                |u, i, b| {
                    u.text(
                        rect(b.x + 17., b.y, b.width - 17., 51.),
                        sections[i],
                        36.,
                        WHITE,
                        0,
                    );
                    let body = rect(
                        b.x + 18.,
                        b.y + 60.,
                        (b.width - 20.).max(0.),
                        (b.height - 60.).max(0.),
                    );
                    ContentPresenter(body).show(u, |u, b| paint(u, i, b))
                },
            );
            if growing {
                u.commands.push(super::D::PopTransform);
                u.targets.truncate(first);
            }
        })
    }
}
/// Variable-width pivot headers. Supply measured label advances including
/// the inter-label space so partial swipes move both labels together.
pub fn pivot<A>(
    u: &mut Phone<A>,
    area: Rect,
    identity: &str,
    labels: &[(&str, f32)],
    position: f32,
    action: impl Fn(usize) -> A,
) {
    pivot_plane(
        u,
        area,
        identity,
        labels,
        position,
        super::controls::Plane::Dark,
        action,
    )
}
pub fn pivot_plane<A>(
    u: &mut Phone<A>,
    area: Rect,
    identity: &str,
    labels: &[(&str, f32)],
    position: f32,
    plane: super::controls::Plane,
    action: impl Fn(usize) -> A,
) {
    ContentPresenter(area).show(u, |u, r| {
        u.text(
            rect(r.x + 16., r.y + 3., r.width - 32., 24.),
            identity,
            14.,
            plane.ink(),
            0,
        );
        let mut x = r.x + 14.
            - labels
                .iter()
                .enumerate()
                .map(|(i, (_, w))| w * (position - i as f32).clamp(0., 1.))
                .sum::<f32>();
        for (i, &(title, w)) in labels.iter().enumerate() {
            let b = rect(x, r.y + 22., w, 66.);
            let active = (1. - (position - i as f32).abs()).max(0.);
            u.text(b, title, 46., plane.muted().mix(plane.ink(), active), 0);
            u.target(b, title, action(i));
            x += w
        }
    })
}
/// Centered circular command enclosure used by the WP8 app bar.
pub fn command<A>(u: &mut Phone<A>, slot: Rect, label: &str, symbol: Symbol<'_>, action: A) {
    u.with_press(slot, |u, down| {
        let ring = super::center(slot, 35.);
        u.commands.push(super::D::Outline {
            bounds: ring,
            radius: 17.5,
            width: 2.,
            color: WHITE,
        });
        if down {
            u.fill(super::center(slot, 22.), u.accent)
        }
        // Font metrics place the plus above the optical center on some hosts.
        let x = ring.x + ring.width * 0.5;
        let y = ring.y + ring.height * 0.5;
        match symbol {
            Symbol::Glyph("+" | "＋") => {
                u.line([x - 8., y], [x + 8., y], 2., WHITE);
                u.line([x, y - 8.], [x, y + 8.], 2., WHITE);
            }
            Symbol::Glyph(arrow @ ("←" | "→")) => {
                let d = if arrow == "→" { 1. } else { -1. };
                u.line([x - 8. * d, y], [x + 8. * d, y], 2., WHITE);
                for dy in [-7., 7.] {
                    u.line([x + d, y + dy], [x + 8. * d, y], 2., WHITE);
                }
            }
            _ => u.symbol(super::center(slot, 22.), symbol, WHITE),
        }
        u.target(slot, label, action)
    })
}

/// Phone 8.1 square alarm toggle. Keep the entire row-end slot tappable.
pub fn square_switch<A>(u: &mut Phone<A>, slot: Rect, title: &str, on: bool, t: f32, action: A) {
    let x = slot.x + (slot.width - 64.) * 0.5;
    let t = t.clamp(0., 1.);
    let y = slot.y + (slot.height - 27.) * 0.5;
    u.stroke(rect(x, y, 64., 27.), WHITE, 2.);
    u.fill(
        rect(x + 4., y + 4., 56., 19.),
        super::BLACK.mix(u.accent, t),
    );
    u.fill(rect(x - 1. + 52. * t, y - 2., 14., 31.), WHITE);
    u.target(
        slot,
        &format!("{title}, {}", if on { "On" } else { "Off" }),
        action,
    );
}

/// Sample from one elapsed clock. App selection and navigation history
/// belong to the caller. A settled frame needs no further animation ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transition {
    Classic,
    Page,
    Staggered,
    Panorama,
    Return,
}
pub enum Phase {
    Tiles,
    Gap,
    Plane(LaunchPlane),
    Bands(f32),
    Hub(HubEntrance),
    Returning(f32),
    Settled,
}
impl Transition {
    pub fn delay(self) -> f32 {
        match self {
            Self::Classic => APP_START,
            Self::Page | Self::Staggered => START81,
            Self::Panorama => HUB_START,
            Self::Return => 0.,
        }
    }
    pub fn duration(self) -> f32 {
        match self {
            Self::Classic => LAUNCH_END,
            Self::Page => START81 + ENTRY81,
            Self::Staggered => END81,
            Self::Panorama => HUB_START + HUB_DURATION,
            Self::Return => RETURN_END,
        }
    }
    pub fn sample(self, view: Rect, age: f32, classic_tiles: bool, reduced: bool) -> Phase {
        if reduced || age >= self.duration() {
            return Phase::Settled;
        }
        if self == Self::Return {
            return Phase::Returning(app_turn(age, false));
        }
        if age < self.delay() {
            return if age < if classic_tiles { TILE_END } else { CLEAR81 } {
                Phase::Tiles
            } else {
                Phase::Gap
            };
        }
        let elapsed = age - self.delay();
        match self {
            Self::Classic => Phase::Plane(LaunchPlane::app(view, app_turn(age, true))),
            Self::Page => Phase::Plane(LaunchPlane::tile(view, turn81(elapsed))),
            Self::Staggered => Phase::Bands(elapsed),
            Self::Panorama => Phase::Hub(HubEntrance::at(elapsed)),
            Self::Return => unreachable!(),
        }
    }
}
impl LaunchPlane {
    pub fn show<A>(&self, u: &mut Phone<A>, bounds: Rect, paint: impl FnOnce(&mut Phone<A>)) {
        let first = u.targets.len();
        self.begin(u, bounds);
        paint(u);
        u.end_pose();
        for target in &mut u.targets[first..] {
            target.bounds = self.bounds(target.bounds).unwrap_or_default();
        }
    }
}
