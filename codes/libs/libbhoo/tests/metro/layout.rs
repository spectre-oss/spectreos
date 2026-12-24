use bhoo::systems::metro::{BLUE, Phone, app::*, layout::*, rect};
use bhoo::{Input, Key, KeyInput, Ui};

#[test]
fn stack_measures_before_margins_and_padding_are_removed() {
    let mut stack = StackPanel::vertical(rect(4., 12., 160., 120.), 8.);
    let spec = BoxSpec {
        margin: Insets::xy(4., 2.),
        padding: Insets::xy(8., 6.),
        min: [0., 48.],
        align: [Align::End, Align::Center],
        ..Default::default()
    };
    assert_eq!(spec.measure([52., 16.], [160., 120.]), [76., 52.]);
    assert_eq!(stack.child(spec, [52., 16.]), rect(100., 20., 52., 36.));
    assert_eq!(stack.take(90.), rect(4., 72., 160., 60.));
    assert_eq!(stack.remaining().height, 0.);
}
#[test]
fn tracks_auto_star_and_spans() {
    use Length::*;
    let mut grid = Grid::new(&[Px(36.), Auto, Star(1.), Star(2.)], &[Auto, Star(1.)], 4.);
    grid.measure(1, 0, [60., 32.]);
    grid.measure(1, 0, [40., 20.]);
    let g = grid.arrange(rect(10., 10., 348., 144.));
    assert_eq!(g.cell(2, 1), rect(114., 46., 80., 108.));
    assert_eq!(g.span(2, 1, 2, 1), rect(114., 46., 244., 108.));
    assert_eq!(g.span(0, 0, 4, 2), rect(10., 10., 348., 144.));
    assert_eq!(g.cell(80, 40).width, 0.);
}
#[test]
fn safe_areas_and_keyboard_do_not_double_inset() {
    let safe = Insets {
        top: 27.,
        bottom: 47.,
        ..Default::default()
    };
    let p = MetroPage::new(rect(0., 0., 360., 640.), safe, 63., 48., 240.);
    assert_eq!(p.content, rect(0., 90., 360., 262.));
    assert_eq!(p.commands.y, 352.);
    assert_eq!(
        MetroPage::new(rect(0., 0., 45., 25.), safe, 80., 30., 0.)
            .content
            .height,
        0.
    );
}
#[test]
fn responsive_columns_and_pane_minima() {
    for (width, cols) in [(599., 4), (600., 8), (1007., 8), (1008., 12)] {
        assert_eq!(Adaptive::new(width).columns, cols)
    }
    let view = rect(0., 0., 360., 640.);
    assert_eq!(Adaptive::new(360.).columns(view, 0, 2).width, 158.);
    assert!(MasterDetail::new(view, [160., 220.], true).master.is_none());
    let desktop = rect(0., 0., 1280., 760.);
    let split = MasterDetail::new(desktop, [250., 500.], false);
    assert!((split.master.unwrap().width - 378.6667).abs() < 0.001);
    assert!(split.detail.is_some());
    assert!(
        MasterDetail::new(desktop, [470., 500.], false)
            .detail
            .is_none()
    );
}
#[test]
fn wrap_relative_and_canvas_use_local_origin() {
    let r = rect(10., 12., 100., 200.);
    let mut wrap = WrapPanel::new(r, 4.);
    let a = wrap.take(44., 50.);
    let b = wrap.take(52., 32.);
    assert_eq!(
        b,
        RelativePanel(r).place(Anchor::After(a, 4.), Anchor::AlignStart(a), [52., 32.])
    );
    assert_eq!(wrap.take(150., 36.), Canvas(r).at(0., 54., 150., 36.));
    assert_eq!(wrap.extent(), 90.);
}
#[test]
fn virtual_collection_is_bounded_and_clips_hit_testing() {
    let view = rect(4., 30., 330., 130.);
    let grid = GridView::new(view, 3, 44., 6.);
    assert_eq!(grid.visible(100000, 44.), 3..12);
    let mut phone = Phone::new(BLUE);
    phone.target(rect(0., 0., 4., 4.), "prior", 0);
    let scroll = grid.show(&mut phone, 100000, 788., |u, i, b| u.target(b, "card", i));
    assert!(phone.targets.len() <= 13);
    assert_eq!(phone.hit([10., 29.]), None);
    assert_eq!(phone.hit([10., 30.]), Some(&45));
    assert_eq!(phone.hit([1., 2.]), Some(&0));
    assert_eq!(phone.hit([10., 160.]), None);
    assert_eq!(scroll.reveal(rect(4., 12., 20., 30.)), 770.);
    assert_eq!(grid.visible(0, 100.), 0..0);
}
#[test]
fn grouping_sticky_header_selection_and_overlay_focus() {
    let index = GroupedList::sorted(['A', 'A', 'B', 'B', 'C', 'C']);
    let mut ui = Phone::new(BLUE);
    let viewport = rect(0., 0., 240., 180.);
    GroupedView {
        index: &index,
        viewport,
    }
    .show(
        &mut ui,
        54.,
        |u, k, b| u.target(b, "heading", k as usize),
        |u, i, b| u.target(b, "row", i),
    );
    assert_eq!(ui.hit([2., 2.]), Some(&65));
    assert_eq!(ui.hit([2., 50.]), Some(&1));
    let mut sel = Selection::new(true);
    for key in [54, 32, 54] {
        sel.choose(key)
    }
    assert_eq!(sel.selected, [32]);
    ui.begin_frame(BLUE);
    SplitView::new(viewport, 120., 180., 1.).show(
        &mut ui,
        viewport,
        3,
        |u, b| u.target(b, "background", 1),
        |u, b| u.target(b, "pane", 2),
    );
    assert_eq!(ui.targets.len(), 2);
    assert_eq!(ui.hit([180., 50.]), Some(&3));
    assert_eq!(ui.hit([55., 50.]), Some(&2));
}
#[test]
fn panorama_peek_and_drag_commit() {
    let v = rect(0., 0., 360., 600.);
    let pivot = Panorama::sections(v, 1., 48.);
    assert_eq!(pivot.page(2).x, 312.);
    assert_eq!(pivot.settle(-180., 0., 3), 2);
    assert_eq!(pivot.settle(5., 1800., 3), 0);
    let mut ui = Phone::new(BLUE);
    pivot.show(&mut ui, 10, |u, i, b| u.target(b, "section", i));
    assert_eq!(ui.targets.len(), 2);
    assert_eq!(ui.targets[1].bounds.width, 48.);
}
#[test]
fn navigation_preserves_history_and_never_activates_outgoing_targets() {
    let mut frame = NavigationFrame::new(0);
    frame.remember(141.);
    assert_eq!(
        frame.navigate(1, 10., false),
        Some([Lifecycle::Leaving(0), Lifecycle::Entered(1)])
    );
    assert_eq!(frame.navigate(1, 90., false), None);
    let mut ui = Phone::new(BLUE);
    frame.show(&mut ui, rect(0., 0., 360., 400.), 90., |u, e, b| {
        u.target(b, "page", e.page)
    });
    assert!(ui.targets[0].bounds.x > 0.);
    assert_eq!(ui.targets.len(), 1);
    assert_eq!(ui.hit([1., 8.]), None);
    assert_eq!(
        frame.back(110., true),
        Some([Lifecycle::Leaving(1), Lifecycle::Resumed(0)])
    );
    assert_eq!(frame.current().offset, 141.);
    assert!(!frame.active(110.));
    frame.restore(0, [0, 3, 4]);
    assert_eq!(frame.parent().unwrap().page, 3);
}
#[test]
fn animated_reflow_retargets_from_current_frame() {
    let mut a = AnimatedLayout::default();
    let left = rect(10., 12., 60., 44.);
    let right = rect(200., 120., 160., 100.);
    assert_eq!(a.arrange(left, 0., false), left);
    assert_eq!(a.arrange(right, 0., false), left);
    let b = a.arrange(right, 100., false);
    assert!(b.x > 10. && b.x < 200.);
    assert_eq!(a.arrange(left, 100., false), b);
    assert_eq!(a.arrange(left, 120., true), left);
    assert!(!a.active(120.));
}
#[derive(Default)]
struct Fixture {
    count: usize,
    scroll: f32,
}
impl Application for Fixture {
    type Action = usize;
    fn can_go_back(&self) -> bool {
        self.count > 0
    }
    fn update(&mut self, e: Event<usize>, _: Context) {
        match e {
            Event::Action(i) => self.count += i,
            Event::Back => self.count = 0,
            Event::Scroll(dy) => self.scroll += dy,
        }
    }
    fn view(&mut self, u: &mut Phone<usize>, cx: Context) -> bool {
        u.button(cx.view, "activate", 1);
        false
    }
}
#[test]
fn native_keyboard_semantics_and_back() {
    let mut host = Host::default();
    let mut app = Fixture::default();
    let mut ui = Ui::default();
    let step = |ui: &mut Ui, host: &mut Host<usize>, app: &mut Fixture, key: Option<Key>| {
        ui.frame(
            Input {
                key: key.map(|key| KeyInput {
                    key,
                    pressed: true,
                    repeat: false,
                    shift: false,
                }),
                ..Default::default()
            },
            rect(0., 0., 100., 100.),
            0.,
            |f| {
                host.frame(app, f);
            },
        );
    };
    step(&mut ui, &mut host, &mut app, None);
    step(&mut ui, &mut host, &mut app, Some(Key::Tab));
    assert!(ui.semantics()[0].focused);
    step(&mut ui, &mut host, &mut app, Some(Key::Enter));
    assert_eq!(app.count, 1);
    assert!(ui.has_escape_target());
    step(&mut ui, &mut host, &mut app, Some(Key::Escape));
    assert_eq!(app.count, 0);
    assert!(!ui.has_escape_target());
}
#[test]
fn pointer_drag_and_cancel_do_not_click() {
    let mut host = Host::default();
    let mut app = Fixture::default();
    for (y, pressed, released, cancelled) in [
        (50., false, false, false),
        (50., true, false, false),
        (24., false, true, false),
        (30., true, false, false),
        (30., false, true, true),
        (50., true, false, false),
        (50., false, true, false),
    ] {
        host.render(
            &mut app,
            rect(0., 0., 100., 100.),
            Input {
                pointer: Some([10., y]),
                pressed,
                released,
                cancelled,
                ..Default::default()
            },
            false,
        );
    }
    assert_eq!(app.scroll, 26.);
    assert_eq!(app.count, 1);
}

