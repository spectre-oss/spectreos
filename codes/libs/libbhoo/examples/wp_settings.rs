//! Native libbhoo app. Run with cargo run --features wayland --example wp_settings.
use bhoo::{
    systems::metro::{
        Phone,
        app::*,
        controls::{Button, Plane},
        layout::*,
        motion::Switches,
    },
    window::{self, FrameAction, WindowOptions},
};
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Settings,
    Display,
}
#[derive(Clone, Copy, PartialEq)]
enum Action {
    Display,
    Light,
    Large,
    Back,
}
struct Settings {
    routes: NavigationFrame<Page>,
    theme: Theme,
    switches: Switches<Action>,
}
impl Application for Settings {
    type Action = Action;
    fn can_go_back(&self) -> bool {
        self.routes.can_go_back()
    }
    fn update(&mut self, event: Event<Action>, cx: Context) {
        match event {
            Event::Action(Action::Display) => {
                self.routes.navigate(Page::Display, cx.now, cx.reduced);
            }
            Event::Action(Action::Back) | Event::Back => {
                self.routes.back(cx.now, cx.reduced);
            }
            Event::Action(Action::Light) => {
                self.switches.settle(
                    Action::Light,
                    self.theme.plane == Plane::Dark,
                    cx.now,
                    cx.reduced,
                );
                self.theme.plane = if self.theme.plane == Plane::Light {
                    Plane::Dark
                } else {
                    Plane::Light
                }
            }
            Event::Action(Action::Large) => {
                self.switches.settle(
                    Action::Large,
                    self.theme.text_scale <= 1.,
                    cx.now,
                    cx.reduced,
                );
                self.theme.text_scale = if self.theme.text_scale > 1. { 1. } else { 1.35 }
            }
            Event::Scroll(delta) => self.routes.remember(self.routes.current().offset + delta),
        }
    }
    fn view(&mut self, u: &mut Phone<Action>, cx: Context) -> bool {
        if cx.reduced {
            self.routes.finish()
        }
        self.switches.tick(cx.now, cx.reduced);
        let theme = self.theme;
        let mut limit = 0.;
        let current = self.routes.current().page;
        self.routes.show(u, cx.view, cx.now, |u, entry, r| {
            let detail = entry.page == Page::Display;
            let page = MetroPage::new(
                r,
                Insets::default(),
                theme.line(Type::Title) + 24.,
                if detail {
                    CommandBar::measure(r.width - 32., 1, theme) + 16.
                } else {
                    0.
                },
                0.,
            );
            page.compose(
                u,
                theme,
                if detail { "display" } else { "settings" },
                |u, body| {
                    let viewer = Form::scroll(u, body, theme, entry.offset, |form| {
                        if detail {
                            form.text("appearance", Type::Section)
                                .toggle_at(
                                    "Light theme",
                                    theme.plane == Plane::Light,
                                    self.switches.position(
                                        Action::Light,
                                        theme.plane == Plane::Light,
                                        cx.now,
                                    ),
                                    Action::Light,
                                )
                                .toggle_at(
                                    "Large text",
                                    theme.text_scale > 1.,
                                    self.switches.position(
                                        Action::Large,
                                        theme.text_scale > 1.,
                                        cx.now,
                                    ),
                                    Action::Large,
                                );
                        } else {
                            form.text("system", Type::Section).button(
                                "Display",
                                Button::Primary,
                                Action::Display,
                            );
                        }
                    });
                    if entry.page == current {
                        limit = viewer.limit
                    }
                },
            );
            if detail {
                CommandBar(Insets::xy(16., 8.).apply(page.commands)).show(
                    u,
                    theme,
                    &[("Back", Action::Back)],
                )
            }
        });
        self.routes
            .remember(self.routes.current().offset.min(limit));
        self.routes.active(cx.now) || self.switches.active(cx.now)
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = Settings {
        routes: NavigationFrame::new(Page::Settings),
        theme: Theme::default(),
        switches: Default::default(),
    };
    let mut host = Host::default();
    let smoke = std::env::args().any(|a| a == "--smoke-test");
    window::run(
        WindowOptions {
            title: "WP Settings".into(),
            size: [360, 640],
            capture: std::env::var_os("BHOO_CAPTURE").map(Into::into),
            ..Default::default()
        },
        move |f| {
            let active = host.frame(&mut app, f);
            if smoke {
                FrameAction::Exit
            } else if active {
                FrameAction::Redraw
            } else {
                FrameAction::Wait
            }
        },
    )
}
