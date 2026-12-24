//! Shared page composition, navigation and native frame adapter.
//! Application messages and route IDs are supplied by the caller.
use super::{
    Phone, PressFeedback, Rect,
    controls::Button,
    layout::*,
    motion::{self, Pose, Track},
};
use crate::{Frame, Input, Key, MotionPreference};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lifecycle<P> {
    Leaving(P),
    Entered(P),
    Resumed(P),
}
#[derive(Clone, Copy, Debug)]
pub struct Entry<P> {
    pub page: P,
    pub offset: f32,
}
/// Retains the scroll anchor on every history entry. Transitions use the
/// caller's monotonic clock in milliseconds, including manual WASM replays.
#[derive(Debug)]
pub struct NavigationFrame<P> {
    current: Entry<P>,
    history: Vec<Entry<P>>,
    previous: Option<Entry<P>>,
    progress: Track,
    backward: bool,
}
impl<P: Copy + PartialEq> NavigationFrame<P> {
    pub fn new(page: P) -> Self {
        Self {
            current: Entry { page, offset: 0. },
            history: vec![],
            previous: None,
            progress: Track::default(),
            backward: false,
        }
    }
    /// Rebuild a task's route chain without playing an extra page transition.
    /// The last entry is the visible page. The task switcher owns its animation.
    pub fn restore(&mut self, root: P, entries: impl IntoIterator<Item = P>) {
        self.finish();
        self.history.clear();
        self.current = Entry {
            page: root,
            offset: 0.,
        };
        for page in entries {
            if page != self.current.page {
                self.history.push(self.current);
                self.current = Entry { page, offset: 0. };
            }
        }
    }
    pub fn parent(&self) -> Option<Entry<P>> {
        self.history.last().copied()
    }
    pub fn current(&self) -> Entry<P> {
        self.current
    }
    pub fn remember(&mut self, offset: f32) {
        self.current.offset = offset.max(0.)
    }
    pub fn can_go_back(&self) -> bool {
        !self.history.is_empty()
    }
    pub fn navigate(&mut self, page: P, now: f64, reduced: bool) -> Option<[Lifecycle<P>; 2]> {
        if page == self.current.page {
            return None;
        }
        self.history.push(self.current);
        Some(self.change(Entry { page, offset: 0. }, false, now, reduced))
    }
    pub fn back(&mut self, now: f64, reduced: bool) -> Option<[Lifecycle<P>; 2]> {
        let old = self.history.pop()?;
        Some(self.change(old, true, now, reduced))
    }
    fn change(&mut self, next: Entry<P>, back: bool, now: f64, reduced: bool) -> [Lifecycle<P>; 2] {
        // Swap the two pages in place on an immediate reversal.
        let start = if self.active(now)
            && self.backward != back
            && self.previous.is_some_and(|e| e.page == next.page)
        {
            1. - self.progress.value(now)
        } else {
            0.
        };
        let old = std::mem::replace(&mut self.current, next);
        self.previous = Some(old);
        self.backward = back;
        self.progress.snap(start);
        self.progress.to(
            1.,
            now,
            if reduced {
                0.
            } else {
                motion::ENTER * (1. - start)
            },
            motion::MOVE,
        );
        [
            Lifecycle::Leaving(old.page),
            if back {
                Lifecycle::Resumed(next.page)
            } else {
                Lifecycle::Entered(next.page)
            },
        ]
    }
    pub fn active(&self, now: f64) -> bool {
        self.progress.active(now)
    }
    pub fn finish(&mut self) {
        self.progress.finish();
        self.previous = None
    }
    pub fn show<A>(
        &self,
        u: &mut Phone<A>,
        view: Rect,
        now: f64,
        mut build: impl FnMut(&mut Phone<A>, Entry<P>, Rect),
    ) {
        ContentPresenter(view).show(u, |u, r| {
            if let Some(old) = self.previous.filter(|_| self.active(now)) {
                let t = self.progress.value(now);
                let dx = if self.backward { -r.width } else { r.width };
                let first = u.targets.len();
                u.begin_pose(r, Pose::slide(-dx * t, 0.));
                build(u, old, r);
                u.end_pose();
                u.targets.truncate(first);
                let pose = Pose::slide(dx * (1. - t), 0.);
                u.begin_pose(r, pose);
                build(u, self.current, r);
                u.end_pose();
                for target in &mut u.targets[first..] {
                    target.bounds = pose.hit_bounds(r, target.bounds)
                }
            } else {
                build(u, self.current, r)
            }
        })
    }
}