#[test]
fn measured_form_clamps_scroll_and_runs_paint_once() {
    let mut ui = Phone::new(BLUE);
    let mut painted = 0;
    let viewport = rect(10., 10., 240., 96.);
    let s = Form::scroll(&mut ui, viewport, Theme::default(), 500., |form| {
        form.text("title", Type::Title)
            .child(60., |u, b| {
                painted += 1;
                u.target(b, "control", 1);
            })
            .toggle("Enabled", true, 2);
    });
    assert_eq!(painted, 1);
    assert_eq!(s.content.height, 48. + 60. + 56. + 16.);
    assert_eq!(s.offset, 84.);
    assert_eq!(ui.hit([12., 104.]), Some(&2));
    assert_eq!(ui.hit([12., 108.]), None);
    assert_eq!(CommandBar::measure(188., 2, Theme::default()), 104.);
}
#[test]
fn pivot_flick_cancellation_and_retarget_are_continuous() {
    let mut pager = Pager::default();
    pager.release(-280., true, 3, 100., false);
    assert_eq!(pager.position(100.), 0.);
    let midpoint = pager.position(210.);
    assert!(midpoint > 0. && midpoint < 1.);
    pager.drag(0., 300., 3, 210.);
    assert_eq!(pager.position(210.), midpoint);
    pager.drag(90., 300., 3, 240.);
    pager.release(90., false, 3, 270., false);
    assert_eq!(pager.position(550.), 1.);
    pager.select(5, 3, 600., true);
    assert_eq!(pager.position(600.), 2.);
}
#[test]
fn reverse_navigation_keeps_the_same_page_boundary() {
    let mut frame = NavigationFrame::new(0);
    frame.navigate(1, 0., false);
    let mut ui = Phone::new(BLUE);
    let r = rect(0., 0., 360., 600.);
    frame.show(&mut ui, r, 80., |u, _, b| u.target(b, "new", 1));
    let edge = ui.targets[0].bounds.x;
    ui.begin_frame(BLUE);
    frame.back(80., false);
    frame.show(&mut ui, r, 80., |u, _, b| u.target(b, "old", 0));
    assert!((ui.targets[0].bounds.width - edge).abs() < 0.001);
    assert!(frame.active(80.));
}
