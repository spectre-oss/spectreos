//! Composable phone controls. The app supplies actions and owns values.
//! See docs/metro-design-system/components and the WP7 Application Bar guide.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Plane {
    #[default]
    Dark,
    Light,
}
impl Plane {
    pub fn ink(self) -> Color {
        if self == Self::Dark { WHITE } else { BLACK }
    }
    pub fn canvas(self) -> Color {
        if self == Self::Dark { BLACK } else { WHITE }
    }
    pub fn muted(self) -> Color {
        if self == Self::Dark {
            MUTED
        } else {
            Color(85, 85, 85, 255)
        }
    }
    pub fn surface(self) -> Color {
        if self == Self::Dark {
            SURFACE
        } else {
            Color(236, 236, 236, 255)
        }
    }
}
/// Pick the more legible black or white foreground on an opaque swatch.
pub fn on_color(c: Color) -> Color {
    let linear = |v: u8| {
        let v = v as f32 / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    if 0.2126 * linear(c.0) + 0.7152 * linear(c.1) + 0.0722 * linear(c.2) > 0.179 {
        BLACK
    } else {
        WHITE
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Standard,
    Primary,
    Toggle(bool),
    Link,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Check {
    Off,
    Mixed,
    On,
}
impl Check {
    pub fn aggregate(items: impl IntoIterator<Item = bool>) -> Self {
        let mut values = items.into_iter();
        let Some(first) = values.next() else {
            return Self::Off;
        };
        if values.any(|v| v != first) {
            Self::Mixed
        } else if first {
            Self::On
        } else {
            Self::Off
        }
    }
    pub fn next_value(self) -> bool {
        self != Self::On
    }
}
#[derive(Clone, Copy)]
pub struct Command<'a, A> {
    pub label: &'a str,
    pub symbol: Symbol<'a>,
    pub action: Option<A>,
}
/// Labels, focus and errors remain separate from the editable buffer.
/// Secret fields always omit the value from the accessibility target.
pub struct Field<'a> {
    pub label: &'a str,
    pub value: &'a str,
    pub hint: &'a str,
    pub error: Option<&'a str>,
    pub focused: bool,
    pub secret: bool,
}
pub struct Controls<'a, A> {
    ui: &'a mut Phone<A>,
    pub plane: Plane,
}
impl<A> Phone<A> {
    pub fn controls(&mut self, plane: Plane) -> Controls<'_, A> {
        Controls { ui: self, plane }
    }
}
fn inset(r: Rect, x: f32) -> Rect {
    rect(r.x + x, r.y, (r.width - 2. * x).max(0.), r.height)
}
fn trailing(r: Rect, w: f32) -> (Rect, Rect) {
    let split = (r.width - w).max(0.);
    (
        rect(r.x, r.y, split, r.height),
        rect(r.x + split, r.y, r.width - split, r.height),
    )
}
impl<A> Controls<'_, A> {
    /// Settings rows and their controls use the same plane, even while
    /// another page is being composited in the same frame.
    pub fn row(&mut self, r: Rect, title: &str, detail: &str, s: Symbol, action: A) {
        self.ui
            .row_theme(r, title, detail, s, self.plane == Plane::Light, action)
    }
    pub fn checkbox(&mut self, r: Rect, label: &str, checked: bool, action: A) {
        self.check_box(
            r,
            label,
            if checked { Check::On } else { Check::Off },
            action,
        );
    }
    pub fn surface_button(&mut self, r: Rect, label: &str, action: A) {
        let p = self.plane;
        self.ui.with_press(r, |u, down| {
            u.fill(r, if down { p.ink() } else { p.surface() });
            u.stroke(r, if down { p.ink() } else { p.muted() }, 1.);
            u.text(r, label, 17., if down { p.canvas() } else { p.ink() }, 1);
            u.target(r, label, action)
        })
    }
    pub fn radio(&mut self, r: Rect, label: &str, selected: bool, action: A) {
        let p = self.plane;
        let u = &mut self.ui;
        let mark = center(rect(r.x, r.y, 24., r.height), 24.);
        u.commands.push(D::Outline {
            bounds: mark,
            radius: 12.,
            width: 2.,
            color: if selected { u.accent } else { p.ink() },
        });
        if selected {
            u.commands.push(D::Ellipse {
                bounds: center(mark, 12.),
                color: u.accent,
            })
        }
        u.text(
            rect(r.x + 36., r.y, r.width - 36., r.height),
            label,
            17.,
            p.ink(),
            0,
        );
        u.target(
            r,
            &format!(
                "{label}, {}",
                if selected { "selected" } else { "unselected" }
            ),
            action,
        )
    }
    pub fn switch_at(&mut self, r: Rect, title: &str, on: bool, position: f32, action: A) {
        let p = self.plane;
        let u = &mut self.ui;
        let t = position.clamp(0., 1.);
        let x = r.x + r.width - 106.;
        let y = r.y + r.height / 2. - 10.;
        u.text(
            rect(r.x, r.y, r.width - 112., r.height),
            title,
            17.,
            p.ink(),
            0,
        );
        u.commands.push(D::RoundedRect {
            bounds: rect(x, y, 44., 20.),
            radius: 10.,
            color: p.canvas().mix(u.accent, t),
        });
        u.commands.push(D::Outline {
            bounds: rect(x, y, 44., 20.),
            radius: 10.,
            width: 1.5,
            color: if p == Plane::Light {
                p.ink().mix(u.accent, t)
            } else {
                p.ink()
            },
        });
        u.commands.push(D::Ellipse {
            bounds: rect(x + 4. + 23. * t, y + 3.5, 13., 13.),
            color: p.ink().mix(WHITE, t),
        });
        let state = if on { "On" } else { "Off" };
        u.text(rect(x + 54., r.y, 48., r.height), state, 16., p.ink(), 0);
        u.target(r, &format!("{title}, {state}"), action)
    }
    pub fn button(&mut self, r: Rect, label: &str, kind: Button, action: Option<A>) {
        let p = self.plane;
        let enabled = action.is_some();
        let paint = |u: &mut Phone<A>, down: bool| {
            let active = matches!(kind, Button::Primary | Button::Toggle(true));
            let (bg, fg) = if !enabled {
                (p.canvas(), p.muted())
            } else if down {
                (p.ink(), p.canvas())
            } else if active {
                (u.accent, on_color(u.accent))
            } else {
                (p.canvas(), p.ink())
            };
            if kind == Button::Link {
                let ink = if enabled && !down { u.accent } else { fg };
                if down {
                    u.fill(r, bg)
                }
                u.text(r, label, 17., ink, 0);
                let y = r.y + r.height * 0.5 + 12.;
                u.line(
                    [r.x, y],
                    [r.x + (label.chars().count() as f32 * 9.).min(r.width), y],
                    1.,
                    ink,
                );
            } else {
                u.fill(r, bg);
                if !active || !enabled {
                    u.stroke(r, fg, 2.)
                }
                let mut text = inset(r, 10.);
                if let Button::Toggle(value) = kind {
                    if value {
                        u.text(rect(text.x, r.y, 24., r.height), "✓", 19., fg, 1)
                    }
                    text.x += 28.;
                    text.width = (text.width - 28.).max(0.);
                }
                u.text(text, label, 17., fg, 1);
            }
            if let Some(a) = action {
                let name = match kind {
                    Button::Toggle(v) => format!("{label}, {}", if v { "on" } else { "off" }),
                    _ => label.to_owned(),
                };
                u.target(r, &name, a)
            }
        };
        if enabled {
            self.ui.with_press(r, paint)
        } else {
            paint(self.ui, false)
        }
    }
    pub fn split_button(&mut self, r: Rect, label: &str, run: A, options: A) {
        let (main, arrow) = trailing(r, 48.);
        self.button(main, label, Button::Standard, Some(run));
        self.icon_button(
            arrow,
            Command {
                label: &format!("{label} options"),
                symbol: Symbol::Glyph("⌄"),
                action: Some(options),
            },
        );
        self.ui.stroke(arrow, self.plane.ink(), 2.);
    }
    pub fn icon_button(&mut self, r: Rect, c: Command<'_, A>) {
        let p = self.plane;
        let Some(action) = c.action else {
            self.ui.symbol(center(r, 24.), c.symbol, p.muted());
            return;
        };
        self.ui.with_press(r, |u, down| {
            if down {
                u.fill(r, p.ink())
            }
            u.symbol(
                center(r, 24.),
                c.symbol,
                if down { p.canvas() } else { p.ink() },
            );
            u.target(r, c.label, action)
        });
    }
    pub fn check_box(&mut self, r: Rect, label: &str, value: Check, action: A) {
        let p = self.plane;
        self.ui.with_press(r, |u, down| {
            // Keep the 24-unit footprint fixed. Strokes straddle their
            // path, so inset the empty outline by half its width.
            let m = center(rect(r.x, r.y, 24., r.height), 24.);
            let ink = p.ink();
            if down {
                u.fill(m, p.muted());
            } else if value != Check::Off {
                u.fill(m, u.accent);
            } else {
                u.stroke(center(m, 22.), ink, 2.);
            }
            if value != Check::Off {
                let mark = on_color(if down { p.muted() } else { u.accent });
                if value == Check::Mixed {
                    u.fill(rect(m.x + 5., m.y + 10.5, 14., 3.), mark);
                } else {
                    // A font-independent tick. Overlap the two flat caps at the elbow.
                    u.line([m.x + 4.5, m.y + 11.5], [m.x + 10.5, m.y + 17.5], 2.5, mark);
                    u.line(
                        [m.x + 8.75, m.y + 17.5],
                        [m.x + 19.5, m.y + 6.75],
                        2.5,
                        mark,
                    );
                }
            }
            u.text(
                rect(r.x + 36., r.y, r.width - 36., r.height),
                label,
                17.,
                ink,
                0,
            );
            u.targets.push(Target {
                bounds: r,
                label: label.into(),
                action,
                check: Some(value),
            });
        });
    }
    pub fn chip(&mut self, r: Rect, label: &str, selected: bool, toggle: A, remove: Option<A>) {
        let (main, end) = trailing(r, if remove.is_some() { 48. } else { 0. });
        self.button(main, label, Button::Toggle(selected), Some(toggle));
        if let Some(a) = remove {
            self.icon_button(
                end,
                Command {
                    label: &format!("Remove {label}"),
                    symbol: Symbol::Glyph("×"),
                    action: Some(a),
                },
            )
        }
    }
    /// One target per segment. Return the occupied height after wrapping.
    pub fn segments(
        &mut self,
        r: Rect,
        labels: &[&str],
        selected: usize,
        action: impl Fn(usize) -> A,
    ) -> f32 {
        if labels.is_empty() {
            return 0.;
        }
        let cols = labels.len().min((r.width / 96.).floor().max(1.) as usize);
        let width = r.width / cols as f32;
        for (i, label) in labels.iter().enumerate() {
            let b = rect(
                r.x + (i % cols) as f32 * width,
                r.y + (i / cols) as f32 * 48.,
                width,
                48.,
            );
            self.button(b, label, Button::Toggle(i == selected), Some(action(i)));
        }
        labels.len().div_ceil(cols) as f32 * 48.
    }
    pub fn rating(&mut self, r: Rect, value: u8, rate: impl Fn(u8) -> A, clear: Option<A>) {
        let w = (r.width / if clear.is_some() { 6. } else { 5. }).min(64.);
        for n in 1..=5 {
            let b = rect(r.x + (n - 1) as f32 * w, r.y, w, r.height);
            let label = format!("{n} of 5{}", if value == n { ", selected" } else { "" });
            self.icon_button(
                b,
                Command {
                    label: &label,
                    symbol: Symbol::Glyph(if n <= value { "★" } else { "☆" }),
                    action: Some(rate(n)),
                },
            );
        }
        if let Some(a) = clear {
            self.icon_button(
                rect(r.x + 5. * w, r.y, w, r.height),
                Command {
                    label: "Clear rating",
                    symbol: Symbol::Glyph("×"),
                    action: Some(a),
                },
            )
        }
    }
    pub fn field(&mut self, r: Rect, f: Field<'_>, focus: A) {
        let p = self.plane;
        let u = &mut self.ui;
        u.text(rect(r.x, r.y, r.width, 24.), f.label, 15., p.muted(), 0);
        let b = rect(r.x, r.y + 28., r.width, 48.);
        let error = if p == Plane::Dark {
            Color(255, 132, 124, 255)
        } else {
            Color(182, 29, 25, 255)
        };
        u.fill(b, p.surface());
        u.stroke(
            b,
            if f.error.is_some() {
                error
            } else if f.focused {
                u.accent
            } else {
                p.muted()
            },
            2.,
        );
        let value = if f.secret {
            "•".repeat(f.value.chars().count().min(128))
        } else {
            f.value.to_owned()
        };
        let empty = value.is_empty();
        u.text(
            inset(b, 12.),
            if empty { f.hint } else { &value },
            17.,
            if empty { p.muted() } else { p.ink() },
            0,
        );
        if let Some(message) = f.error {
            u.text(rect(r.x, r.y + 80., r.width, 24.), message, 14., error, 0)
        }
        let name = if f.secret || empty {
            f.label.to_owned()
        } else {
            format!("{}, {}", f.label, value)
        };
        u.target(b, &name, focus);
    }
    pub fn stepper(&mut self, r: Rect, label: &str, value: &str, less: Option<A>, more: Option<A>) {
        let (rest, plus) = trailing(r, 48.);
        let (text, minus) = trailing(rest, 48.);
        self.ui
            .text(text, &format!("{label}  {value}"), 17., self.plane.ink(), 0);
        for (b, s, verb, a) in [
            (minus, "−", "Decrease", less),
            (plus, "+", "Increase", more),
        ] {
            self.icon_button(
                b,
                Command {
                    label: &format!("{verb} {label}"),
                    symbol: Symbol::Glyph(s),
                    action: a,
                },
            )
        }
    }
    pub fn picker(&mut self, r: Rect, label: &str, value: &str, open: A) {
        let (text, chevron) = trailing(r, 48.);
        self.ui.stroke(r, self.plane.ink(), 2.);
        self.ui
            .text(inset(text, 12.), value, 17., self.plane.ink(), 0);
        self.ui
            .symbol(center(chevron, 22.), Symbol::Glyph("⌄"), self.plane.ink());
        self.ui.target(r, &format!("{label}, {value}"), open);
    }
    pub fn option(&mut self, r: Rect, label: &str, selected: bool, action: Option<A>) {
        let (text, check) = trailing(r, 48.);
        self.ui.text(
            inset(text, 12.),
            label,
            17.,
            if action.is_some() {
                self.plane.ink()
            } else {
                self.plane.muted()
            },
            0,
        );
        if selected {
            self.ui.text(check, "✓", 22., self.ui.accent, 1)
        }
        if let Some(a) = action {
            self.ui.target(
                r,
                &format!("{label}{}", if selected { ", selected" } else { "" }),
                a,
            )
        }
    }
    pub fn swatch(&mut self, r: Rect, label: &str, color: Color, selected: bool, action: A) {
        let b = center(r, (r.width.min(r.height) - 8.).max(0.));
        self.ui.fill(b, color);
        if selected {
            self.ui.text(b, "✓", 24., on_color(color), 1)
        }
        self.ui.target(
            r,
            &format!("{label}{}", if selected { ", selected" } else { "" }),
            action,
        );
    }
}

