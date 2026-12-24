//! Context menus for short lists of phone commands. The anchor stays
//! stationary while the surface reveals away from the invoking row.
use super::{BLACK, Color, D, Phone, Rect, SURFACE, WHITE, motion, rect};

pub const HOLD_MS: f64 = 500.;
pub const ROW: f32 = 48.;

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub bounds: Rect,
    pub above: bool,
}
impl Layout {
    /// Supply the usable viewport without either system strip.
    pub fn anchored(view: Rect, anchor: Rect, rows: usize) -> Self {
        let width = (view.width - 32.).clamp(0., 240.);
        let height = (ROW * rows as f32).min((view.height - 32.).max(0.));
        let left = view.x + 16.;
        let right = view.x + view.width - 16.;
        let top = view.y + 16.;
        let bottom = view.y + view.height - 16.;
        let below = anchor.y + anchor.height;
        let above = below + height > bottom && anchor.y - top > bottom - below;
        let x = anchor.x.clamp(left, (right - width).max(left));
        let y = if above { anchor.y - height } else { below };
        Self {
            bounds: rect(x, y.clamp(top, (bottom - height).max(top)), width, height),
            above,
        }
    }
    pub fn reveal(self, progress: f32) -> Rect {
        let mut r = self.bounds;
        let h = r.height * progress.clamp(0., 1.);
        if self.above {
            r.y += r.height - h
        }
        r.height = h;
        r
    }
}

impl<A> Phone<A> {
    pub fn context_menu(
        &mut self,
        viewport: Rect,
        layout: Layout,
        progress: f32,
        light: bool,
        choices: Vec<(&str, A)>,
    ) {
        let r = layout.bounds;
        let (paper, ink, edge) = if light {
            (Color(247, 251, 247, 255), BLACK, Color(92, 92, 92, 255))
        } else {
            (SURFACE, WHITE, Color(158, 158, 158, 255))
        };
        self.begin_pose(viewport, motion::Pose::fade(progress));
        self.commands.push(D::PushClip(layout.reveal(progress)));
        self.fill(r, paper);
        for (i, (label, action)) in choices.into_iter().enumerate() {
            let row = rect(r.x, r.y + i as f32 * ROW, r.width, ROW);
            self.with_press(row, |ui, down| {
                if down {
                    ui.fill(row, ink);
                }
                ui.text(
                    rect(row.x + 16., row.y, row.width - 32., ROW),
                    label,
                    17.,
                    if down { paper } else { ink },
                    0,
                );
                ui.target(row, label, action);
            });
        }
        self.stroke(
            rect(r.x + 1., r.y + 1., r.width - 2., r.height - 2.),
            edge,
            2.,
        );
        self.commands.push(D::PopClip);
        self.end_pose();
    }
}
