//! Immediate layout in logical units. Measure children first, then pass the
//! arranged rectangles to any Phone control. No global widget tree.
use super::{Color, D, Phone, Rect, controls::Plane, rect};
use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}
impl Insets {
    pub fn xy(x: f32, y: f32) -> Self {
        Self {
            left: x,
            top: y,
            right: x,
            bottom: y,
        }
    }
    pub fn apply(self, r: Rect) -> Rect {
        let x = self.left.clamp(0., r.width.max(0.));
        let y = self.top.clamp(0., r.height.max(0.));
        rect(
            r.x + x,
            r.y + y,
            (r.width - x - self.right.max(0.)).max(0.),
            (r.height - y - self.bottom.max(0.)).max(0.),
        )
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Align {
    Start,
    Center,
    End,
    #[default]
    Stretch,
}
#[derive(Clone, Copy, Debug)]
pub struct BoxSpec {
    pub margin: Insets,
    pub padding: Insets,
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub align: [Align; 2],
}
impl Default for BoxSpec {
    fn default() -> Self {
        Self {
            margin: Insets::default(),
            padding: Insets::default(),
            min: [0.; 2],
            max: [f32::INFINITY; 2],
            align: [Align::Stretch; 2],
        }
    }
}
impl BoxSpec {
    /// Outer desired size including margin. An undersized parent clips minima.
    pub fn measure(self, intrinsic: [f32; 2], available: [f32; 2]) -> [f32; 2] {
        let sums = |i: Insets| [i.left + i.right, i.top + i.bottom];
        std::array::from_fn(|i| {
            ((intrinsic[i] + sums(self.padding)[i])
                .max(self.min[i])
                .min(self.max[i])
                + sums(self.margin)[i])
                .clamp(0., available[i].max(0.))
        })
    }
    pub fn arrange(self, slot: Rect, intrinsic: [f32; 2]) -> Rect {
        let desired = self.measure(intrinsic, [slot.width, slot.height]);
        let outer = self.margin.apply(rect(0., 0., desired[0], desired[1]));
        let r = self.margin.apply(slot);
        let dim = |i: usize, space: f32, want: f32| {
            let size = if self.align[i] == Align::Stretch {
                space.min(self.max[i].max(0.))
            } else {
                want.min(space)
            };
            let offset = match self.align[i] {
                Align::Center => (space - size) * 0.5,
                Align::End => space - size,
                _ => 0.,
            };
            (offset, size)
        };
        let (x, w) = dim(0, r.width, outer.width);
        let (y, h) = dim(1, r.height, outer.height);
        self.padding.apply(rect(r.x + x, r.y + y, w, h))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisualState {
    Compact,
    Medium,
    Expanded,
}
#[derive(Clone, Copy, Debug)]
pub struct Adaptive {
    pub state: VisualState,
    pub columns: usize,
    pub margin: f32,
    pub gutter: f32,
}
impl Adaptive {
    pub fn new(width: f32) -> Self {
        let (state, columns, margin, gutter) = if width >= 1008. {
            (VisualState::Expanded, 12, 48., 24.)
        } else if width >= 600. {
            (VisualState::Medium, 8, 24., 16.)
        } else {
            (VisualState::Compact, 4, 16., 12.)
        };
        Self {
            state,
            columns,
            margin,
            gutter,
        }
    }
    pub fn select<T>(self, compact: T, medium: T, expanded: T) -> T {
        match self.state {
            VisualState::Compact => compact,
            VisualState::Medium => medium,
            VisualState::Expanded => expanded,
        }
    }
    pub fn content(self, r: Rect) -> Rect {
        Insets::xy(self.margin, 0.).apply(r)
    }
    pub fn columns(self, r: Rect, first: usize, span: usize) -> Rect {
        GridView::new(self.content(r), self.columns, r.height, self.gutter).span(first, 0, span, 1)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub plane: Plane,
    pub accent: Color,
    pub text_scale: f32,
}
#[derive(Clone, Copy, Debug)]
pub enum Type {
    Caption,
    Body,
    Command,
    Lead,
    Section,
    Title,
    Display,
}
impl Theme {
    pub const CONTROL: f32 = 48.;
    pub const ROW: f32 = 56.;
    pub const GAP: f32 = 8.;
    pub const FIELD: f32 = 16.;
    pub const SECTION: f32 = 24.;
    pub fn line(self, role: Type) -> f32 {
        (match role {
            Type::Caption => 20.,
            Type::Body | Type::Command => 24.,
            Type::Lead => 28.,
            Type::Section => 36.,
            Type::Title => 48.,
            Type::Display => 76.,
        }) * self.text_scale.max(0.5)
    }
    pub fn size(self, role: Type) -> f32 {
        (match role {
            Type::Caption => 14.,
            Type::Body | Type::Command => 18.,
            Type::Lead => 22.,
            Type::Section => 28.,
            Type::Title => 40.,
            Type::Display => 64.,
        }) * self.text_scale.max(0.5)
    }
}
impl Default for Theme {
    fn default() -> Self {
        Self {
            plane: Plane::Dark,
            accent: super::BLUE,
            text_scale: 1.,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MetroPage {
    pub header: Rect,
    pub content: Rect,
    pub commands: Rect,
}
impl MetroPage {
    pub fn new(view: Rect, safe: Insets, header: f32, commands: f32, keyboard: f32) -> Self {
        let r = Insets {
            bottom: safe.bottom.max(keyboard),
            ..safe
        }
        .apply(view);
        let mut stack = StackPanel::vertical(r, 0.);
        let header = stack.take(header);
        let content = stack.take((r.height - header.height - commands.max(0.)).max(0.));
        Self {
            header,
            content,
            commands: stack.remaining(),
        }
    }
    pub fn phone(w: f32, h: f32) -> Self {
        Self::new(
            rect(0., 0., w, h),
            Insets {
                top: 27.,
                bottom: 47.,
                ..Default::default()
            },
            0.,
            0.,
            0.,
        )
    }
}
#[derive(Clone, Copy, Debug)]
pub struct StackPanel {
    rest: Rect,
    horizontal: bool,
    gap: f32,
}
impl StackPanel {
    pub fn vertical(rest: Rect, gap: f32) -> Self {
        Self {
            rest,
            horizontal: false,
            gap: gap.max(0.),
        }
    }
    pub fn horizontal(rest: Rect, gap: f32) -> Self {
        Self {
            horizontal: true,
            ..Self::vertical(rest, gap)
        }
    }
    pub fn remaining(&self) -> Rect {
        self.rest
    }
    pub fn take(&mut self, extent: f32) -> Rect {
        let mut child = self.rest;
        let (start, space, length) = if self.horizontal {
            (&mut self.rest.x, &mut self.rest.width, &mut child.width)
        } else {
            (&mut self.rest.y, &mut self.rest.height, &mut child.height)
        };
        *length = extent.clamp(0., space.max(0.));
        let used = (*length + self.gap).min(*space);
        *start += used;
        *space -= used;
        child
    }
    pub fn child(&mut self, spec: BoxSpec, intrinsic: [f32; 2]) -> Rect {
        let size = spec.measure(intrinsic, [self.rest.width, self.rest.height]);
        spec.arrange(self.take(size[usize::from(!self.horizontal)]), intrinsic)
    }
}
/// Fixed, largest measured child, or proportional share of remaining space.
#[derive(Clone, Copy, Debug)]
pub enum Length {
    Px(f32),
    Auto,
    Star(f32),
}
#[derive(Clone, Debug)]
struct Tracks {
    spec: Vec<Length>,
    sizes: Vec<f32>,
    gap: f32,
}
impl Tracks {
    fn new(spec: &[Length], gap: f32) -> Self {
        Self {
            spec: spec.to_vec(),
            sizes: spec
                .iter()
                .map(|l| match l {
                    Length::Px(v) => v.max(0.),
                    _ => 0.,
                })
                .collect(),
            gap: gap.max(0.),
        }
    }
    fn measure(&mut self, i: usize, size: f32) {
        if matches!(self.spec.get(i), Some(Length::Auto)) {
            self.sizes[i] = self.sizes[i].max(size)
        }
    }
    fn arrange(&mut self, extent: f32) {
        let free = (extent
            - self.gap * self.spec.len().saturating_sub(1) as f32
            - self.sizes.iter().sum::<f32>())
        .max(0.);
        let weight = self
            .spec
            .iter()
            .map(|l| {
                if let Length::Star(w) = l {
                    w.max(0.)
                } else {
                    0.
                }
            })
            .sum::<f32>();
        for (i, l) in self.spec.iter().enumerate() {
            if let Length::Star(w) = l {
                self.sizes[i] = free * w.max(0.) / weight.max(f32::EPSILON)
            }
        }
    }
    fn span(&self, i: usize, n: usize) -> (f32, f32) {
        let start = i.min(self.sizes.len());
        let end = start.saturating_add(n).min(self.sizes.len());
        (
            self.sizes[..start].iter().sum::<f32>() + self.gap * start as f32,
            self.sizes[start..end].iter().sum::<f32>()
                + self.gap * (end - start).saturating_sub(1) as f32,
        )
    }
}
/// Form grid. Distinct from metro::Grid, the six-column live-tile packer.
#[derive(Clone, Debug)]
pub struct Grid {
    cols: Tracks,
    rows: Tracks,
}
impl Grid {
    pub fn new(cols: &[Length], rows: &[Length], gap: f32) -> Self {
        Self {
            cols: Tracks::new(cols, gap),
            rows: Tracks::new(rows, gap),
        }
    }
    pub fn measure(&mut self, col: usize, row: usize, size: [f32; 2]) {
        self.cols.measure(col, size[0]);
        self.rows.measure(row, size[1]);
    }
    pub fn arrange(mut self, r: Rect) -> ArrangedGrid {
        self.cols.arrange(r.width);
        self.rows.arrange(r.height);
        ArrangedGrid { grid: self, r }
    }
}
pub struct ArrangedGrid {
    grid: Grid,
    r: Rect,
}
impl ArrangedGrid {
    pub fn cell(&self, col: usize, row: usize) -> Rect {
        self.span(col, row, 1, 1)
    }
    pub fn span(&self, col: usize, row: usize, cols: usize, rows: usize) -> Rect {
        let (x, w) = self.grid.cols.span(col, cols);
        let (y, h) = self.grid.rows.span(row, rows);
        rect(self.r.x + x, self.r.y + y, w, h).intersect(self.r)
    }
}
pub struct Canvas(pub Rect);
impl Canvas {
    pub fn at(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        rect(self.0.x + x, self.0.y + y, w, h).intersect(self.0)
    }
}
pub struct RelativePanel(pub Rect);
#[derive(Clone, Copy, Debug)]
pub enum Anchor {
    Start(f32),
    End(f32),
    Center,
    After(Rect, f32),
    Before(Rect, f32),
    AlignStart(Rect),
    AlignEnd(Rect),
}
impl RelativePanel {
    pub fn place(&self, x: Anchor, y: Anchor, size: [f32; 2]) -> Rect {
        use Anchor::*;
        let pos = |a, axis: usize| {
            let start = |r: Rect| [r.x, r.y][axis];
            let end = |r: Rect| start(r) + [r.width, r.height][axis];
            let n = size[axis];
            match a {
                Start(d) => start(self.0) + d,
                End(d) => end(self.0) - d - n,
                Center => (start(self.0) + end(self.0) - n) * 0.5,
                After(r, d) => end(r) + d,
                Before(r, d) => start(r) - d - n,
                AlignStart(r) => start(r),
                AlignEnd(r) => end(r) - n,
            }
        };
        rect(pos(x, 0), pos(y, 1), size[0], size[1]).intersect(self.0)
    }
}
pub struct WrapPanel {
    r: Rect,
    gap: f32,
    x: f32,
    y: f32,
    line: f32,
}
impl WrapPanel {
    pub fn new(r: Rect, gap: f32) -> Self {
        Self {
            r,
            gap: gap.max(0.),
            x: 0.,
            y: 0.,
            line: 0.,
        }
    }
    pub fn take(&mut self, w: f32, h: f32) -> Rect {
        let w = w.clamp(0., self.r.width.max(0.));
        let h = h.max(0.);
        if self.x > 0. && self.x + w > self.r.width {
            self.x = 0.;
            self.y += self.line + self.gap;
            self.line = 0.
        }
        let result = rect(self.r.x + self.x, self.r.y + self.y, w, h);
        self.x += w + self.gap;
        self.line = self.line.max(h);
        result
    }
    pub fn extent(&self) -> f32 {
        self.y + self.line
    }
}
/// A single clipping boundary for paint and input. Only new targets are affected.
pub struct ContentPresenter(pub Rect);
impl ContentPresenter {
    pub fn show<A>(&self, u: &mut Phone<A>, build: impl FnOnce(&mut Phone<A>, Rect)) {
        if self.0.width <= 0. || self.0.height <= 0. {
            return;
        }
        let first = u.targets.len();
        u.commands.push(D::PushClip(self.0));
        build(u, self.0);
        u.commands.push(D::PopClip);
        for t in &mut u.targets[first..] {
            t.bounds = t.bounds.intersect(self.0)
        }
        if u.targets[first..]
            .iter()
            .any(|t| t.bounds.width <= 0. || t.bounds.height <= 0.)
        {
            let mut i = 0;
            u.targets.retain(|t| {
                i += 1;
                i <= first || t.bounds.width > 0. && t.bounds.height > 0.
            })
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct ScrollViewer {
    pub viewport: Rect,
    pub limit: f32,
    pub offset: f32,
    pub content: Rect,
}
impl ScrollViewer {
    pub fn new(viewport: Rect, height: f32, offset: f32) -> Self {
        let limit = (height - viewport.height).max(0.);
        let offset = offset.clamp(0., limit);
        Self {
            viewport,
            limit,
            offset,
            content: Rect {
                y: viewport.y - offset,
                height: height.max(0.),
                ..viewport
            },
        }
    }
    pub fn reveal(self, r: Rect) -> f32 {
        let dy = if r.y < self.viewport.y || r.height > self.viewport.height {
            r.y - self.viewport.y
        } else {
            (r.y + r.height - self.viewport.y - self.viewport.height).max(0.)
        };
        (self.offset + dy).clamp(0., self.limit)
    }
    pub fn show<A>(self, u: &mut Phone<A>, build: impl FnOnce(&mut Phone<A>, Rect)) {
        ContentPresenter(self.viewport).show(u, |u, _| build(u, self.content))
    }
}
/// Fixed-pitch virtualized collection. Indices always refer to the full data set.
#[derive(Clone, Copy, Debug)]
pub struct GridView {
    pub view: Rect,
    pub columns: usize,
    pub height: f32,
    pub gap: f32,
}
impl GridView {
    pub fn new(view: Rect, columns: usize, height: f32, gap: f32) -> Self {
        Self {
            view,
            columns: columns.max(1),
            height: height.max(0.),
            gap: gap.max(0.),
        }
    }
    pub fn span(self, col: usize, row: usize, cols: usize, rows: usize) -> Rect {
        let dx = (self.view.width + self.gap) / self.columns as f32;
        let dy = self.height + self.gap;
        rect(
            self.view.x + col as f32 * dx,
            self.view.y + row as f32 * dy,
            (cols.min(self.columns.saturating_sub(col)) as f32 * dx - self.gap).max(0.),
            (rows as f32 * dy - self.gap).max(0.),
        )
    }
    pub fn cell(self, i: usize) -> Rect {
        self.span(i % self.columns, i / self.columns, 1, 1)
    }
    pub fn scroll(self, count: usize, offset: f32) -> ScrollViewer {
        ScrollViewer::new(
            self.view,
            (count.div_ceil(self.columns) as f32 * (self.height + self.gap) - self.gap).max(0.),
            offset,
        )
    }
    pub fn visible(self, count: usize, offset: f32) -> Range<usize> {
        let s = self.scroll(count, offset);
        let pitch = self.height + self.gap;
        if pitch <= 0. || self.view.height <= 0. {
            return 0..0;
        }
        let start = (((s.offset + self.gap) / pitch).floor() as usize)
            .saturating_mul(self.columns)
            .min(count);
        let end = (((s.offset + self.view.height) / pitch).ceil() as usize)
            .saturating_mul(self.columns)
            .min(count);
        start..end
    }
    pub fn show<A>(
        self,
        u: &mut Phone<A>,
        count: usize,
        offset: f32,
        mut template: impl FnMut(&mut Phone<A>, usize, Rect),
    ) -> ScrollViewer {
        let scroll = self.scroll(count, offset);
        scroll.show(u, |u, view| {
            let grid = Self { view, ..self };
            for i in self.visible(count, offset) {
                template(u, i, grid.cell(i))
            }
        });
        scroll
    }
}
pub struct ListView;
impl ListView {
    pub fn rows(view: Rect, height: f32, gap: f32) -> GridView {
        GridView::new(view, 1, height, gap)
    }
}
#[derive(Clone, Debug)]
pub struct Selection<K> {
    pub selected: Vec<K>,
    pub multiple: bool,
}
impl<K: PartialEq> Selection<K> {
    pub fn new(multiple: bool) -> Self {
        Self {
            selected: Vec::new(),
            multiple,
        }
    }
    pub fn choose(&mut self, key: K) {
        if !self.multiple {
            self.selected.clear()
        }
        if let Some(i) = self.selected.iter().position(|k| *k == key) {
            self.selected.remove(i);
        } else {
            self.selected.push(key)
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct SplitView {
    pub pane: Rect,
    pub content: Rect,
    pub overlay: bool,
}
impl SplitView {
    pub fn new(r: Rect, width: f32, min_content: f32, progress: f32) -> Self {
        let w = width.clamp(0., r.width.max(0.));
        let shown = w * progress.clamp(0., 1.);
        let overlay = r.width < w + min_content;
        Self {
            pane: rect(r.x + shown - w, r.y, w, r.height),
            content: Insets {
                left: if overlay { 0. } else { shown },
                ..Default::default()
            }
            .apply(r),
            overlay,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct MasterDetail {
    pub master: Option<Rect>,
    pub detail: Option<Rect>,
}
impl MasterDetail {
    pub fn new(r: Rect, min: [f32; 2], selected: bool) -> Self {
        let a = Adaptive::new(r.width);
        let first = a.columns(r, 0, 4);
        let second = a.columns(r, 4, 8);
        if a.state == VisualState::Expanded && first.width >= min[0] && second.width >= min[1] {
            Self {
                master: Some(first),
                detail: Some(second),
            }
        } else {
            let body = a.content(r);
            Self {
                master: (!selected).then_some(body),
                detail: selected.then_some(body),
            }
        }
    }
}
/// Horizontal pages with a fractional index, shared by pivot and panorama.
#[derive(Clone, Copy, Debug)]
pub struct Pivot {
    pub view: Rect,
    pub position: f32,
    pub peek: f32,
}
impl Pivot {
    pub fn new(view: Rect, position: f32) -> Self {
        Self {
            view,
            position,
            peek: 0.,
        }
    }
    pub fn page(self, i: usize) -> Rect {
        let width = (self.view.width - self.peek).max(0.);
        rect(
            self.view.x + (i as f32 - self.position) * width,
            self.view.y,
            width,
            self.view.height,
        )
    }
    pub fn settle(self, drag: f32, velocity: f32, count: usize) -> usize {
        let pitch = (self.view.width - self.peek).max(1.);
        (self.position - (drag + velocity * 0.12) / pitch)
            .round()
            .clamp(0., count.saturating_sub(1) as f32) as usize
    }
    pub fn show<A>(
        self,
        u: &mut Phone<A>,
        count: usize,
        mut paint: impl FnMut(&mut Phone<A>, usize, Rect),
    ) {
        ContentPresenter(self.view).show(u, |u, r| {
            let start = self.position.floor().max(0.) as usize;
            for i in start..count {
                let b = self.page(i);
                if b.x >= r.x + r.width || b.width == 0. {
                    break;
                }
                if b.x + b.width > r.x {
                    paint(u, i, b)
                }
            }
        })
    }
}
pub struct Panorama;
impl Panorama {
    pub fn sections(view: Rect, position: f32, peek: f32) -> Pivot {
        Pivot {
            view,
            position,
            peek: peek.clamp(0., view.width.max(0.) * 0.5),
        }
    }
}
pub use super::Grid as TileGrid;
pub use super::groups::{Index as GroupedList, Zoom as SemanticZoom};

impl SplitView {
    /// Place the pane above the content. The caller supplies the scrim
    /// dismissal action and can animate either region independently.
    pub fn show<A>(
        self,
        u: &mut Phone<A>,
        view: Rect,
        dismiss: A,
        body: impl FnOnce(&mut Phone<A>, Rect),
        pane: impl FnOnce(&mut Phone<A>, Rect),
    ) {
        let first = u.targets.len();
        ContentPresenter(self.content).show(u, body);
        if self.pane.intersect(view).width <= 0. {
            return;
        }
        if self.overlay {
            u.targets.truncate(first);
            u.fill(view, super::BLACK.opacity(0.45));
            u.target(view, "Close pane", dismiss);
        }
        ContentPresenter(view).show(u, |u, _| pane(u, self.pane))
    }
}
/// Variable groups of fixed-height rows with sticky headers. Build the
/// index once per data change and supply templates for visible items only.
pub struct GroupedView<'a> {
    pub index: &'a GroupedList,
    pub viewport: Rect,
}
impl GroupedView<'_> {
    pub fn show<A>(
        &self,
        u: &mut Phone<A>,
        offset: f32,
        mut heading: impl FnMut(&mut Phone<A>, char, Rect),
        mut row: impl FnMut(&mut Phone<A>, usize, Rect),
    ) -> ScrollViewer {
        use super::groups::{Group, HEADING, PITCH, TOP};
        let groups = &self.index.0;
        let s = ScrollViewer::new(self.viewport, groups.last().map_or(0., Group::end), offset);
        s.show(u, |u, content| {
            let first = groups.partition_point(|g| g.end() <= s.offset);
            for g in &groups[first..] {
                if g.start >= s.offset + self.viewport.height {
                    break;
                }
                let header = rect(
                    content.x,
                    self.viewport.y + g.heading(s.offset) - TOP,
                    content.width,
                    HEADING,
                );
                let top = header.y + HEADING;
                let list = rect(
                    content.x,
                    top,
                    content.width,
                    (content.y + g.end() - top).min(self.viewport.y + self.viewport.height - top),
                );
                let start = ((top - content.y - g.start - HEADING) / PITCH)
                    .floor()
                    .max(0.) as usize;
                ContentPresenter(list).show(u, |u, _| {
                    for j in start..g.count {
                        let y = self.viewport.y + g.row(s.offset, j) - TOP;
                        if y >= self.viewport.y + self.viewport.height {
                            break;
                        }
                        row(u, g.first + j, rect(content.x, y, content.width, PITCH))
                    }
                });
                heading(u, g.key, header)
            }
        });
        s
    }
}
impl super::groups::ZoomFrame {
    pub fn present<A>(
        &self,
        u: &mut Phone<A>,
        directory: bool,
        mut paint: impl FnMut(&mut Phone<A>, bool),
    ) {
        for (index, pose) in [(false, self.detail), (true, self.directory)] {
            if pose.alpha <= 0. && index != directory {
                continue;
            }
            let first = u.targets.len();
            u.begin_pose(self.pivot, pose);
            paint(u, index);
            u.end_pose();
            if index != directory {
                u.targets.truncate(first)
            } else {
                for target in &mut u.targets[first..] {
                    target.bounds = self.project(target.bounds, pose)
                }
            }
        }
    }
}

/// Shared drag state for a Pivot or Panorama. Feed total displacement from
/// touch-down. Release chooses a page without snapping to an unpainted sample.
#[derive(Default)]
pub struct Pager {
    selected: usize,
    origin: Option<f32>,
    motion: super::motion::Track,
}
impl Pager {
    pub fn selected(&self) -> usize {
        self.selected
    }
    pub fn position(&self, now: f64) -> f32 {
        self.motion.value(now)
    }
    pub fn active(&self, now: f64) -> bool {
        self.motion.active(now)
    }
    pub fn dragging(&self) -> bool {
        self.origin.is_some()
    }
    pub fn finish(&mut self) {
        self.origin = None;
        self.motion.snap(self.selected as f32)
    }
    pub fn select(&mut self, index: usize, count: usize, now: f64, reduced: bool) {
        self.selected = index.min(count.saturating_sub(1));
        self.origin = None;
        self.motion.to(
            self.selected as f32,
            now,
            if reduced { 0. } else { super::motion::ENTER },
            super::motion::MOVE,
        )
    }
    pub fn drag(&mut self, dx: f32, pitch: f32, count: usize, now: f64) {
        let start = *self.origin.get_or_insert_with(|| self.motion.value(now));
        self.motion
            .snap((start - dx / pitch.max(1.)).clamp(0., count.saturating_sub(1) as f32))
    }
    pub fn release(&mut self, dx: f32, commit: bool, count: usize, now: f64, reduced: bool) {
        let target = if !commit {
            self.selected
        } else if dx < 0. {
            self.selected.saturating_add(1)
        } else {
            self.selected.saturating_sub(1)
        };
        self.select(target, count, now, reduced)
    }
}

/// Interpolate two arrangements using a shared track, e.g. for a wrap or
/// orientation change. Use the resulting rectangle for painting and hit tests.
pub fn interpolate(from: Rect, to: Rect, progress: f32) -> Rect {
    let t = progress.clamp(0., 1.);
    let mix = |a: f32, b: f32| a + (b - a) * t;
    rect(
        mix(from.x, to.x),
        mix(from.y, to.y),
        mix(from.width, to.width),
        mix(from.height, to.height),
    )
}