/// Delay successive dots by 100 ms. Slow through the middle of the track.
pub fn progress_position(ms: f64, index: usize) -> Option<f32> {
    if index >= 5 {
        return None;
    }
    let t = (ms - 200. - 100. * index as f64).rem_euclid(2400.) / 1600.;
    (t <= 1.).then(|| (0.5 + 0.5 * (2. * t - 1.).powi(3) * 0.75 + 0.25 * (t - 0.5)) as f32)
}
impl<A> Controls<'_, A> {
    pub fn progress_dots(&mut self, r: Rect, ms: f64, reduced: bool) {
        for i in 0..5 {
            let x = if reduced {
                Some(0.5 + (i as f32 - 2.) * 12. / r.width.max(60.))
            } else {
                progress_position(ms, i)
            };
            if let Some(x) = x {
                self.ui.fill(
                    rect(
                        r.x + x * (r.width - 4.).max(0.),
                        r.y + r.height / 2. - 2.,
                        4.,
                        4.,
                    ),
                    self.ui.accent,
                )
            }
        }
    }
    pub fn progress_bar(&mut self, r: Rect, fraction: f32) {
        self.ui.fill(r, self.plane.surface());
        if fraction > 0. {
            self.ui.fill(
                rect(r.x, r.y, r.width * fraction.min(1.), r.height),
                self.ui.accent,
            )
        }
    }
    pub fn heading(&mut self, r: Rect, title: &str) {
        self.ui.text(r, title, 21., self.plane.ink(), 0)
    }
    pub fn expander(&mut self, r: Rect, title: &str, expanded: bool, toggle: A) {
        let (text, arrow) = trailing(r, 48.);
        let p = self.plane;
        self.ui.with_press(r, |u, down| {
            u.fill(r, if down { p.ink() } else { p.surface() });
            let ink = if down { p.canvas() } else { p.ink() };
            u.text(inset(text, 12.), title, 17., ink, 0);
            u.text(arrow, if expanded { "⌃" } else { "⌄" }, 22., ink, 1);
            u.target(
                r,
                &format!(
                    "{title}, {}",
                    if expanded { "expanded" } else { "collapsed" }
                ),
                toggle,
            );
        })
    }
    pub fn banner(&mut self, r: Rect, message: &str, color: Color, dismiss: Option<A>) {
        self.ui.fill(r, color);
        let ink = on_color(color);
        let (text, close) = trailing(r, if dismiss.is_some() { 48. } else { 0. });
        self.ui.text(inset(text, 12.), message, 16., ink, 0);
        if let Some(a) = dismiss {
            self.ui.text(close, "×", 24., ink, 1);
            self.ui.target(close, "Dismiss notification", a)
        }
    }
    pub fn empty_state(&mut self, r: Rect, title: &str, detail: &str) {
        self.ui.text(
            rect(r.x, r.y, r.width, 36.),
            title,
            22.,
            self.plane.ink(),
            1,
        );
        self.ui.text(
            rect(r.x, r.y + 36., r.width, 32.),
            detail,
            15.,
            self.plane.muted(),
            1,
        )
    }
}

