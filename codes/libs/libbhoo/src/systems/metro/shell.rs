use super::*;
#[derive(Clone, Copy)]
pub enum Entrance {
    Launch,
    FromLeft,
    FromRight,
    FromTop,
}
/// Independent vertical displacement of the system indicators in phone units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StatusOffsets {
    pub sim: f32,
    pub battery: f32,
    pub time: f32,
}
impl<A> Phone<A> {
    /// Wrap the incoming page in a short decelerating transform. Returns
    /// whether to request another frame. Pair with end_entrance even at rest.
    pub fn entrance(&mut self, kind: Entrance, r: Rect, elapsed_ms: f32) -> bool {
        use super::motion::*;
        let t = 1. - IN.sample(elapsed_ms / ENTER);
        let pose = match kind {
            Entrance::Launch => app_entry(elapsed_ms),
            Entrance::FromLeft => Pose::slide(-r.width * t, 0.),
            Entrance::FromRight => Pose::slide(r.width * t, 0.),
            Entrance::FromTop => Pose::slide(0., -r.height * t),
        };
        self.begin_pose(r, pose);
        elapsed_ms
            < if matches!(kind, Entrance::Launch) {
                420.
            } else {
                ENTER
            }
    }
    pub fn end_entrance(&mut self) {
        self.end_pose()
    }
    pub fn status_bar(&mut self, width: f32, minutes: u16, battery: f32, action: A) {
        self.status_strip(width, minutes, battery, false, action)
    }
    pub fn status_strip(
        &mut self,
        width: f32,
        minutes: u16,
        battery: f32,
        transparent: bool,
        action: A,
    ) {
        self.status_strip_theme(width, minutes, battery, transparent, false, action)
    }
    pub fn status_strip_theme(
        &mut self,
        width: f32,
        minutes: u16,
        battery: f32,
        transparent: bool,
        light: bool,
        action: A,
    ) {
        if !transparent {
            self.fill(rect(0., 0., width, 27.), BLACK)
        }
        self.status_indicators(width, minutes, battery, light, StatusOffsets::default());
        self.target(rect(0., 0., width, 27.), "Action center", action);
    }

    /// The status surface and hit area are independent of these moving glyphs.
    pub fn status_indicators(
        &mut self,
        width: f32,
        minutes: u16,
        battery: f32,
        light: bool,
        offset: StatusOffsets,
    ) {
        let ink = if light {
            Color(89, 94, 90, 255)
        } else {
            Color(194, 197, 195, 255)
        };
        self.commands.push(D::PushClip(rect(0., 0., width, 27.)));
        let y = offset.sim;
        let points = [
            [24.8, 18.],
            [20.4, 18.],
            [20.4, 6.8],
            [26.8, 6.8],
            [29., 9.],
            [29., 10.4],
        ];
        for pair in points.windows(2) {
            self.line(
                [pair[0][0], y + pair[0][1]],
                [pair[1][0], y + pair[1][1]],
                0.9,
                ink,
            );
        }
        self.commands.push(D::Outline {
            bounds: rect(24.4, y + 11.6, 6., 6.),
            radius: 3.,
            width: 1.,
            color: ink,
        });
        self.line([25.2, y + 12.4], [29.6, y + 16.8], 0.9, ink);
        let x = width - 67.6;
        let y = offset.battery;
        self.stroke(rect(x, y + 8.4, 18.8, 8.8), ink, 0.9);
        self.fill(rect(x + 19.2, y + 11.5, 1.1, 2.6), ink);
        self.fill(
            rect(x + 1.3, y + 9.7, 16.2 * battery.clamp(0., 1.), 6.2),
            ink,
        );
        self.text(
            rect(width - 47., offset.time + 1., 38.4, 27.),
            &format!("{}:{:02}", minutes / 60 % 24, minutes % 60),
            12.4,
            ink,
            2,
        );
        self.commands.push(D::PopClip);
    }
    pub fn navigation_bar(&mut self, r: Rect, [back, start, search]: [A; 3]) {
        self.navigation_bar_theme(r, [back, start, search], false)
    }
    pub fn navigation_bar_theme(&mut self, r: Rect, [back, start, search]: [A; 3], light: bool) {
        self.fill(
            r,
            if light {
                Color(198, 203, 199, 255)
            } else {
                BLACK
            },
        );
        let ink = if light {
            BLACK
        } else {
            Color(197, 200, 198, 255)
        };
        // The projection places the glyphs at x=90, 229 and 370. Keep the
        // entire third of the surface as the touch target for each command.
        let cy = r.y + r.height * 0.5;
        let cx = r.x + r.width * 0.2;
        self.line([cx - 9., cy], [cx + 10., cy], 1.2, ink);
        for sign in [-1., 1.] {
            self.line([cx - 9., cy], [cx - 0.4, cy + sign * 8.6], 1.2, ink);
        }
        let cx = r.x + r.width * 229. / 450.;
        for sign in [-1., 1.] {
            for (l, h, outer) in [(-9.2, -1.6, 7.8), (0., 9.6, 9.1)] {
                let top = if sign < 0. { cy - outer } else { cy + 0.8 };
                self.fill(rect(cx + l, top, h - l, outer - 0.8), ink);
                self.line(
                    [cx + l, cy + sign * (outer - 0.4)],
                    [cx + h, cy + sign * (outer + 0.7)],
                    1.,
                    ink,
                );
            }
        }
        let cx = r.x + r.width * 374. / 450.;
        self.commands.push(D::Outline {
            bounds: rect(cx - 6.3, cy - 9.5, 12.6, 12.6),
            radius: 6.3,
            width: 1.2,
            color: ink,
        });
        self.line([cx - 4.4, cy + 1.2], [cx - 12.8, cy + 9.6], 1.45, ink);
        let step = r.width / 3.;
        for (i, (name, a)) in [("Back", back), ("Start", start), ("Search", search)]
            .into_iter()
            .enumerate()
        {
            self.target(rect(r.x + step * i as f32, r.y, step, r.height), name, a);
        }
    }
    pub fn toast(&mut self, r: Rect, message: &str, action: A) {
        self.fill(r, self.accent);
        self.text(
            rect(r.x + 14., r.y, r.width - 28., r.height),
            message,
            16.,
            WHITE,
            0,
        );
        self.target(r, message, action)
    }
    pub fn flyout_bounds(screen: Rect, choices: usize) -> Rect {
        let h = 52. * (choices + 1) as f32;
        rect(
            screen.x + 26.,
            screen.y + (screen.height - h) / 2.,
            screen.width - 52.,
            h,
        )
    }
    pub fn flyout(&mut self, screen: Rect, title: &str, dismiss: A, choices: Vec<(&str, A)>) {
        self.targets.clear();
        self.fill(screen, BLACK.opacity(0.5));
        self.target(screen, "Close", dismiss);
        let Rect { x, y, width, .. } = Self::flyout_bounds(screen, choices.len());
        self.fill(rect(x, y, width, 52.), SURFACE);
        self.text(rect(x + 14., y, width - 28., 52.), title, 20., WHITE, 0);
        for (i, (label, a)) in choices.into_iter().enumerate() {
            self.button(rect(x, y + 52. * (i + 1) as f32, width, 51.), label, a)
        }
    }
    pub fn checkbox(&mut self, r: Rect, label: &str, checked: bool, action: A) {
        self.controls(controls::Plane::Dark)
            .checkbox(r, label, checked, action)
    }
    pub fn radio(&mut self, r: Rect, label: &str, selected: bool, action: A) {
        self.controls(controls::Plane::Dark)
            .radio(r, label, selected, action)
    }
}