/// Interpolate both the painted rectangle and the input bounds by passing the
/// result to the same control. Reflow starts at the last presented geometry.
#[derive(Default, Debug)]
pub struct AnimatedLayout {
    from: Option<Rect>,
    to: Option<Rect>,
    progress: Track,
}
impl AnimatedLayout {
    pub fn active(&self, now: f64) -> bool {
        self.progress.active(now)
    }
    pub fn arrange(&mut self, target: Rect, now: f64, reduced: bool) -> Rect {
        if reduced || self.to.is_none() {
            self.to = Some(target);
            self.from = Some(target);
            self.progress.snap(1.);
            return target;
        }
        if self.to != Some(target) {
            self.from = Some(self.sample(now));
            self.to = Some(target);
            self.progress.snap(0.);
            self.progress.to(1., now, motion::ENTER, motion::MOVE)
        }
        self.sample(now)
    }
    fn sample(&self, now: f64) -> Rect {
        let a = self.from.unwrap();
        let b = self.to.unwrap();
        let t = self.progress.value(now);
        interpolate(a, b, t)
    }
}

/// A measured vertical form. Custom children can compose any nested layout.
pub struct Form<'a, A> {
    ui: Option<&'a mut Phone<A>>,
    height: f32,
    stack: StackPanel,
    theme: Theme,
}
impl<'a, A> Form<'a, A> {
    pub fn new(ui: &'a mut Phone<A>, bounds: Rect, theme: Theme) -> Self {
        Self {
            ui: Some(ui),
            height: 0.,
            stack: StackPanel::vertical(bounds, Theme::GAP),
            theme,
        }
    }
    /// Runs the description twice, once to measure and once to arrange.
    /// Keep the description pure. Child paint callbacks only run during arrangement.
    pub fn scroll(
        ui: &mut Phone<A>,
        view: Rect,
        theme: Theme,
        offset: f32,
        mut describe: impl FnMut(&mut Form<'_, A>),
    ) -> ScrollViewer {
        let mut measure = Form {
            ui: None,
            height: 0.,
            stack: StackPanel::vertical(view, Theme::GAP),
            theme,
        };
        describe(&mut measure);
        let viewer = ScrollViewer::new(view, measure.height, offset);
        viewer.show(ui, |ui, r| describe(&mut Form::new(ui, r, theme)));
        viewer
    }
    pub fn child(&mut self, height: f32, paint: impl FnOnce(&mut Phone<A>, Rect)) -> &mut Self {
        if self.height > 0. {
            self.height += Theme::GAP
        }
        self.height += height.max(0.);
        if let Some(ui) = self.ui.as_deref_mut() {
            let r = self.stack.take(height);
            ContentPresenter(r).show(ui, paint);
        }
        self
    }
    pub fn text(&mut self, label: &str, role: Type) -> &mut Self {
        let theme = self.theme;
        self.child(theme.line(role), |u, r| {
            u.text(r, label, theme.size(role), theme.plane.ink(), 0)
        })
    }
    pub fn button(&mut self, label: &str, kind: Button, action: A) -> &mut Self {
        let t = self.theme;
        self.child(Theme::CONTROL.max(t.line(Type::Command) + 12.), |u, r| {
            u.controls(t.plane).button(r, label, kind, Some(action))
        })
    }
    pub fn toggle(&mut self, label: &str, value: bool, action: A) -> &mut Self {
        self.toggle_at(label, value, if value { 1. } else { 0. }, action)
    }
    pub fn toggle_at(&mut self, label: &str, value: bool, position: f32, action: A) -> &mut Self {
        let t = self.theme;
        self.child(Theme::ROW.max(t.line(Type::Body) + 12.), |u, r| {
            let mut row = StackPanel::horizontal(r, Theme::GAP);
            u.text(
                row.take(r.width - 124.),
                label,
                t.size(Type::Body),
                t.plane.ink(),
                0,
            );
            let first = u.targets.len();
            u.standalone_switch(
                row.remaining(),
                label,
                value,
                position,
                t.plane == super::controls::Plane::Light,
                action,
            );
            for target in &mut u.targets[first..] {
                target.bounds = r
            }
        })
    }
}
pub struct CommandBar(pub Rect);
impl CommandBar {
    fn columns(width: f32, count: usize, theme: Theme) -> usize {
        count
            .min(
                ((width + Theme::GAP) / (96. * theme.text_scale.max(1.) + Theme::GAP)).floor()
                    as usize,
            )
            .max(1)
    }
    pub fn measure(width: f32, count: usize, theme: Theme) -> f32 {
        let rows = count.div_ceil(Self::columns(width, count, theme));
        (rows as f32 * (Theme::CONTROL.max(theme.line(Type::Command) + 12.) + Theme::GAP)
            - Theme::GAP)
            .max(0.)
    }
    pub fn show<A: Clone>(self, u: &mut Phone<A>, theme: Theme, items: &[(&str, A)]) {
        let columns = Self::columns(self.0.width, items.len(), theme);
        let rows = items.len().div_ceil(columns).max(1);
        let grid = GridView::new(
            self.0,
            columns,
            ((self.0.height + Theme::GAP) / rows as f32 - Theme::GAP).max(0.),
            Theme::GAP,
        );
        for (i, (label, action)) in items.iter().enumerate() {
            u.controls(theme.plane).button(
                grid.cell(i),
                label,
                Button::Standard,
                Some(action.clone()),
            )
        }
    }
}
impl MetroPage {
    pub fn compose<A>(
        self,
        u: &mut Phone<A>,
        theme: Theme,
        title: &str,
        body: impl FnOnce(&mut Phone<A>, Rect),
    ) {
        u.accent = theme.accent;
        let margin = Adaptive::new(self.content.width).margin;
        let inset = Insets::xy(margin, 0.);
        u.fill(self.header, theme.plane.canvas());
        u.fill(self.content, theme.plane.canvas());
        u.fill(self.commands, theme.plane.canvas());
        ContentPresenter(inset.apply(self.header)).show(u, |u, r| {
            u.text(r, title, theme.size(Type::Title), theme.plane.ink(), 0)
        });
        ContentPresenter(inset.apply(self.content)).show(u, body);
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Event<A> {
    Action(A),
    Back,
    Scroll(f32),
}
#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub view: Rect,
    pub now: f64,
    pub reduced: bool,
}
fn focus(f: &mut Frame<'_>, bounds: Rect, accent: super::Color) {
    f.replay_paint(&[crate::DrawCommand::Outline {
        bounds: bounds.inset(3.),
        radius: 0.,
        width: 2.,
        color: accent,
    }])
}
pub trait Application {
    type Action: Clone + PartialEq;
    /// Return true while Escape should be routed to this app instead of closing its window.
    fn can_go_back(&self) -> bool {
        false
    }
    /// Supply stable unique IDs for reordered or virtualized targets.
    fn target_id(&self, _action: &Self::Action, index: usize) -> u64 {
        0x4d45_5452_0000_0000 | index as u64
    }
    fn update(&mut self, event: Event<Self::Action>, cx: Context);
    /// Return true while more frames are needed.
    fn view(&mut self, u: &mut Phone<Self::Action>, cx: Context) -> bool;
}
/// One host per window. WASM hosts may also call render and consume Phone
/// commands directly. Pointer cancellation and drags never activate buttons.
pub struct Host<A> {
    pub ui: Phone<A>,
    contact: Option<([f32; 2], Option<A>)>,
    dragging: bool,
}
impl<A: Clone + PartialEq> Default for Host<A> {
    fn default() -> Self {
        Self {
            ui: Phone::new(super::BLUE),
            contact: None,
            dragging: false,
        }
    }
}
impl<A: Clone + PartialEq> Host<A> {
    pub fn frame(&mut self, app: &mut impl Application<Action = A>, f: &mut Frame<'_>) -> bool {
        let mut active = self.render(
            app,
            f.available(),
            f.input(),
            f.motion_preference() == MotionPreference::Reduced,
        );
        f.replay_paint(&self.ui.commands);
        let input = f.input();
        let cx = Context {
            view: f.available(),
            now: input.time * 1000.,
            reduced: f.motion_preference() == MotionPreference::Reduced,
        };
        // Press/release is dispatched by render against the last presented
        // controls. Native frame registration adds focus and semantics only.
        let mut key_action = None;
        for (i, t) in self.ui.targets.iter().enumerate() {
            let id = app.target_id(&t.action, i);
            let response = f.interact(id, t.bounds, true);
            f.semantic(
                response,
                crate::Role::Button,
                &t.label,
                false,
                None,
                None,
                None,
            );
            if response.focused && f.ui.keyboard_focus {
                self::focus(f, t.bounds, self.ui.accent);
            }
            if response.clicked
                && input
                    .key
                    .is_some_and(|k| matches!(k.key, Key::Space | Key::Enter))
            {
                key_action = Some(t.action.clone())
            }
        }
        if let Some(action) = key_action {
            app.update(Event::Action(action), cx);
            active = true
        }
        f.ui.overlay_active |= app.can_go_back();
        if active {
            f.request_animation()
        }
        active
    }
    pub fn render(
        &mut self,
        app: &mut impl Application<Action = A>,
        view: Rect,
        input: Input,
        reduced: bool,
    ) -> bool {
        let cx = Context {
            view,
            now: input.time * 1000.,
            reduced,
        };
        if input.cancelled || input.blurred {
            self.contact = None
        } else if let Some(p) = input.pointer {
            if input.pressed {
                self.contact = Some((p, self.ui.hit(p).cloned()));
                self.dragging = false
            }
            if let Some((start, action)) = &mut self.contact {
                let dy = start[1] - p[1];
                if self.dragging || dy.abs() > 6. || (start[0] - p[0]).abs() > 6. {
                    self.dragging = true;
                    *start = p;
                    if dy != 0. {
                        app.update(Event::Scroll(dy), cx)
                    }
                } else if input.released
                    && let Some(a) = action
                    && self.ui.hit(p) == Some(a)
                {
                    app.update(Event::Action(a.clone()), cx)
                }
            }
        }
        if input.released {
            self.contact = None
        }
        if input.scroll[1] != 0. {
            app.update(Event::Scroll(input.scroll[1]), cx)
        }
        if input
            .key
            .is_some_and(|k| k.pressed && !k.repeat && k.key == Key::Escape)
        {
            app.update(Event::Back, cx)
        }
        let press = self
            .contact
            .as_ref()
            .filter(|_| !self.dragging)
            .and_then(|(p, _)| self.ui.targets.iter().rev().find(|t| t.bounds.contains(*p)))
            .map(|t| PressFeedback {
                bounds: t.bounds,
                down: true,
                compression: 1.,
            });
        self.ui.begin_frame(self.ui.accent);
        self.ui.press = press;
        app.view(&mut self.ui, cx)
    }
}