/// Holds the last accepted value independently of an in-progress edit.
#[derive(Clone, Debug, Default)]
pub struct Draft<T> {
    pub value: T,
    pending: Option<T>,
}
impl<T: Clone> Draft<T> {
    pub fn new(value: T) -> Self {
        Self {
            value,
            pending: None,
        }
    }
    pub fn begin(&mut self) {
        self.pending = Some(self.value.clone())
    }
    pub fn edit(&mut self) -> Option<&mut T> {
        self.pending.as_mut()
    }
    pub fn pending(&self) -> Option<&T> {
        self.pending.as_ref()
    }
    pub fn cancel(&mut self) -> bool {
        self.pending.take().is_some()
    }
    pub fn apply(&mut self) -> Option<&T> {
        self.value = self.pending.take()?;
        Some(&self.value)
    }
}
/// Gregorian date picker. The caller chooses column order and month labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateValue {
    year: u16,
    month: u8,
    day: u8,
}
impl DateValue {
    pub fn new(year: u16, month: u8, day: u8) -> Self {
        let year = year.clamp(1, 9999);
        let month = month.clamp(1, 12);
        let leap =
            year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
        let end = match month {
            2 => 28 + u8::from(leap),
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        Self {
            year,
            month,
            day: day.clamp(1, end),
        }
    }
    pub fn parts(self) -> (u16, u8, u8) {
        (self.year, self.month, self.day)
    }
    pub fn with_month(self, m: u8) -> Self {
        Self::new(self.year, m, self.day)
    }
    pub fn with_year(self, y: u16) -> Self {
        Self::new(y, self.month, self.day)
    }
    pub fn with_day(self, d: u8) -> Self {
        Self::new(self.year, self.month, d)
    }
}
impl<A> Controls<'_, A> {
    /// Five 48-unit rows for time, date or custom pickers. Return None at a boundary.
    pub fn wheel(
        &mut self,
        r: Rect,
        label: &str,
        mut entry: impl FnMut(i8) -> Option<(String, A)>,
    ) {
        let p = self.plane;
        for delta in -2..=2 {
            let Some((text, action)) = entry(delta) else {
                continue;
            };
            let b = rect(r.x, r.y + 48. * (delta + 2) as f32, r.width, 48.);
            let selected = delta == 0;
            let ink = if selected {
                self.ui.fill(b, self.ui.accent);
                on_color(self.ui.accent)
            } else {
                p.muted()
            };
            self.ui
                .text(b, &text, if selected { 24. } else { 19. }, ink, 1);
            self.ui.target(
                b,
                &format!("{label} {text}{}", if selected { ", selected" } else { "" }),
                action,
            );
        }
    }
}

/// Measured-height disclosure. Paint the expanded and collapsed bodies at
/// their final coordinates. Only the clip edge moves, even on reversal.
#[derive(Clone, Copy, Default, Debug)]
pub struct Disclosure {
    open: bool,
    reveal: motion::Track,
}

impl Disclosure {
    pub fn open(&self) -> bool {
        self.open
    }
    pub fn set(&mut self, open: bool, now: f64, reduced: bool) {
        self.open = open;
        self.reveal.to(
            if open { 1. } else { 0. },
            now,
            if reduced { 0. } else { motion::SETTLE },
            motion::MOVE,
        );
    }
    pub fn active(&self, now: f64) -> bool {
        self.reveal.active(now)
    }
    pub fn finish(&mut self) {
        self.reveal.finish()
    }
    pub fn height(&self, measured: f32, now: f64) -> f32 {
        measured.max(0.) * self.reveal.value(now).clamp(0., 1.)
    }
}

impl<A> Controls<'_, A> {
    /// Pass an empty collapsed closure for a plain expander. The old
    /// body stops accepting input immediately. Wait for each new target
    /// to be fully uncovered before adding it to the focus and tap order.
    pub fn disclosure(
        &mut self,
        body: Rect,
        state: &Disclosure,
        now: f64,
        expanded: impl FnOnce(&mut Self),
        collapsed: impl FnOnce(&mut Self),
    ) {
        let h = state.height(body.height, now);
        self.disclosure_part(rect(body.x, body.y, body.width, h), state.open, expanded);
        self.disclosure_part(
            rect(body.x, body.y + h, body.width, body.height - h),
            !state.open,
            collapsed,
        );
    }
    fn disclosure_part(&mut self, clip: Rect, enabled: bool, paint: impl FnOnce(&mut Self)) {
        if clip.height <= 0. || clip.width <= 0. {
            return;
        }
        let first = self.ui.targets.len();
        self.ui.commands.push(D::PushClip(clip));
        paint(self);
        self.ui.commands.push(D::PopClip);
        if enabled {
            // Nested controls can produce targets in any order.
            let mut index = 0;
            self.ui.targets.retain(|t| {
                index += 1;
                let b = t.bounds;
                index <= first
                    || (b.x >= clip.x
                        && b.y >= clip.y
                        && b.x + b.width <= clip.x + clip.width
                        && b.y + b.height <= clip.y + clip.height)
            });
        } else {
            self.ui.targets.truncate(first);
        }
    }
}
