use bhoo::systems::metro::*;

#[test]
fn tracks() {
    let g = Grid {
        width: 356.,
        gap: 4.,
    };
    assert_eq!(g.at(2, 1, Span::Wide), rect(120., 60., 236., 116.))
}
#[test]
fn badge_and_overlay() {
    let mut ui = Phone::new(BLUE);
    let r = rect(0., 0., 110., 110.);
    ui.tile(
        r,
        Tile {
            title: "Inbox",
            symbol: Symbol::None,
            fill: BLUE,
            count: 124,
        },
        1,
    );
    assert_eq!(ui.targets[0].label, "Inbox, 124");
    ui.button(r, "Close", 2);
    assert_eq!(ui.hit([1., 1.]), Some(&2));
    assert_eq!(ui.hit([110., 1.]), None)
}
#[test]
fn bands_do_not_overlap() {
    use Span::*;
    let g = Grid {
        width: 352.,
        gap: 4.,
    };
    let tiles = g.pack([
        Small, Small, Small, Small, Square, Square, Large, Wide, Square, Small,
    ]);
    assert_eq!(tiles[2], g.at(0, 1, Small));
    assert_eq!(tiles[4], g.at(2, 0, Square));
    for (i, r) in tiles.iter().enumerate() {
        assert!(r.x + r.width <= 352.01);
        for other in &tiles[..i] {
            let cut = r.intersect(*other);
            assert!(cut.width <= 0. || cut.height <= 0.)
        }
    }
}

#[test]
fn tracks_reverse_from_visible_state() {
    use motion::*;
    let mut t = Track::default();
    t.to(1., 10., SETTLE, MOVE);
    let half = t.value(90.);
    assert!(half > 0. && half < 1.);
    t.to(0., 90., SETTLE, MOVE);
    assert_eq!(t.value(90.), half);
    assert!(t.value(140.) < half);
    assert_eq!(t.value(250.), 0.);
    assert!(!t.active(250.));
    t.to(1., 250., 0., MOVE);
    assert_eq!(t.value(250.), 1.);
}
#[test]
fn lumia_launch_and_return_landmarks() {
    use motion::*;
    for (ms, edge) in [(67., 28.), (117., 17.), (183., 10.), (233., 6.), (283., 5.)] {
        let margin = 225. * (1. - app_entry(ms).scale);
        assert!(
            (edge - margin).abs() < 3.,
            "dial pad edge at {ms}ms was {margin}"
        );
    }
    let top = tile_wave(150., 0., false, false);
    let bottom = tile_wave(150., 0.84, false, false);
    assert!(top.alpha < bottom.alpha && top.scale > bottom.scale);
    assert_eq!(app_entry(0.).alpha, 0.);
    assert_eq!(tile_wave(300., 0.8, false, false).alpha, 0.);
    assert!(tile_wave(250., 0.8, true, false).alpha > tile_wave(250., 0., true, false).alpha);
    assert!(tile_wave(740., 0., true, false).scale > 0.995);
}
#[test]
fn elastic_edge_does_not_move_wallpaper() {
    use motion::*;
    let mut k = Kinetic::default();
    k.down(0., 500.);
    let limit = 391.;
    for (dt, dy, bg) in [(16., 330., 110.), (33., 360., 120.), (66., 403., 130.33)] {
        let off = k.drag(dt, 500. - dy, dy, limit);
        assert!((wallpaper(off, limit, 300.) - bg).abs() < 0.01);
    }
    assert!(k.elastic > 0.);
    k.up(66., false);
    let a = k.advance(166., limit, limit);
    assert_eq!(a, limit);
    assert!(k.elastic > 0. && k.elastic < 3.);
    k.advance(340., limit, limit);
    assert_eq!(k.elastic, 0.);
}
#[test]
fn kinetic_distance_is_refresh_independent() {
    use motion::Kinetic;
    let run = |steps| {
        let mut k = Kinetic::default();
        k.down(0., 300.);
        let mut y = k.drag(20., 260., 40., 2000.);
        k.up(20., false);
        for i in 1..=steps {
            y = k.advance(20. + 500. * i as f64 / steps as f64, y, 2000.)
        }
        y
    };
    assert!((run(30) - run(60)).abs() < 0.01);
}
#[test]
fn editor_reserves_footprint_and_opens_a_band() {
    use Span::*;
    let spans = [Square, Small, Small, Small, Small, Square, Square];
    let cells = Grid::pack_cells(spans);
    let next = Grid::relocate(&spans, &cells, 0, [1, 0]);
    assert!(Grid::valid(&spans, &next));
    assert_eq!(next[0], [1, 0]);
    assert_eq!(next[5], cells[5]);
    let mut spans = spans;
    spans[0] = Small;
    assert_eq!(Grid::resized(&spans, &next, 0), next);
    spans[0] = Wide;
    let wide = Grid::resized(&spans, &next, 0);
    assert_eq!(wide[0], [1, 0]);
    for n in 1..wide.len() {
        assert_eq!(wide[n], [next[n][0], next[n][1] + 2])
    }
    assert!(Grid::valid(&spans, &wide));
    assert!(!Grid::valid(&[Wide], &[[usize::MAX, 0]]));
}
#[test]
fn edit_contraction_matches_recorded_pitch() {
    let r = rect(10., 36., 143., 143.);
    let origin = [230., 392.];
    let tile = edit::tile_bounds(r, origin, 1., false);
    assert!((tile.width - 119.).abs() < 1.);
    let next = edit::tile_bounds(rect(158., 36., 143., 143.), origin, 1., false);
    assert!((next.x - tile.x - 133.).abs() < 1.);
    assert_eq!(edit::tile_bounds(r, origin, 1., true).width, r.width);
    assert_eq!(edit::tile_bounds(r, origin, 0., true), r);
}
#[test]
fn coast_motion_matches_registered_frames() {
    for (scroll, background) in [(0., 0.), (73., 21.), (209., 62.), (540., 160.)] {
        assert!(
            (motion::coast_offset(scroll * 0.8, 432., false, None) * 1.25 - background).abs() < 1.
        );
    }
    assert_eq!(motion::coast_offset(432., 432., true, None) * 1.25, 100.);
    assert_eq!(
        motion::coast_offset(432., 432., false, Some(folder::Frame::at(1.))) * 1.25,
        136.
    );
}
#[test]
fn edit_contraction_tracks_lumia_keyframes() {
    let r = rect(158., 184., 291., 143.);
    let curve = edit::CONTRACT;
    // Right edge of Weather in the 15 fps recording starting at 221 s.
    for (frame, x) in [
        (10, 448.),
        (11, 438.),
        (12, 432.),
        (14, 426.),
        (16, 421.),
        (20, 419.),
        (24, 416.),
    ] {
        let k = curve.sample((frame - 10) as f32 * 1000. / (15. * 960.));
        let b = edit::tile_bounds(r, [230., 392.], k, false);
        assert!((b.x + b.width - x).abs() < 3.5, "frame {frame}");
    }
}
#[test]
fn action_center_landmarks_and_partial_release() {
    use drawer::*;
    for (frame, top) in [
        (233, 86.),
        (234, 92.),
        (236, 194.),
        (238, 312.),
        (239, 322.),
    ] {
        let k = EXPAND.sample((frame - 233) as f32 * 1000. / (30. * EXPAND_MS));
        let panel = Drawer::new(640., 1., 1. - k);
        assert!(
            (panel.action(12).y * 1.25 - top).abs() < 3.,
            "frame {frame}"
        );
    }
    let half = Drawer::new(640., 246. / 800., 1.);
    assert!((half.dim - 0.75).abs() < 0.01);
    assert!((half.action(12).y * 1.25 - 86.).abs() < 1.);
    assert!(!Drawer::opens(false, 640., 129., 0.35));
    assert!(Drawer::opens(false, 640., 129., 1.5));
    assert!(!Drawer::opens(true, 640., -155., 0.));
}
#[test]
fn live_tile_pauses_mid_slide_and_keeps_the_full_dwell() {
    let mut tile = motion::LiveTile::default();
    assert_eq!(tile.sample(0., true).wake_after, Some(8000.));
    let before = tile.sample(8110., true);
    assert!(before.moving && before.slide > 0. && before.slide < 1.);
    assert!(!tile.sample(8110., false).moving);
    assert_eq!(tile.sample(45000., true).slide, before.slide);
    assert_eq!(tile.sample(45310., true).slide, 1.);
    assert_eq!(tile.sample(53309., true).wake_after, Some(1.));
    assert!(tile.sample(53310., true).moving);
    assert_eq!(tile.sample(53730., true).slide, 0.);
}

#[test]
fn group_push_off_and_end_clamp() {
    let i = groups::Index::sorted("AABCCC".chars());
    assert_eq!(i.0[0].heading(40.), groups::TOP);
    assert_eq!(i.0[0].heading(120.), 40.);
    assert_eq!(i.current(136.), Some('B'));
    assert_eq!(i.anchor('C', 300.), Some(i.limit(300.)));
    assert_eq!(i.anchor('D', 300.), None);
}
#[test]
fn page_flick_uses_release_direction_then_expires() {
    let mut pan = motion::Pan::default();
    pan.begin(0., 300., 0.);
    let far = pan.sample(220., 120.);
    assert!(pan.commits(220., far, 360.));
    let reversed = pan.sample(240., 150.);
    assert!(!pan.commits(240., reversed, 360.));
    assert!(pan.commits(360., reversed, 360.));
}

#[test]
fn keyboard_preview_follows_the_key_and_stays_inside_edges() {
    let pane = rect(0., 331., 360., keyboard::HEIGHT);
    for (x, expected) in [(0., 0.), (180., 176.4), (324., 316.8)] {
        let p = keyboard::preview_bounds(pane, rect(x, 376., 36., 54.));
        assert_eq!(p, rect(expected, 316., 43.2, 58.4));
    }
}

#[test]
fn keyboard_dismissal_tracks_two_edges_and_reverses() {
    let mut r = keyboard::Reveal::default();
    r.snap(true);
    r.update(false, 0., 0., false);
    for (i, (travel, inset)) in [(0., 0.), (8., 5.), (23., 14.), (58., 36.), (174., 53.)]
        .into_iter()
        .enumerate()
    {
        let [h, c] = r.sample(i as f64 * 1000. / 15.);
        assert!(((1. - h) * 327.5 - travel).abs() < 0.01);
        assert!((c * 1.25 - inset).abs() < 0.01);
    }
    let mid = r.sample(273.);
    r.update(true, 273., 0., false);
    assert_eq!(r.sample(273.), mid);
    assert_eq!(r.sample(520.), [1., 0.]);
    r.update(false, 520., 0., true);
    assert_eq!(r.sample(520.), [0., 0.]);
}

#[test]
fn start_return_tracks_solid_tiles_and_wallpaper_together() {
    use motion::tile_wave;
    for (frame, row, s, a) in [
        (61, 4, 0.817, 0.19),
        (62, 3, 0.809, 0.15),
        (65, 2, 0.841, 0.26),
        (66, 1, 0.797, 0.12),
        (67, 0, 0.835, 0.24),
        (71, 1, 0.938, 0.83),
    ] {
        let y = (2. + row as f32 * 356. / 3.) / 566.;
        let pose = tile_wave((frame - 47) as f32 * 1000. / 60., y, true, false);
        assert!((pose.scale - s).abs() < 0.003);
        assert!((pose.alpha - a).abs() < 0.01);
    }
    for i in 0..=50 {
        let row = i as f32 / 50.;
        let mut last = tile_wave(0., row, true, false);
        for ms in (1..=900).step_by(5) {
            let p = tile_wave(ms as f32, row, true, false);
            assert!(p.scale >= last.scale && p.alpha >= last.alpha);
            last = p;
        }
        assert_eq!((last.scale, last.alpha), (1., 1.));
    }
}

#[test]
fn start_exit_clears_the_full_grid_after_the_lower_rows() {
    use motion::tile_wave;
    for (frame, scale, opacity) in [
        (44, 1.09, 1.),
        (46, 1.285, 1.),
        (48, 1.385, 0.82),
        (49, 1.665, 0.32),
        (50, 1.84, 0.05),
    ] {
        let ms = (frame - 38) as f32 * 1000. / 60.;
        let weather = tile_wave(ms, (2. + 356. / 3.) / 566., false, false);
        assert!((weather.scale - scale).abs() < 0.001);
        assert!((weather.alpha - opacity).abs() < 0.001);
    }
    for selected in [true, false] {
        assert!(tile_wave(250., 0.85, false, selected).alpha > 0.8);
        for i in 0..=50 {
            let row = i as f32 / 50.;
            assert_eq!(tile_wave(267., row, false, selected).alpha, 0.);
        }
    }
}

#[test]
fn phone_search_rises_rotates_and_settles() {
    let frame = |i: f32| finder::Entrance::at(i * 1000. / 15.);
    assert_eq!(frame(0.).surface, 0.);
    assert!((finder::start_exit(200.).alpha - 0.354).abs() < 0.001);
    for (i, y, offset) in [
        (13., 246., 19.),
        (15., 159., 3.),
        (18., 92., 0.),
        (20., 57., 0.),
        (23., 62., 0.),
    ] {
        let p = frame(i);
        assert!((p.ring_y * 1.25 - y).abs() < 0.01);
        assert!((p.field_offset * 1.25 - offset).abs() < 0.01);
    }
    assert!(frame(20.).width < frame(20.).inner_width);
    let mut k = keyboard::Reveal::default();
    k.update_search(true, 0., 1000. / 3., false);
    for (i, gap) in [
        (5., 327.5),
        (6., 118.),
        (7., 31.),
        (8., 13.),
        (9., 2.),
        (10., 0.),
    ] {
        let age = i * 1000. / 15.;
        assert!(((1. - k.sample(age)[0]) * 327.5 - gap).abs() < 0.01);
    }
    let at = k.sample(425.);
    k.update_search(false, 425., 0., false);
    assert_eq!(at, k.sample(425.));
}

#[test]
fn slider_reversed_rail_preview_and_cancel() {
    use slider::*;
    let rail = Rail {
        left: 292.,
        right: 20.,
        y: 100.,
    };
    let range = Scale {
        min: 300,
        max: 450,
        step: 50,
    };
    let mut c = Slider::new(range, 400);
    c.begin(rail, 225., 0., false);
    assert_eq!(c.preview(0.), 350);
    assert_eq!(c.committed(), 400);
    c.drag(rail, 8.);
    assert_eq!(c.preview(5.), 450);
    assert_eq!(c.end(true, 10., false), None);
    assert_eq!(c.position(180.), range.fraction(400));
    c.begin(rail, 500., 200., false);
    assert_eq!(c.end(false, 205., false), Some(300));
    assert_eq!(c.end(false, 206., false), None);
    let mut fixed = Slider::new(Scale { max: 300, ..range }, 400);
    fixed.begin(rail, 30., 0., false);
    assert!(!fixed.held());
    assert_eq!(fixed.committed(), 300);
    let (a, hidden) = motion::settings_entry(200.);
    let (b, visible) = motion::settings_entry(267.);
    assert!(a.y > b.y && a.alpha < b.alpha);
    assert_eq!((hidden, visible), (0., 1.));
}

#[test]
fn action_center_light_pull_and_departure() {
    use drawer::*;
    for (edge, gap, opacity) in [
        (98., 189., 0.245),
        (173., 199., 0.49),
        (325., 202., 0.69),
        (388., 202., 0.78),
    ] {
        let panel = Drawer::new(640., edge / 800., 1.);
        let y = 771. + (180. - 771.) * panel.backdrop_scale();
        // The first gap is covered after the second sample.
        if edge < 200. {
            assert!((y - gap).abs() < 2.);
        } else {
            assert!((771. + (327. - 771.) * panel.backdrop_scale() - 349.).abs() < 1.);
        }
        assert!((panel.light_dim(640.) - opacity).abs() < 0.055);
    }
    for (i, bottom) in [800., 569., 358., 146., 0.].into_iter().enumerate() {
        let panel = Drawer::new(
            640.,
            1. - CLOSE.sample(i as f32 * 1000. / (15. * CLOSE_MS)),
            1.,
        )
        .departing(640., 1.);
        assert!(
            (panel.bottom * 1.25 - bottom).abs() < 1.,
            "{} {bottom}",
            panel.bottom * 1.25
        );
        if i == 1 {
            assert!((panel.action(12).y * 1.25 - 52.).abs() < 4.);
        }
    }
    assert!((Drawer::rebound(67.) * 1.25 - 13.).abs() < 1.);
    assert_eq!(Drawer::rebound(300.), 0.);
}

#[test]
fn results_drop_behind_keys_and_start_returns_bottom_first() {
    let mut r = keyboard::Reveal::default();
    r.snap(true);
    r.update_search(false, 0., 0., false);
    let frame = 1000. / 15.;
    assert_eq!(r.field_lift(0.), keyboard::HEIGHT);
    assert!(r.field_lift(frame) < 0.01 && r.sample(frame)[0] > 0.95);
    assert!(r.result_highlight(2. * frame) > 0.99);
    assert!(r.result_highlight(3. * frame) < 0.01);
    let before = r.field_lift(frame / 2.);
    r.update_search(true, frame / 2., 0., false);
    assert_eq!(before, r.field_lift(frame / 2.));
    assert_eq!(r.field_lift(600.), keyboard::HEIGHT);
    let at = |i: f32, j: f32| finder::return_wave(i * 1000. / 15., (2. + j * 356. / 3.) / 566.);
    for i in 10..=12 {
        let first = 14. - i as f32;
        assert!(at(i as f32, first).alpha > 0.15);
        assert!(at(i as f32, first - 1.).alpha < 0.01);
    }
    assert!((at(13., 0.).scale - 0.838).abs() < 0.001);
    assert_eq!(at(21., 0.).alpha, 1.);
}

#[test]
fn press_inverts_immediately_and_keeps_final_hit_bounds() {
    let mut ui = Phone::new(BLUE);
    let r = rect(50., 50., 100., 48.);
    ui.press = Some(PressFeedback {
        bounds: r,
        down: true,
        compression: 1.,
    });
    ui.button(rect(0., 0., 48., 48.), "Other", 1);
    assert!(ui.press.is_some());
    ui.button(r, "Save", 1);
    assert!(ui.press.is_none());
    assert_eq!(ui.hit([50.1, 50.1]), Some(&1));
    assert!(ui.commands.iter().any(|d|matches!(d,bhoo::DrawCommand::PushTransform{origin,scale,..} if *origin==[100.,74.] && *scale==[0.98;2])));
    assert!(ui.commands.iter().any(|d|matches!(d,bhoo::DrawCommand::RoundedRect{bounds,color,..} if *bounds==r && *color==WHITE)));
    let screen = rect(0., 0., 360., 640.);
    assert_eq!(
        Phone::<u8>::flyout_bounds(screen, 1),
        rect(26., 268., 308., 104.)
    );
    assert_eq!(
        Phone::<u8>::flyout_bounds(screen, 3),
        rect(26., 216., 308., 208.)
    );
}
#[test]
fn resize_finishes_live_tile_only_during_motion() {
    let mut tile = motion::LiveTile::default();
    tile.sample(0., true);
    tile.finish_slide(7000.);
    assert_eq!(tile.sample(7000., true).wake_after, Some(1000.));
    tile.finish_slide(8100.);
    let frame = tile.sample(8100., true);
    assert_eq!(frame.slide, 1.);
    assert_eq!(frame.wake_after, Some(8000.));
}

#[test]
fn switches_reverse_independently_and_regrab_in_flight() {
    let mut tracks = motion::Switches::default();
    tracks.settle(0, true, 0., false);
    tracks.settle(1, false, 40., false);
    let at = tracks.position(0, true, 80.);
    assert!(at > 0.5 && at < 1.);
    let other = tracks.position(1, false, 80.);
    assert!(other > 0. && other < 1.);
    tracks.grab(0, true, 80.);
    tracks.tick(120., false);
    assert_eq!(tracks.position(0, true, 120.), at);
    assert!(tracks.position(1, false, 120.) < other);
    tracks.drag(-8., 24.);
    assert!((tracks.position(0, true, 135.) - (at - 1. / 3.)).abs() < 0.001);
    tracks.settle(0, false, 135., false);
    let at = tracks.position(0, false, 180.);
    tracks.settle(0, true, 180., false);
    assert_eq!(tracks.position(0, true, 180.), at);
    tracks.tick(181., true);
    assert!(!tracks.active(181.));
    assert_eq!(tracks.position(0, true, 181.), 1.);
    assert_eq!(tracks.position(1, false, 181.), 0.);
}

#[test]
fn task_cards_track_the_lumia_zoom_and_keep_hits_isolated() {
    let mut deck = tasks::Deck::default();
    deck.open(0., false);
    for (i, width) in [450., 390., 298., 256., 237., 231., 227., 225., 225.]
        .into_iter()
        .enumerate()
    {
        let card = deck.card(0, 640., i as f64 * 1000. / 15.);
        assert!((card.surface.width * 1.25 - width).abs() < 0.1);
    }
    let card = deck.card(0, 640., 600.);
    assert!((card.header.y * 1.25 - 160.).abs() < 0.1);
    assert!((card.surface.y * 1.25 - 196.).abs() < 0.1);
    assert!((deck.card(1, 640., 600.).surface.x - card.surface.x - 192.).abs() < 0.1);
    let mut u = Phone::new(BLUE);
    u.task_card(
        card,
        tasks::Preview {
            label: "Clock",
            icon: Symbol::None,
            light: true,
            commands: &[],
        },
        [1, 2],
    );
    assert_eq!(u.hit([180., 250.]), Some(&1));
    assert_eq!(u.hit([264., 140.]), Some(&2));
    assert_eq!(u.targets.len(), 2);
}
#[test]
fn task_removal_and_gap_are_independent_of_poll_rate() {
    let mut deck = tasks::Deck::default();
    deck.open(0., true);
    deck.pan(384., 3);
    deck.lift(2, 197.);
    deck.release(true, 1., 640., 30., false);
    assert_eq!(deck.tick(3, 120., false), None);
    assert_eq!(deck.tick(3, 800., false), Some(2));
    assert_eq!(deck.tick(2, 801., false), None);
    assert_eq!(deck.offset.value(801.), tasks::PITCH);
    assert!(!deck.active(801.));
    assert_eq!(tasks::home_wave(5. / 15., 1.).alpha, 0.);
    assert!(tasks::home_wave(6. / 15., 1.).alpha > 0.15);
    assert_eq!(tasks::home_wave(6. / 15., 0.).alpha, 0.);
}

#[test]
fn task_neighbors_fill_the_gap_after_a_pull_or_flick() {
    for (speed, first, edges) in [
        (1., 4, vec![10., 47., 197., 231., 240.]),
        (1.6, 1, vec![3., 28., 171., 225., 238., 240.]),
    ] {
        let mut deck = tasks::Deck::default();
        deck.open(0., true);
        deck.pan(tasks::PITCH, 2);
        deck.lift(1, 150.);
        deck.release(true, speed, 640., 0., false);
        for (i, expected) in edges.into_iter().enumerate() {
            let now = (i + first) as f64 * 1000. / 15.;
            deck.tick(2, now, false);
            let shift = (tasks::PITCH - deck.offset.value(now)) * 1.25;
            assert!(
                (shift - expected).abs() < 2.5,
                "speed {speed} frame {i} expected {expected} measured {shift}"
            );
        }
    }
}

#[test]
fn search_concentric_rings_and_split_view() {
    let frame = 1000. / 15.;
    let disk = finder::Pulse::at(26. * frame);
    assert!(disk.rim > 28. && disk.hole < 0.01);
    let hoop = finder::Pulse::at(42. * frame);
    assert!((hoop.outer - 73.6).abs() < 0.1 && hoop.hole > 54.);
    let mut pane = split_view::Pane::default();
    pane.set(true, 0., false);
    let edge = pane.frame(2. * frame as f64, 545.);
    assert!((edge.clip.width - 219.2).abs() < 0.1);
    pane.set(false, 2. * frame as f64, false);
    assert_eq!(edge.clip, pane.frame(2. * frame as f64, 545.).clip);
    assert_eq!(pane.frame(250., 545.).clip.width, 0.);
    pane.set(true, 250., true);
    assert_eq!(pane.frame(250., 545.).clip, rect(0., 0., 260., 545.));
    assert!(!pane.active(250.));
}

#[test]
fn pulse_exit_keeps_the_lower_rows_visible() {
    let ms = 1000. / 3.;
    assert_eq!(finder::pulse_exit(ms, 0.).alpha, 0.);
    assert_eq!(finder::pulse_exit(ms, 0.8).alpha, 1.);
    assert_eq!(finder::pulse_exit(finder::PULSE_EXIT_MS, 0.8).alpha, 0.);
}

#[test]
fn first_query_wipes_from_bottom_before_predictions() {
    for (f, height) in [
        (0., 348.),
        (3., 288.),
        (4., 241.),
        (5., 200.),
        (6., 32.),
        (7., 0.),
    ] {
        let q = finder::QueryFrame::at(f * 1000. / 15., 348.);
        assert!((q.prompt_height - height).abs() < 0.01);
        assert!(!q.results && !q.suggestions);
    }
    let q = finder::QueryFrame::at(800., 348.);
    assert!(q.results && !q.suggestions);
    assert!(finder::QueryFrame::at(finder::QueryFrame::DURATION, 348.).suggestions);
}

#[test]
fn focused_search_ring_keeps_breathing() {
    let frame = 1000. / 15.;
    let a = finder::Pulse::focused(40. * frame);
    let b = finder::Pulse::focused(120. * frame);
    let c = finder::Pulse::focused(155. * frame);
    assert!(a.outer > b.outer && a.rim < b.rim && a.hole < b.hole);
    assert!((a.outer - c.outer).abs() < 0.01 && (a.rim - c.rim).abs() < 0.01);
}

#[test]
fn start_edge_holds_then_settles_without_moving_the_texture() {
    use motion::*;
    for sign in [-1., 1.] {
        let limit = 312.8;
        let edge = if sign > 0. { limit } else { 0. };
        let mut k = Kinetic::default();
        k.down(0., 300.);
        assert_eq!(
            k.drag(40., 300. - sign * 100., edge + sign * 100., limit),
            edge
        );
        k.up(40., false);
        for (frame, px) in [11., 11., 5., 3., 1., 1., 1., 1., 0.]
            .into_iter()
            .enumerate()
        {
            let now = 40. + frame as f64 * 1000. / 30.;
            let value = k.advance(now, edge, limit);
            assert_eq!(value, edge);
            assert!((k.elastic * sign * 1.25 - px).abs() < 0.01);
            assert_eq!(wallpaper(value, limit, 140.), wallpaper(edge, limit, 140.));
        }
    }
}

#[test]
fn kinetic_edge_crossing_and_cutoff_do_not_depend_on_render_rate() {
    use motion::Kinetic;
    let run = |steps, limit, elapsed| {
        let mut k = Kinetic::default();
        k.down(0., 300.);
        let mut y = k.drag(20., 260., 40., limit);
        k.up(20., false);
        for i in 1..=steps {
            y = k.advance(20. + elapsed * i as f64 / steps as f64, y, limit);
        }
        (y, k.elastic)
    };
    for (limit, elapsed) in [(150., 150.), (150., 400.), (1000., 1500.)] {
        let expected = run(1, limit, elapsed);
        for steps in [4, 10, 20, 60, 120] {
            let got = run(steps, limit, elapsed);
            assert!((expected.0 - got.0).abs() < 0.01 && (expected.1 - got.1).abs() < 0.01);
        }
    }
}

#[test]
fn grab_rebounding_edge_without_a_jump() {
    let mut k = motion::Kinetic::default();
    k.down(0., 100.);
    k.drag(20., 180., -80., 300.);
    k.up(20., false);
    k.advance(90., 0., 300.);
    let held = k.elastic;
    assert!(held < 0.);
    k.down(90., 150.);
    assert_eq!(k.elastic, held);
    assert_eq!(k.drag(100., 150., 0., 300.), 0.);
    assert_eq!(k.elastic, held);
    assert!(k.drag(120., 120., 30., 300.) > 0.);
    assert_eq!(k.elastic, 0.);
}

#[test]
fn picture_and_tile_wave_have_independent_tracks() {
    use motion::*;
    let frame = 1000. / 15.;
    assert!((picture_entry(4. * frame) - 0.42).abs() < 0.001);
    assert_eq!(picture_return(4. * frame, 0.).alpha, 0.);
    let row = |i: f32| (1.8 + i * 118.4) / 566.;
    assert!((picture_return(4. * frame, row(4.)).alpha - 0.79).abs() < 0.001);
    assert!((picture_return(3. * frame, row(5.)).alpha - 0.43).abs() < 0.001);
    assert!((picture_return(5. * frame, row(2.)).alpha - 0.41).abs() < 0.001);
    assert!((picture_return(5. * frame, row(2.5)).alpha - 0.55).abs() < 0.001);
    assert!((picture_return(15. * frame, row(0.)).scale - 0.99).abs() < 0.001);
    assert_eq!(picture_return(15. * frame, row(4.)).scale, 1.);
    assert_eq!(picture_entry(12. * frame), 1.);
    assert_eq!(picture_return(PICTURE_RETURN_MS, 0.4).scale, 1.);
}

#[test]
fn full_picture_uses_two_stops() {
    use motion::*;
    for (from, dy, expected) in [
        (
            0.,
            -180.,
            [-50., -46., -28., -22., -12., -10., -4., -2., 0.],
        ),
        (312., 110., [26., 24., 16., 10., 8., 6., 4., 2., 0.]),
    ] {
        let mut k = Kinetic::default();
        k.down_on_start(0., 300., Background::FullScreen);
        let edge = k.drag(100., 300. - dy, from + dy, 312.);
        k.up(100., false);
        for (i, pixels) in expected.iter().enumerate() {
            let off = k.advance(100. + i as f64 * 1000. / 15., edge, 312.);
            assert_eq!(picture_travel(off, 312.), picture_travel(from, 312.));
            assert!((k.elastic * 1.25 - pixels).abs() < 0.01);
        }
        k.down(800., 300.);
        k.drag(850., 300. - dy, from + dy, 312.);
        assert_eq!(k.elastic.abs(), EDGE_TRAVEL);
    }
}

#[test]
fn live_folder_moves_previews_children_and_dividers_in_sequence() {
    let f = folder::Frame::at(2. / 16.);
    assert!((f.icon_drop(0) * 144. - 46.).abs() < 0.01);
    assert!((f.icon_drop(2) * 144. - 6.).abs() < 0.01);
    let g = folder::Frame::at(4. / 16.);
    assert!((g.child(0., 0).y + 56.).abs() < 0.001);
    assert!(g.child(0., 4).y + g.child(0., 4).height > 0.);
    assert!(g.divider(0.).is_none());
    assert!(g.lower_divider(0., 5).is_some());
    let last = folder::Frame::at(1.);
    assert_eq!(last.child(0., 0).y, 44.);
    assert_eq!(last.child(0., 1).y, 44.);
    assert!((last.divider(0.).unwrap() - 20.8).abs() < 0.01);
    assert!(last.child(0., 4).y > last.child(0., 2).y);
}

#[test]
fn folder_retargets_from_current_phase() {
    let mut d = folder::Disclosure::default();
    d.set(true, 0., false);
    let a = d.frame(400.);
    d.set(false, 400., false);
    assert_eq!(d.frame(400.).lift, a.lift);
    assert!(d.frame(450.).lift < a.lift);
    d.set(true, 450., true);
    assert_eq!(d.frame(450.).lift, 1.);
    assert!(!d.active(450.));
}

#[test]
fn variable_folder_sizes_fit_between_the_dividers() {
    let frame = folder::Frame::at(1.);
    for n in 2..=9 {
        let last = frame.child(0., n - 1);
        assert!(last.y + last.height < frame.lower_divider(0., n).unwrap());
        assert!(frame.lower_divider(0., n).unwrap() < frame.extent(n));
        assert!(folder::Frame::at(0.).child(0., n - 1).y + last.height <= 0.);
    }
    let small = rect(0., 0., 55., 55.);
    assert_eq!(
        folder::seam(small, [rect(120., 70., 55., 80.), rect(60., 0., 55., 110.)]),
        150.
    );
}

#[test]
fn folder_launch_lower_rows_outlast_parent() {
    let pose = |f: f32, y: f32| folder::launch(f * 1000. / 15., y / 800., false);
    assert!(pose(8., 185.).alpha < 0.01);
    assert!((pose(8., 334.).scale - 1.8).abs() < 0.01);
    assert!(pose(10., 533.).alpha > 0.3);
    assert_eq!(pose(12., 533.).alpha, 0.);
    assert!(folder::launch(600., 0., true).scale > 1.45);
    assert!((folder::splash_alpha(folder::SPLASH_MS) - 0.17).abs() < 0.01);
    assert_eq!(folder::splash_alpha(1200.), 1.);
}

#[test]
fn explorer_pane_stages_and_reversal() {
    let mut p = split_view::ExplorerPane::default();
    p.launch(100., false);
    let at =
        |p: &split_view::ExplorerPane, n: f64| p.frame(100. + n * 1000. / 15., 593.).clip.width;
    assert!((at(&p, 0.) - 228.8).abs() < 0.01);
    assert!((at(&p, 7.) - 260.8).abs() < 0.01);
    p.set(false, 1100., false);
    assert!((at(&p, 16.) - 36.8).abs() < 0.01);
    let before = at(&p, 17.);
    p.set(true, 100. + 17000. / 15., false);
    assert!((at(&p, 17.) - before).abs() < 0.01);
    assert!((at(&p, 26.) - 260.8).abs() < 0.01);
    p.set(false, 2000., true);
    assert_eq!(at(&p, 30.), 0.);
}

#[test]
fn explorer_grid_and_home_timing() {
    let mut p = split_view::ExplorerPane::default();
    p.launch(0., false);
    assert_eq!(p.frame(0., 593.).y, 16.);
    p.set(false, 610., true);
    p.set_over_grid(true, 1000., false, true);
    assert!((p.frame(1200., 593.).clip.width - 219.2).abs() < 0.1);
    assert!(p.active(1680.));
    assert_eq!(motion::explorer_exit(200.).alpha, 0.);
    assert_eq!(motion::explorer_return(530., 1.).alpha, 0.);
    assert!(motion::explorer_return(600., 1.).alpha > 0.7);
    assert_eq!(motion::explorer_return(600., 0.).alpha, 0.);
    assert_eq!(motion::explorer_return(1400., 0.).scale, 1.);
}

#[test]
fn floating_keyboard_field_waits_for_room_and_stays_below_until_docked() {
    let mut reveal = keyboard::Reveal::default();
    reveal.snap(true);
    let mut pos = keyboard::FieldPlacement::default();
    for (lift, expected) in [
        (0., 262.),
        (26., 262.),
        (53., 0.),
        (170., 0.),
        (12., 0.),
        (0., 262.),
    ] {
        pos.update(lift, 52.);
        assert_eq!(pos.offset(&reveal, 0.), expected);
    }
}

#[test]
fn one_handed_drop_reverses_from_presentation_position() {
    let mut view = reach::Viewport::default();
    view.set(true, 0., false);
    assert!((view.offset(200., 640.) - 300.8).abs() < 0.01);
    let current = view.offset(200., 640.);
    view.set(false, 200., false);
    assert_eq!(view.offset(200., 640.), current);
    assert!(view.offset(266., 640.) < 55.);
    view.set(true, 266., true);
    assert_eq!(view.offset(266., 800.), 400.);
    assert!(!view.active(266.));
    view.set(false, 300., false);
    assert_eq!(view.offset(900., 800.), 0.);
}
#[test]
fn lowered_shell_preserves_logical_coordinates_and_clips_targets() {
    let mut ui = Phone::new(BLUE);
    ui.target(rect(0., 260., 80., 90.), "Partial", 1);
    ui.target(rect(0., 365., 80., 90.), "Hidden", 2);
    let local = ui.lower_surface(360., 593., 320., 0);
    assert_eq!(local[0].bounds.y, 260.);
    assert_eq!(ui.hit([30., 80.]), Some(&0));
    assert_eq!(ui.hit([30., 589.]), Some(&1));
    assert_eq!(ui.hit([30., 601.]), None);
    assert_eq!(ui.targets.len(), 2);
    assert_eq!(ui.targets[1].bounds.height, 13.);
    let settled = reach::start_card(800., false, 640., 0.);
    assert_eq!(settled.surface, rect(94., 156., 180., 320.));
    assert_eq!(reach::resume_opacity(1000.), 0.);
}

#[test]
fn shell_picture_contrast_tracks_the_visible_pages() {
    use motion::ShellBackdrop;
    for light in [true, false] {
        let at = |x| ShellBackdrop::at(x, 360., light);
        assert_eq!(at(20.).wash().3, 0);
        assert_eq!(at(-400.).wash(), at(-360.).wash());
        assert_eq!(at(-180.).coverage, 0.5);
        assert!((at(-180.).wash().3 as i32 * 2 - at(-360.).wash().3 as i32).abs() <= 1);
        assert!(at(-60.).wash().3 < at(-300.).wash().3);
    }
}

#[test]
fn drag_strip_does_not_cut_a_tile_or_collapse_unrelated_holes() {
    let board = Grid {
        width: 356.,
        gap: 4.,
    };
    let spans = [Span::Square; 3];
    let cells = [[0, 0], [2, 4], [4, 4]];
    assert!(
        board
            .insert_strip(&spans, &cells, 0, [299., 298.])
            .is_none()
    );
    let (mut preview, offset) = board.insert_strip(&spans, &cells, 0, [299., 238.]).unwrap();
    assert_eq!(offset, 60.);
    assert_eq!(preview, [[4, 4], [2, 6], [4, 6]]);
    Grid::close_strip(&spans[1..], &mut preview[1..], 4, 2);
    assert_eq!(preview[1..], cells[1..]);
}

#[test]
fn unpin_fades_before_the_grid_moves() {
    let one = edit::unpin(1000. / 15.);
    assert!((one.scale - 0.73).abs() < 0.001 && (one.alpha - 0.62).abs() < 0.001);
    assert_eq!(edit::unpin(340.).alpha, 0.);
    assert_eq!(edit::close_progress(-1.), 0.);
    assert_eq!(edit::close_progress(0.5), 109. / 131.);
    assert_eq!(edit::close_progress(1.), 1.);
    let selected = edit::selection(200.);
    assert!((selected.expansion - 0.8).abs() < 0.001);
    assert!(selected.brightness > 0.98);
    assert_eq!(selected.handle.alpha, 1.);
    assert_eq!(edit::selection(400.).expansion, 1.);
}

#[test]
fn edit_light_and_spacing_retarget_from_visible_state() {
    let mut m = edit::EditMotion::default();
    assert!(!m.active(0.));
    m.set(true, 0., false);
    assert!((m.dim(1000. / 15.) - 0.58).abs() < 0.001);
    assert!(m.dim(200.) > m.value(200.));
    assert!(m.drift(1700.) > 0.99);
    m.set(false, 1800., false);
    assert_eq!(m.drift(1800.), 0.);
    for (i, left) in [37., 31., 23., 20., 16., 14., 12., 11., 10.]
        .into_iter()
        .enumerate()
    {
        let t = 1800. + i as f64 * 1000. / 15.;
        let r = edit::tile_bounds(rect(10., 285., 143., 143.), [230., 356.], m.value(t), false);
        assert!((r.x - left).abs() < 1.);
    }
    assert!(m.dim(2000.) < m.value(2000.));
    let before = (m.dim(2000.), m.value(2000.));
    m.set(true, 2000., false);
    assert_eq!((m.dim(2000.), m.value(2000.)), before);
    m.set(false, 2010., true);
    assert!(!m.active(2010.));
    assert_eq!((m.dim(2010.), m.value(2010.)), (0., 0.));
}

#[test]
fn keyboard_legends_leave_slide_targets_unchanged() {
    use keyboard::Key::*;
    let pane = rect(0., 331., 360., keyboard::HEIGHT);
    let mut k = keyboard::Keyboard::default();
    k.upper = true;
    for (x, y, c) in [(216., 510., 'B'), (180., 452., 'G'), (198., 400., 'Y')] {
        let mut ui = Phone::new(BLUE);
        ui.keyboard(pane, &k, Some(Char(c)), &[], |key| key);
        assert_eq!(ui.hit([x, y]), Some(&Char(c)));
        assert_eq!(ui.hit([349., 510.]), Some(&Delete));
        assert_eq!(ui.hit([349., 565.]), Some(&Enter));
        assert_eq!(ui.hit([32., 510.]), Some(&Shift));
        assert_eq!(ui.hit([75., 565.]), Some(&Faces));
        let b = ui
            .targets
            .iter()
            .find(|t| t.action == Char(c))
            .unwrap()
            .bounds;
        let popup = keyboard::preview_bounds(pane, b);
        let mut captions = ui.commands.iter().filter_map(|d| match d {
            bhoo::DrawCommand::Text { bounds, text, .. } if text.as_ref() == c.to_string() => {
                Some(bounds)
            }
            _ => None,
        });
        let label = captions.next().unwrap();
        assert!(label.y > b.y && label.y < b.y + 4.);
        assert!((captions.next().unwrap().y - popup.y - 5.6).abs() < 0.01);
    }
}

#[test]
fn language_fades_reverses_and_survives_focus() {
    let mut k = keyboard::Keyboard::default();
    let l = &mut k.language;
    assert_eq!(l.caption(), "ENG (US)");
    l.begin(0., false);
    assert!(l.alpha(130.) < 0.6);
    let partial = l.alpha(130.);
    l.finish(false, 130., false);
    assert_eq!(l.alpha(130.), partial);
    assert!(!l.british());
    l.begin(700., false);
    assert_eq!(l.alpha(1100.), 0.);
    l.finish(true, 1200., false);
    assert_eq!(l.caption(), "ENG (GB)");
    assert!(l.active(1300.));
    assert_eq!(l.alpha(1700.), 1.);
    k.reset_input(true);
    assert!(k.language.british());
    k.language.begin(2000., true);
    k.language.finish(true, 2000., true);
    assert_eq!(k.language.alpha(2000.), 1.);
    assert!(!k.language.british());
}

#[test]
fn caret_geometry_and_unicode_word_ranges() {
    let text = "Résumé, don’t stop.";
    for pos in [0, 2, 4, 8] {
        assert_eq!(&text[keyboard::word_range(text, pos)], "Résumé");
    }
    assert_eq!(&text[keyboard::word_range(text, 13)], "don’t");
    assert!(keyboard::sentence_start("End.  "));
    assert!(!keyboard::sentence_start("End."));
    assert!(keyboard::sentence_start("Hello\n"));
    let b = rect(46., 280., 260., 52.);
    assert_eq!(
        keyboard::insertion_bar(b, 280., 520.),
        rect(185.4, 296., 1.2, 20.)
    );
}

#[test]
fn caret_waits_for_cursor_steps_to_finish() {
    assert!(keyboard::caret_visible(1000.));
    assert!(!keyboard::caret_visible(1067.));
    assert!(keyboard::caret_visible(1467.));
    assert!(keyboard::prediction_delay(false) < 2000. / 15.);
    assert!(keyboard::prediction_delay(true) > 2000. / 15.);
}

#[test]
fn phone_zoom_tracks_release_relative_projection() {
    use motion::*;
    for (frame, x, y, peak) in [
        (61., 68., 326., 39.),
        (65., 28., 306., 171.),
        (68., 17., 301., 245.),
        (72., 10., 298., 255.),
        (75., 6., 296., 255.),
        (78., 5., 296., 255.),
    ] {
        let p = phone_entry((frame - 38.) * 1000. / 60.);
        let left = 225. + p.x * 1.25 - 220. * p.scale;
        let top = 387.5 + p.y * 1.25 - 91.5 * p.scale;
        assert!(
            (left - x).abs() < 1. && (top - y).abs() < 1. && (p.alpha * 255. - peak).abs() < 1.
        );
    }
    assert_eq!(phone_entry(360.).alpha, 0.);
    assert!(phone_entry(680.).scale < 1.);
    assert_eq!(phone_entry(PHONE_ENTRY_MS).scale, 1.);
    assert!((phone_exit(1000. / 30.).scale * 80. - 126.).abs() < 0.1);
    assert_eq!(phone_exit(67.).alpha, 0.);
}

#[test]
fn list_apps_zoom_on_separate_timelines() {
    use motion::ListLaunch::*;
    for (app, frame, margin, peak) in [
        (Settings, 27., 28., 96.),
        (Settings, 28., 15., 208.),
        (Settings, 31., 7., 255.),
        (Alarms, 13., 55., 73.),
        (Alarms, 14., 23.4, 197.),
        (Alarms, 16., 14.4, 255.),
    ] {
        let p = app.pose(frame * 1000. / 30.);
        assert!((225. + 1.25 * p.x - 220. * p.scale - margin).abs() < 0.01);
        assert!((p.alpha * 255. - peak).abs() < 0.01);
    }
    assert_eq!(Settings.pose(860.).alpha, 0.);
    assert_eq!(Alarms.pose(400.).alpha, 0.);
    for (frame, lit, caret) in [
        (53, false, false),
        (54, true, true),
        (100, true, true),
        (102, true, false),
        (117, true, true),
    ] {
        let (a, b, wake) = motion::settings_prompt((frame - 18) as f64 * 1000. / 30.);
        assert_eq!((a, b), (lit, caret));
        assert!(wake > 0.);
    }
}

#[test]
fn settings_prompt_handles_accumulated_frame_time() {
    let start = 1800000000000_f64;
    let mut now = start;
    for frame in 19..=116 {
        now += 1000. / 30.;
        let (lit, caret, _) = motion::settings_prompt(now - start);
        assert_eq!(lit, frame >= 54);
        assert_eq!(caret, (54..101).contains(&frame) || frame >= 116);
    }
}

#[test]
fn list_departure_preserves_the_tapped_row_and_search_tail() {
    let alarm = motion::ListExit::new(500. / 3., 150. / 800.);
    assert!((alarm.row(0.4, false).alpha - 0.13).abs() < 0.01);
    assert!((alarm.row(0.1875, true).scale - 1.096).abs() < 0.001);
    let settings = motion::ListExit::new(800. / 3., 535. / 800.);
    assert_eq!(settings.row(0.9, false).alpha, 0.);
    assert!((settings.row(535. / 800., true).alpha - 0.98).abs() < 0.001);
    assert!((settings.search().alpha - 0.24).abs() < 0.001);
    for selection in [0., 0.5, 1.] {
        let done = motion::ListExit::new(370., selection);
        assert_eq!(done.search().alpha, 0.);
        assert_eq!(done.row(selection, true).alpha, 0.);
    }
}

#[test]
fn shift_release_echo_is_separate_from_the_live_key() {
    use keyboard::{Key::*, Keyboard};
    let mut keys = Keyboard::default();
    keys.reset_input(true);
    keys.mode(Char('Y'), 500.);
    keys.release_letter(Char('Y'), 500.);
    assert!(!keys.upper);
    assert_eq!(keys.release_frame(500.), Some(('Y', 0)));
    assert_eq!(keys.release_frame(500. + 1000. / 15.), Some(('Y', 1)));
    assert_eq!(keys.release_frame(500. + 2000. / 15.), None);
    keys.mode(Char('a'), 540.);
    assert_eq!(keys.release_frame(540.), None);
}

#[test]
fn foreground_tile_preserves_handset_position_during_start_exit() {
    for (frame, top) in [(38, 54.), (41, 53.), (44, 43.), (45, 33.), (46, 2.)] {
        let p = motion::tile_wave((frame - 38) as f32 * 1000. / 60., 2. / 566., false, true);
        assert!((400. - 346. * p.scale - top).abs() < 1.);
        assert!(p.alpha > 0.999);
    }
    assert_eq!(motion::tile_wave(170., 2. / 566., false, true).alpha, 0.);
}

#[test]
fn start_texture_stays_registered_through_nested_press_and_wave() {
    use motion::Pose;
    let screen = rect(0., 0., 360., 640.);
    let tile = rect(8., 29., 55., 55.);
    let ice = rect(0., -72., 360., 704.);
    let press = Pose::zoom(0.98, 1.);
    for scale in [0.78, 1., 1.4] {
        let wave = Pose {
            x: 3.,
            y: -2.,
            ..Pose::zoom(scale, 0.5)
        };
        let local = press.anchored(tile, wave.anchored(screen, ice));
        let x = 180. + 3. + scale * (35.5 + 0.98 * (local.x - 35.5) - 180.);
        let y = 320. - 2. + scale * (56.5 + 0.98 * (local.y - 56.5) - 320.);
        assert!((x - ice.x).abs() < 0.001 && (y - ice.y).abs() < 0.001);
        assert!((local.height * 0.98 * scale - ice.height).abs() < 0.001);
    }
}

#[test]
fn start_exit_resolves_small_tiles_between_medium_rows() {
    for (frame, depth, scale, opacity) in [
        (41, 0.5, 1.055, 1.),
        (44, 0.5, 1.140, 1.),
        (45, 0.5, 1.208, 1.),
        (46, 0.5, 1.390, 0.90),
        (48, 0.5, 1.526, 0.66),
        (48, 2.5, 1.130, 1.),
        (49, 2.5, 1.260, 1.),
        (50, 2.5, 1.355, 0.89),
        (52, 2.5, 1.620, 0.38),
    ] {
        let age = (frame - 38) as f32 * 1000. / 60.;
        let pose = motion::tile_wave(age, (2. + depth * 356. / 3.) / 566., false, false);
        assert!((pose.scale - scale).abs() < 0.001);
        assert!((pose.alpha - opacity).abs() < 0.001);
    }
}

#[test]
fn return_reveals_one_row_below_the_normal_clip() {
    let logical_edge = 29. + 5. * 356. / 3.;
    // Ten snapped half pitches, preserving the handset center at the top.
    let edge = 29. + (356. - 6. * 59.2) / 12. + 10. * 59.2;
    for (frame, top, opacity) in [(61, 715., 0.23), (62, 736., 0.51)] {
        let age = (frame - 47) as f32 * 1000. / 60.;
        let pose = motion::tile_wave(age, (logical_edge - 27.) / 566., true, false);
        let y = 400. + (edge * 1.25 - 400.) * pose.scale;
        assert!((y - top).abs() < 0.75);
        assert!((pose.alpha - opacity).abs() < 0.001);
    }
}

#[test]
fn return_settles_the_handset_after_the_bottom_row() {
    for (frame, remaining) in [
        (87, 1.198),
        (89, 0.941),
        (90, 0.712),
        (92, 0.390),
        (94, 0.171),
        (96, 0.110),
        (98, 0.092),
        (100, 0.),
    ] {
        let age = (frame - 47) as f32 * 1000. / 60.;
        let top = motion::tile_wave(age, 2. / 566., true, false);
        assert!(((1. - top.scale) * 329. - remaining).abs() < 0.04);
        let bottom = motion::tile_wave(age, 0.9, true, false);
        assert!((bottom.scale - 1.).abs() < 0.00001);
    }
    assert_eq!(tasks::home_wave(1., 0.).scale, 1.);
}

#[test]
fn semantic_zoom_reverses_at_the_visible_pose_and_keeps_the_pivot() {
    let v = rect(0., 27., 360., 566.);
    let mut zoom = groups::Zoom::default();
    zoom.set(true, [30., 105.], 0., false);
    let mid = zoom.frame(true, 80., v);
    assert!(mid.detail.alpha < 1. && mid.directory.alpha > 0.);
    zoom.set(false, [280., 450.], 80., false);
    let reversed = zoom.frame(false, 80., v);
    assert_eq!(mid.pivot, reversed.pivot);
    assert_eq!(mid.detail.scale, reversed.detail.scale);
    assert_eq!(mid.directory.alpha, reversed.directory.alpha);
    assert_eq!(zoom.frame(false, 350., v).detail.alpha, 1.);
    zoom.set(true, [80., 230.], 360., true);
    assert_eq!(zoom.frame(true, 360., v).directory.alpha, 1.);
    assert!(!zoom.active(360.));
}

#[test]
fn phone_alphabet_has_four_columns_and_only_populated_targets() {
    let index = groups::Index::sorted(['A', 'C', 'W']);
    let mut u = Phone::new(BLUE);
    let v = rect(0., 27., 360., 566.);
    u.alphabet(v, &index, false, |c| (c, motion::Pose::default()));
    assert_eq!(u.targets.len(), 3);
    assert_eq!(u.targets[0].bounds, groups::cell(v, 1));
    assert_eq!(u.targets[1].bounds, groups::cell(v, 3));
    assert_eq!(groups::cell(v, 4).x, groups::cell(v, 0).x);
    let last = groups::cell(v, 27);
    assert!(last.y + last.height < 593.);
    assert_eq!(u.hit([last.x + 4., last.y + 4.]), None);
}

#[test]
fn phone_context_menu_reveals_from_the_invoking_edge() {
    let v = rect(0., 27., 360., 566.);
    let top = menu::Layout::anchored(v, rect(8., 120., 344., 44.), 3);
    assert!(!top.above);
    assert_eq!(top.bounds, rect(16., 164., 240., 144.));
    assert_eq!(top.reveal(0.5), rect(16., 164., 240., 72.));
    let bottom = menu::Layout::anchored(v, rect(312., 522., 44., 44.), 3);
    assert!(bottom.above);
    assert_eq!(bottom.bounds, rect(104., 378., 240., 144.));
    assert_eq!(bottom.reveal(0.5), rect(104., 450., 240., 72.));
    assert_eq!(bottom.reveal(1.), bottom.bounds);
}

#[test]
fn cursor_trail_outlasts_the_pad_and_respects_reduced_motion() {
    use keyboard::{Key, Keyboard};
    let mut keys = Keyboard::default();
    keys.direction = Some(Key::Right);
    keys.update_pad(true, 0., false);
    keys.update_pad(false, 700., false);
    keys.update_pad(false, 800., false);
    assert_eq!(keys.cursor.value(800.), 0.);
    assert!(keys.pad_active());
    keys.update_pad(false, 1301., false);
    assert!(!keys.pad_active());
    keys.direction = Some(Key::Left);
    keys.update_pad(true, 1400., false);
    keys.update_pad(false, 2100., false);
    assert!(keys.pad_active());
    keys.update_pad(false, 2120., true);
    assert!(!keys.pad_active());
}

#[test]
fn hit_projection_inverts_wallpaper_registration() {
    let frame = rect(4., 27., 356., 566.);
    let bounds = rect(32., 123., 90., 87.);
    let pose = motion::Pose {
        x: 12.,
        y: -7.,
        scale: 1.42,
        alpha: 0.65,
    };
    let projected = pose.hit_bounds(frame, bounds);
    let restored = pose.anchored(frame, projected);
    assert!((restored.x - bounds.x).abs() < 0.001 && (restored.y - bounds.y).abs() < 0.001);
    assert!(
        (restored.width - bounds.width).abs() < 0.001
            && (restored.height - bounds.height).abs() < 0.001
    );
    assert_eq!(motion::Pose::fade(0.).hit_bounds(frame, bounds).width, 0.);
}

#[test]
fn app_rows_release_by_depth_without_pan_or_overshoot() {
    let high = 150. / 800.;
    let low = 535. / 800.;
    let phase = |tick: f32, row| motion::ListExit::new(tick * 1000. / 30., row).press_remaining();
    assert_eq!(phase(0., low), 0.665);
    assert_eq!(phase(6., low), 0.665);
    assert_eq!(phase(7., low), 0.);
    assert_eq!(phase(2., high), 1.);
    assert!((phase(2.5, high) - 0.5).abs() < 0.001);
    assert!((phase(0., (high + low) * 0.5) - 0.8325).abs() < 0.001);
    assert_eq!(phase(3., high), 0.);
    let row = rect(8., 120., 344., groups::PITCH);
    let bounds = groups::row_press(1.).hit_bounds(row, row);
    assert!((bounds.x - row.x - 1.72).abs() < 0.001);
    assert_eq!(groups::row_press(0.).scale, 1.);
}

#[test]
fn clock_indicator_tracks_the_fractional_tab_and_stops_at_edges() {
    assert_eq!(clock::indicator(-1.), clock::indicator(0.));
    assert_eq!(clock::indicator(4.), clock::indicator(3.));
    let marker = clock::indicator(1.5);
    assert!((marker.x - 152.).abs() < 0.001);
    assert_eq!(marker.y * 1.25, 110.5);
    assert_eq!(marker.width * 1.25, 81.);
}

#[test]
fn settings_caret_settles_then_follows_recorded_blink_edges() {
    let field = rect(17., 82., 334., 30.);
    let mut previous = 2.;
    for f in 54..=64 {
        let age = (f - 18) as f64 * 1000. / 30.;
        let bar = motion::settings_caret(field, age);
        assert!(bar.width <= previous && bar.width >= 0.8);
        assert_eq!(bar.x, 28.);
        previous = bar.width;
    }
    assert!(previous < 0.85);
    for f in 54..180 {
        let age = (f - 18) as f64 * 1000. / 30.;
        let (lit, on, delay) = motion::settings_prompt(age);
        assert!(lit && delay > 0.);
        assert_eq!(on, matches!(f,54..=100 | 116..=130 | 145..=160 | 176..=179));
    }
}

#[test]
fn caret_wake_hits_exact_edges_even_after_skipped_frames() {
    for (age, lit, wake) in [
        (0., true, 1050.),
        (1049., true, 1.),
        (1050., false, 400.),
        (1450., true, 600.),
        (3449., false, 1.),
    ] {
        assert_eq!(keyboard::caret_phase(age), (lit, wake));
        assert_ne!(keyboard::caret_visible(age + wake), lit);
    }
}

#[test]
fn search_status_staggers_and_overshoots() {
    let tick = 1000. / 15.;
    let check = |p: StatusOffsets, expected: [f32; 3]| {
        for (actual, px) in [p.sim, p.battery, p.time].into_iter().zip(expected) {
            assert!((actual - 0.8 * px).abs() < 0.01);
        }
    };
    check(finder::status_exit(13. * tick, false), [0., -5., -16.]);
    check(finder::status_exit(13. * tick, true), [0., -4., -12.]);
    assert!(finder::status_return(tick).is_none());
    for (frame, px) in [
        (2., [2., -24., -24.]),
        (10., [0., 8., -3.]),
        (11., [0., 1., 4.]),
        (13., [0.; 3]),
    ] {
        check(finder::status_return(frame * tick).unwrap(), px);
    }
}
#[test]
fn search_commands_follow_the_visible_icons() {
    let tick = 1000. / 15.;
    let mut ui = Phone::new(BLUE);
    for frame in [13., 14., 20.] {
        let pose = finder::command_pose(frame * tick, true);
        ui.finder_commands(360., pose, BLUE, 1, 2);
        if frame == 13. {
            assert!(ui.targets.is_empty());
            continue;
        }
        let dy = if frame == 14. { 20.8 } else { 0. };
        assert!((pose.y - dy).abs() < 0.01);
        for t in ui.targets.drain(..) {
            assert!((t.bounds.y - 8. - dy).abs() < 0.01);
        }
    }
}

#[test]
fn feedback_precedes_query_results() {
    for (f, alpha, y) in [
        (5., 0., 29.6),
        (6., 1., 27.2),
        (7., 1., 1.6),
        (8., 1., 0.8),
        (9., 1., 0.),
    ] {
        let q = finder::QueryFrame::at(f * 1000. / 15., 278.);
        assert!(!q.results);
        assert!((q.feedback.alpha - alpha).abs() < 0.001);
        assert!((q.feedback.y - y).abs() < 0.001);
    }
}

#[test]
fn people_mosaic_preserves_visible_time_and_repeats() {
    let mut clock = people::Mosaic::default();
    let tick = 1000. / 15.;
    let start = clock.sample(0., true);
    assert!((start.wake_after.unwrap() - 14. * tick).abs() < 0.01);
    let mid = clock.sample(27. * tick, true);
    assert!(mid.moving && (mid.travel * 144. - 63.25).abs() < 0.01);
    clock.pause(27. * tick);
    let resumed = clock.sample(1027. * tick, true);
    assert!((resumed.travel - mid.travel).abs() < 0.001);
    let end = clock.sample(1079.5 * tick, true);
    assert!(!end.moving && end.travel == 1.);
    assert!((end.wake_after.unwrap() - 190.5 * tick).abs() < 0.01);
    let held = clock.sample(1107. * tick, true);
    assert!(!held.moving && held.travel == 1. && held.drop == 0.);
    let down = clock.sample(1285. * tick, true);
    assert!(down.moving && down.travel == 1.);
    assert!((down.drop * 59.5 - 29.5).abs() < 0.01);
    let done = clock.sample(1336. * tick, true);
    assert_eq!(done.drop, 1.);
    assert!(!done.moving);
    assert_eq!(clock.sample(1526. * tick, true).drop, 1.);
    assert_eq!(clock.sample(1592. * tick, true).drop, 0.);
    let repeat = clock.sample(1795. * tick, true);
    assert!((repeat.travel - mid.travel).abs() < 0.001 && repeat.repeated);
}

#[test]
fn people_handoff_and_row_stagger() {
    let f = 1000. / 15.;
    let weather = (356. / 3. + 2.) / 566.;
    assert!((people::departure(4. * f, weather, false).scale - 1.21).abs() < 0.001);
    assert!((people::departure(4. * f, weather, true).scale - 1.032).abs() < 0.001);
    assert!(people::departure(8. * f, weather, true).alpha < 0.001);
    assert_eq!(people::entrance(9. * f).alpha, 0.);
    let entry = people::entrance(11. * f);
    assert!((entry.scale - 0.914).abs() < 0.001 && (entry.alpha - 0.21).abs() < 0.001);
    let mid = people::entrance(11.5 * f);
    assert!(mid.y < entry.y && mid.y > people::entrance(12. * f).y);
    assert!(people::exit(2. * f).scale > 1.6);
    assert!(people::return_wave(7. * f, 0.9).alpha > 0.15);
    assert_eq!(people::return_wave(7. * f, 0.).alpha, 0.);
    assert_eq!(people::return_wave(22. * f, 0.).scale, 1.);
}
#[test]
fn people_overflow_retargets_without_jumping() {
    let mut menu = people::Overflow::default();
    menu.set(true, 0., false);
    let t = 2000. / 15.;
    let [bar, total] = menu.heights(t);
    assert!((bar - 55.2).abs() < 0.01 && (total - 96.8).abs() < 0.01);
    menu.set(false, t, false);
    assert_eq!(menu.heights(t), [bar, total]);
    assert_eq!(menu.heights(t + 160.), [48.; 2]);
    menu.set(true, t + 160., true);
    assert!(!menu.active(t + 160.));
    assert!((menu.heights(t + 160.)[1] - 119.2).abs() < 0.01);
}

#[test]
fn people_pressed_heading_clears_before_the_groups_body_rises() {
    use people::PivotFrame;
    let tick = 1000. / 15.;
    let blank = PivotFrame::at(1, 2, 0., 0.);
    assert_eq!((blank.tab, blank.body.alpha), (1, 0.));
    let first = PivotFrame::at(1, 2, 0., 2. * tick);
    assert_eq!(first.tab, 2);
    assert!((first.body.y - 14.4).abs() < 0.01 && (first.body.x - 16.).abs() < 0.01);
    let warm = PivotFrame::at(1, 2, -200., 7. * tick);
    assert_eq!(warm.body.y, 0.);
    assert!(warm.body.alpha > first.body.alpha);
    let end = PivotFrame::at(1, 2, -200., 25. * tick);
    assert!(end.finished && end.body.x == 0. && end.body.alpha == 1.);
}
#[test]
fn people_pan_keeps_the_old_heading_until_handoff() {
    use people::PivotFrame;
    let tick = 1000. / 15.;
    let release = PivotFrame::at(2, 0, -184., 0.);
    assert_eq!((release.tab, release.body.x), (2, -184.));
    assert_eq!(PivotFrame::at(2, 0, -184., 4. * tick).tab, 2);
    let handoff = PivotFrame::at(2, 0, -184., 5. * tick);
    assert_eq!(handoff.tab, 0);
    assert_eq!(handoff.body.alpha, 0.);
    assert!(PivotFrame::at(0, 2, 133., 6. * tick).body.x < 0.);
    let cancel = PivotFrame::at(2, 2, -20., motion::SETTLE);
    assert!(cancel.finished && cancel.body.x.abs() < 0.01);
}

#[test]
fn picture_handoff_separates_clouds_from_the_two_small_rows() {
    use drawer::picture_launch::*;
    let at = |frame: f32, pitch: f32| tile(frame * 1000. / 15., (2. + pitch * 356. / 3.) / 566.);
    assert_eq!(at(3., 1.).scale, 1.);
    assert!((at(4., 1.).scale - 1.09).abs() < 0.001);
    assert_eq!(wallpaper(4000. / 15.), 1.);
    assert!(at(7., 1.).alpha < at(7., 2.).alpha);
    assert!((wallpaper(8000. / 15.) - 0.22).abs() < 0.001);
    assert!(at(8., 2.).alpha < at(8., 2.5).alpha);
    assert_eq!(wallpaper(600.), 0.);
    assert!(at(9., 3.).alpha > 0.);
    assert_eq!(at(10., 3.).alpha, 0.);
}

#[test]
fn browser_keeps_selected_tile_and_wall_on_distinct_clocks() {
    let ms = 10000. / 15.;
    let selected = browser::departure(ms, 0.42, true);
    let sibling = browser::departure(ms, 0.42, false);
    assert!(selected.scale > 1.3 && selected.alpha > 0.8);
    assert!(sibling.alpha < 0.01);
    assert_eq!(browser::mark(browser::SPLASH_MS), 0.);
    assert_eq!(browser::mark(browser::SPLASH_MS + 140.), 1.);
    assert!((browser::progress(1000.) * 450. - 82.).abs() < 0.01);
    assert_eq!(browser::return_wave(800., 0.).alpha, 0.);
    assert!(browser::return_wave(900., 0.85).alpha > browser::return_wave(900., 0.).alpha);
    assert_eq!(browser::return_wave(browser::RETURN_MS, 0.4).scale, 1.);
}

#[test]
fn edit_drift_follows_the_unselected_grid() {
    // At 231 and 235.67 seconds the People square moves right while the first
    // small tile moves left. Neither shares the faster middle-strip clock.
    let at = |i, frame: f32| edit::tile_drift(i, (frame - 10.) / 15.);
    let p = at(6, 150.);
    assert!((p[0] + 4.).abs() < 0.01 && (p[1] + 3.2).abs() < 0.01);
    assert!(at(6, 220.)[0] > 2. && at(0, 220.)[0] < 0.);
    for i in 0..8 {
        for tick in 0..1500 {
            assert!(at(i, tick as f32).iter().all(|v| v.abs() <= 5.61))
        }
    }
}

#[test]
fn carrying_tile_waits_pans_slows_and_rearms() {
    let mut pan = edit::EdgePan::default();
    let mut sample = |tick: f64, top: f32| {
        pan.advance(
            tick * 1000. / 15.,
            top + 57.,
            rect(80., top, 114., 114.),
            rect(0., 27., 360., 566.),
        )
    };
    assert_eq!(sample(0., 448.), 0.);
    assert_eq!(sample(12., 448.), 0.);
    assert!((sample(16., 448.) - 32.).abs() < 0.01);
    assert!((sample(19., 408.) - 32.).abs() < 0.01);
    assert!((sample(22., 350.) - 44. / 3.).abs() < 0.01);
    assert_eq!(sample(25., 448.), 0.);
    assert_eq!(sample(30., 448.), 0.);
    assert_eq!(sample(31., 40.), 0.);
    assert_eq!(sample(40., 40.), 0.);
    assert!((sample(47., 40.) + 32.).abs() < 0.01);
}

#[test]
fn picture_tiles_split_only_the_dimmed_face_and_preserve_wallpaper_registration() {
    use bhoo::{DrawCommand as D, Image};
    let frame = rect(35., 160., 96., 96.);
    let wall = rect(0., -50., 360., 675.);
    for (split, alpha, expected) in [(true, 0.61, 2), (false, 0.61, 1), (true, 1., 1)] {
        let mut ui = Phone::<()>::new(BLUE);
        let pose = motion::Pose::zoom(0.85, alpha);
        ui.begin_picture_tile(
            frame,
            pose,
            wall,
            Image::rgba(1, 1, vec![255; 4]).unwrap(),
            split,
        );
        ui.fill(frame, WHITE);
        ui.end_pose();
        assert_eq!(
            ui.commands
                .iter()
                .filter(|d| matches!(d,D::PushLayer{alpha:a,..} if *a==alpha))
                .count(),
            expected
        );
        assert_eq!(
            ui.commands
                .iter()
                .filter(|d| matches!(d, D::PopLayer))
                .count(),
            expected
        );
        assert!(
            ui.commands
                .iter()
                .any(|d| matches!(d,D::Image{bounds,..} if *bounds==pose.anchored(frame,wall)))
        );
    }
}

#[test]
fn coast_rebounds_keep_the_texture_at_the_stop() {
    use motion::*;
    for (edge, sign, path) in [
        (0., -1., &[26., 23., 16., 9., 8., 6., 4., 2., 0.][..]),
        (
            432.,
            1.,
            &[41., 34., 29., 25., 17., 12., 9., 6., 5., 3., 1., 1., 0.][..],
        ),
        (0., -1., &[43., 40., 28., 20., 11., 8., 6., 2., 0.][..]),
    ] {
        let mut k = Kinetic::default();
        k.down_on_coast(0., 300.);
        let travel = 4. * sign * path[0] / 1.25;
        let offset = k.drag(100., 300. - travel, edge + travel, 432.);
        k.up(100., false);
        for (i, pixels) in path.iter().enumerate() {
            let now = 100. + i as f64 * 1000. / 15.;
            assert_eq!(k.advance(now, offset, 432.), edge);
            assert!((k.elastic * 1.25 - sign * pixels).abs() < 0.01);
            assert_eq!(
                coast_offset(offset, 432., false, None),
                if edge == 0. { 0. } else { 128. }
            );
        }
        assert!(!k.active(1000.));
    }
}

#[test]
fn coast_regrab_samples_motion_even_without_an_intermediate_render() {
    let mut k = motion::Kinetic::default();
    k.down_on_coast(0., 580.);
    k.drag(100., 10., 600., 432.);
    k.up(100., false);
    k.down_on_coast(500., 60.);
    assert!((k.elastic * 1.25 - 9.).abs() < 0.01);
    k.up(500., false);
    k.down_on_coast(1300., 60.);
    assert_eq!(k.elastic, 0.);
    assert_eq!(k.drag(1320., 90., 402., 432.), 402.);
}

#[test]
fn photo_viewer_holds_black_and_returns_the_list() {
    let mut viewer = preview::Transition::default();
    let tick = 1000. / 15.;
    viewer.open(0., false);
    let at = |n: f64| viewer.frame(n * tick).unwrap();
    assert_eq!(at(1.).list.scale, 1.43);
    assert_eq!(at(3.).list.alpha, 0.);
    assert_eq!(at(5.).black.alpha, 0.);
    assert_eq!(at(6.).black.alpha, 0.52);
    assert!(!at(9.).picture);
    assert!(at(10.).picture);
    assert!(!viewer.active(1000.));
    viewer.close(1000., false);
    let back = |n: f64| viewer.frame(1000. + n * tick).unwrap();
    assert!(!back(0.).picture);
    assert_eq!(back(2.).black.alpha, 1.);
    assert_eq!(back(3.).black.alpha, 0.55);
    assert_eq!(back(4.).list.alpha, 0.);
    assert_eq!(back(6.).list.scale, 1.41);
    assert!(!viewer.active(1900.));
}

#[test]
fn photo_viewer_early_reversal_and_reduced_motion() {
    let mut viewer = preview::Transition::default();
    viewer.open(0., false);
    let half = viewer.frame(200.).unwrap();
    let before = viewer.frame(400.).unwrap();
    viewer.close(400., false);
    assert_eq!(viewer.frame(400.).unwrap().black.scale, before.black.scale);
    assert_eq!(viewer.frame(600.).unwrap().list.scale, half.list.scale);
    assert!(viewer.frame(800.).is_none());
    viewer.open(800., true);
    assert!(viewer.frame(800.).unwrap().picture);
    viewer.close(800., true);
    assert!(viewer.frame(800.).is_none());
}

#[test]
fn photo_status_clock_leads_battery_while_sim_stays_in_place() {
    let at = |i: f32| preview::Frame::opening(i * 1000. / 15.).status.unwrap();
    assert_eq!(at(6.), StatusOffsets::default());
    assert!(at(9.).time < at(9.).battery);
    assert_eq!(at(10.).sim, 0.);
    assert_eq!(at(10.).time, -16.);
    assert!(preview::Frame::closing(90.).status.is_none());
    let returning = preview::Frame::closing(600.).status.unwrap();
    assert!(returning.time < returning.battery && returning.battery < 0.);
    assert_eq!(
        preview::Frame::closing(800.).status,
        Some(StatusOffsets::default())
    );
}

#[test]
fn legacy_splash_tracks_selected_row_separately() {
    let tick = 1000. / 15.;
    assert_eq!(legacy::departure(7. * tick, 0.88, true).scale, 1.);
    assert!(legacy::departure(7. * tick, -0.14, false).alpha < 0.001);
    assert_eq!(legacy::departure(12. * tick, 0.88, true).alpha, 0.8);
    assert_eq!(legacy::mark(1000.).alpha, 0.27);
    assert_eq!(legacy::mark(1450.).scale, 1.);
    assert_eq!(legacy::return_wave(9. * tick, 0.).alpha, 0.);
    assert!(legacy::return_wave(9. * tick, 0.9).alpha > 0.7);
    assert_eq!(legacy::return_wave(1500., 0.).scale, 1.);
}

#[test]
fn voice_prompt_stays_clear_then_lifts_over_the_stationary_field() {
    use finder::voice::*;
    let tick = 1000. / 15.;
    assert_eq!(Frame::at(9. * tick).pose.alpha, 0.);
    assert!((Frame::at(11. * tick).pose.y - 8.8).abs() < 0.01);
    assert_eq!(Frame::at(SETTLE_MS).pose.alpha, 1.);
    assert!(status(0.).is_none());
    assert!(status(tick).unwrap().sim < 0.);
    assert!(status(2. * tick).unwrap().sim > 0.);
    let settled = status(13. * tick).unwrap();
    assert!(settled.time.abs() < 0.001 && settled.battery == 0. && settled.sim == 0.);
    assert_eq!(exit(200.).alpha, 0.);
    assert_eq!(return_wave(12. * tick, 0.).alpha, 0.);
    assert!(return_wave(12. * tick, 0.95).alpha > 0.2);
    assert_eq!(return_wave(RETURN_MS, 0.).scale, 1.);
}

#[test]
fn light_phone_follows_separate_camera_frames() {
    use light_phone::*;
    let frame = 1000. / 15.;
    assert!((header(12. * frame).alpha - 0.84).abs() < 0.001);
    assert!(keypad(12. * frame).alpha < 0.001);
    assert!((keypad(13. * frame).scale - 0.970).abs() < 0.001);
    assert!(departure(8. * frame, 0., false).alpha < 0.001);
    assert!(departure(8. * frame, 0.9, false).alpha > 0.95);
    assert!((exit(frame).scale - 1.325).abs() < 0.001);
    assert_eq!(return_wave(7. * frame, 0.).alpha, 0.);
    assert!(return_wave(7. * frame, 0.9).alpha > 0.18);
    assert_eq!(return_wave(RETURN_MS, 0.).scale, 1.);
}

#[test]
fn keyboard_reposition_echo_expires_and_cancels() {
    let mut k = keyboard::Keyboard::default();
    k.end_reposition(1200.);
    assert!(k.space_echo(1200.));
    assert!(k.space_echo(1266.));
    assert!(!k.space_echo(1200. + 1000. / 15.));
    k.clear_preview();
    assert!(!k.space_echo(1210.));
}

#[test]
fn docking_delay_restarts_when_the_drag_reverses() {
    let mut p = keyboard::FieldPlacement::default();
    let mut reveal = keyboard::Reveal::default();
    reveal.snap(true);
    p.drag(110., 52., 0.);
    p.drag(0., 52., 100.);
    assert!(p.docking());
    p.drag(10., 52., 150.);
    assert!(!p.docking());
    p.drag(0., 52., 180.);
    p.drag(0., 52., 246.);
    assert_eq!(p.offset(&reveal, 246.), 0.);
    p.drag(0., 52., 247.);
    assert_eq!(p.offset(&reveal, 247.), keyboard::HEIGHT);
    assert!(!p.docking());
    p.drag(60., 52., 300.);
    p.drag(0., 52., 400.);
    p.update(0., 52.);
    assert!(!p.docking());
    assert_eq!(p.offset(&reveal, 400.), keyboard::HEIGHT);
}

#[test]
fn feedback_follows_the_field_one_sample_later() {
    let mut p = keyboard::FieldPlacement::default();
    let mut reveal = keyboard::Reveal::default();
    reveal.snap(true);
    p.drag(70., 52., 0.);
    assert_eq!(p.feedback_shift(&reveal, 0.), -keyboard::HEIGHT);
    p.drag(115., 52., 50.);
    assert_eq!(p.feedback_shift(&reveal, 67.), 0.);
    p.drag(0., 52., 100.);
    p.drag(0., 52., 167.);
    assert_eq!(p.feedback_shift(&reveal, 167.), keyboard::HEIGHT);
    assert_eq!(p.feedback_shift(&reveal, 234.), 0.);
    p.update(0., 52.);
    assert!(!p.feedback_pending(170.));
}

#[test]
fn dragged_field_blinks_independently_of_space_highlight() {
    for (frame, lit, next) in [
        (37, true, 51),
        (50, true, 51),
        (51, false, 64),
        (63, false, 64),
        (64, true, 73),
        (73, false, 86),
    ] {
        let (visible, wake) = keyboard::reposition_caret((frame - 37) as f64 * 1000. / 15.);
        assert_eq!(visible, lit);
        assert!((wake - (next - frame) as f64 * 1000. / 15.).abs() < 0.001);
    }
}

#[test]
fn language_caption_follows_both_swipes_and_reverses_without_flash() {
    let mut language = keyboard::Language::default();
    let tick = 1000. / 15.;
    language.begin(0.7 * tick, false);
    for (frame, alpha) in [(1., 0.88), (2., 0.58), (3., 0.34), (6., 0.)] {
        assert!((language.alpha(frame * tick) - alpha).abs() < 0.001)
    }
    language.finish(true, 10. * tick, false);
    assert!((language.alpha(14. * tick) - 0.58).abs() < 0.001);
    language.begin(18.5 * tick, false);
    assert!((language.alpha(19. * tick) - 0.89).abs() < 0.001);
    let a = language.alpha(20. * tick);
    language.finish(false, 20. * tick, false);
    assert_eq!(a, language.alpha(20. * tick));
    assert!(language.alpha(21. * tick) > a);
}

#[test]
fn short_cursor_flick_keeps_only_the_selected_arrow() {
    use keyboard::{Key::*, Keyboard};
    for direction in [Left, Right, Up, Down] {
        let mut k = Keyboard::default();
        k.update_pad(true, 0., false);
        k.direction = Some(direction);
        k.update_pad(true, 145., false);
        k.release_pad(205., true);
        k.update_pad(false, 205., false);
        k.update_pad(false, 310., false);
        assert_eq!(k.cursor.value(310.), 0.);
        let (key, progress) = k.flick_arrow(310.).unwrap();
        assert_eq!(key, direction);
        assert!((0.5..1.).contains(&progress));
        assert_eq!(k.flick_arrow(500.), Some((key, 1.)));
        assert!(k.pad_active());
        k.update_pad(false, 740., false);
        assert!(!k.pad_active());
        k.update_pad(true, 800., false);
        k.direction = Some(direction);
        k.release_pad(930., false);
        assert!(k.flick_arrow(931.).is_none());
    }
}

#[test]
fn pad_preview_waits_for_stroke_and_large_deflections_commit_immediately() {
    use keyboard::{Key::*, Keyboard};
    let mut k = Keyboard::default();
    k.update_pad(true, 0., false);
    k.drag_pad(-15., 0., 100., false);
    k.update_pad(true, 100., false);
    assert_eq!(k.direction, Some(Left));
    assert!(k.next_pad_step(830.).is_none());
    assert_eq!(k.next_pad_step(835.).unwrap().0, Left);
    k.drag_pad(0., 0., 850., false);
    k.update_pad(true, 850., false);
    k.drag_pad(14., 0., 950., false);
    k.update_pad(true, 950., false);
    assert!(k.next_pad_step(2050.).is_none());
    assert_eq!(k.next_pad_step(2130.).unwrap().0, Right);
    k.drag_pad(0., 12., 2200., false);
    k.drag_pad(0., 35., 2220., false);
    assert_eq!(k.next_pad_step(2220.), Some((Down, 2220.)));
    k.release_pad(2250., false);
    assert!(k.next_pad_step(5000.).is_none());
}

#[test]
fn held_cursor_blink_uses_the_last_edit_until_a_step_commits() {
    for (frame, lit) in [
        (5, true),
        (6, false),
        (11, false),
        (12, true),
        (32, true),
        (33, false),
        (39, false),
        (40, true),
    ] {
        let age = 660. + frame as f64 * 1000. / 15.;
        let (visible, wake) = keyboard::pad_caret_phase(age);
        assert_eq!(visible, lit);
        assert_ne!(keyboard::pad_caret_phase(age + wake).0, visible);
    }
}

#[test]
fn results_zoom_from_a_shared_center_and_light_tiles_hold_before_settling() {
    let tick = 1000. / 15.;
    let frame = rect(0., 27., 360., 566.);
    let zoom = finder::result_exit_pose(tick);
    let lens = zoom.hit_bounds(frame, rect(37., 57., 1., 1.));
    let tab = zoom.hit_bounds(frame, rect(348., 528., 1., 1.));
    assert!(lens.x < 27. && lens.y < 40. && tab.x > 359. && tab.y > 543.);
    assert_eq!(finder::result_exit_pose(2. * tick).alpha, 0.);
    let wave = |i: f32| finder::light_return_wave(i * tick, 0.);
    assert!((wave(14.).scale - wave(13.).scale).abs() < 0.0001);
    assert!(wave(15.).scale > wave(14.).scale && wave(21.).scale < 1.);
    assert_eq!(wave(29.).scale, 1.);
    let mut r = keyboard::Reveal::default();
    r.snap(true);
    r.update_search(false, 0., 0., false);
    assert_eq!(r.feedback_drop(0.), 4.);
    assert!((r.feedback_drop(2000. / 15.) - 266.).abs() < 0.001);
    assert!(r.feedback_drop(200.).abs() < 0.001);
    r.snap(false);
    assert_eq!(r.feedback_drop(0.), 0.);
}

#[test]
fn search_dismissal_moves_the_keys_and_clips_suggestions_independently() {
    let mut reveal = keyboard::Reveal::default();
    reveal.snap(true);
    reveal.update_search(false, 0., 0., false);
    for (frame, (row, edge)) in [
        (472., 416.),
        (480., 429.),
        (495., 453.),
        (530., 510.),
        (646., 644.),
    ]
    .into_iter()
    .enumerate()
    {
        let [height, inset] = reveal.sample(frame as f64 * 1000. / 15.);
        let top = 741.25 - height * 327.5;
        assert!((top + 56.25 + 1. - row).abs() < 0.001);
        assert_eq!((top + inset * 1.25).round(), edge);
    }
    let partial = reveal.sample(280.);
    reveal.update_search(true, 280., 0., false);
    assert_eq!(reveal.sample(280.), partial);
}

#[test]
fn camera_launch_separates_the_panel_and_shutter_rotation() {
    let frame = |n: f32| camera::Viewfinder::at(rect(0., 0., 360., 593.), n * 1000. / 15.);
    assert_eq!(frame(8.).alpha, 0.);
    assert!((frame(9.).panel.width - 278.4).abs() < 0.01);
    assert!(!frame(24.).controls);
    for (i, degrees) in [90., 75.5, 69., 63., 48., 45.5, 0.].into_iter().enumerate() {
        let v = frame(25. + i as f32);
        assert!(v.controls);
        assert!((v.angle.to_degrees() - degrees).abs() < 0.001);
    }
    assert!(camera::departure(400., 0., false).alpha == 0.);
    assert!(camera::departure(400., 0.63, true).alpha > 0.5);
}

#[test]
fn camera_return_blanks_before_the_bottom_rows_arrive() {
    let frame = |n: f32, row| camera::return_wave(n * 1000. / 15., row);
    assert!(camera::exit(2. * 1000. / 15.).alpha < 0.001);
    assert_eq!(frame(11., 0.9).alpha, 0.);
    assert!(frame(12., 0.9).alpha > 0.7);
    assert_eq!(frame(12., 0.).alpha, 0.);
    assert!(frame(13., 0.).scale < 0.81);
    assert_eq!(frame(24., 0.).scale, 1.);
}

#[test]
fn classic_turn_keeps_leading_edge_and_staggers_with_distance() {
    use motion::*;
    let tile = rect(127., 148., 115., 115.);
    assert_eq!(turn_progress(72., 5, false), 0.);
    assert!(turn_progress(72., 1, false) > turn_progress(72., 2, false));
    assert_eq!(turn_progress(120., 0, true), 0.);
    let amount = turn_progress(104., 0, false);
    let bounds = turn_bounds(tile, tile, amount).unwrap();
    assert!((bounds.x - tile.x).abs() < 0.001 && bounds.width < tile.width);
    assert_eq!(turn_bounds(tile, tile, 0.), Some(tile));
    assert!(turn_bounds(tile, tile, 1.).is_none());
    assert_eq!(turn_destination(120.).alpha, 0.);
    assert!(turn_destination(170.).alpha > 0.);
    assert_eq!(turn_destination(320.).alpha, 1.);
}

#[test]
fn cancelling_keyboard_feedback_keeps_the_committed_language() {
    let mut keys = keyboard::Keyboard::default();
    keys.language.begin(0., false);
    keys.language.finish(true, 100., false);
    keys.language.begin(200., false);
    keys.release_space(250., false);
    keys.update_pad(true, 250., false);
    keys.cancel_gesture(265.);
    assert!(keys.language.british());
    assert_eq!(keys.language.alpha(265.), 1.);
    assert!(!keys.language.active(265.) && !keys.space_echo(265.) && !keys.pad_active());
}

#[test]
fn hold_deadlines_agree_across_projection_and_display_ticks() {
    let start = 15793.25;
    let down = start + 31. * 1000. / 15.;
    let due = down + keyboard::REPOSITION_MS;
    let mut now = start;
    for _ in 0..147 {
        now += 1000. / 60.;
    }
    assert!(!motion::reached(now, due));
    assert!(motion::reached(now + 1000. / 60., due));
    assert!(motion::reached(start + 37. * 1000. / 15., due));
    assert!(!motion::reached(due - 0.01, due));
}

#[test]
fn language_contact_preserves_the_final_drag_blink() {
    let mut k = keyboard::Keyboard::default();
    let tick = 1000. / 15.;
    let start = 37. * tick;
    k.end_reposition(74. * tick);
    assert!(!k.docked_caret(75. * tick, start).unwrap().0);
    assert!(k.docked_caret(76. * tick, start).unwrap().0);
    k.begin_contact(true);
    assert!(k.docked_caret(84. * tick, start).unwrap().0);
    let (lit, wake) = k.docked_caret(85. * tick, start).unwrap();
    assert!(!lit && (wake - tick).abs() < 0.01);
    assert!(k.docked_caret(86. * tick, start).unwrap().0);
    k.begin_contact(false);
    assert_eq!(k.docked_caret(85. * tick, start), None);
}

#[test]
fn shell_pan_tracks_release_coordinates_and_can_be_caught() {
    let mut pan = motion::Pan::default();
    pan.begin(0., 260., 0.);
    assert!(!pan.claimed());
    assert_eq!(pan.shell_shift(25., 210., 360., true), -50.);
    assert!(pan.claimed());
    assert_eq!(pan.shell_shift(40., 267., 360., true), 0.);
    assert!(pan.claimed());
    let last = pan.shell_shift(120., 130., 360., true);
    assert!(pan.commits(120., last, 360.));
    pan.begin(130., 80., 190.);
    assert!(pan.claimed());
    assert_eq!(pan.shell_shift(140., 5., 360., false), 115.);
    assert_eq!(pan.shell_shift(160., 300., 360., false), 360.);
}

#[test]
fn backspace_wakes_only_on_repeat_deadlines() {
    let mut hold = keyboard::BackspaceHold::default();
    hold.enter(25.);
    assert_eq!(hold.remaining(474.), Some(1.));
    assert_eq!(hold.tick(474., false), None);
    assert!(!hold.consumed());
    assert_eq!(hold.tick(566., false), Some(475.));
    assert_eq!(hold.tick(566., false), Some(540.));
    assert_eq!(hold.remaining(566.), Some(39.));
    assert!(hold.consumed());
    assert_eq!(hold.tick(605., true), None);
    assert_eq!(hold.remaining(605.), None);
}

#[test]
fn shift_double_tap_latches_across_letters_and_symbol_pages() {
    use keyboard::Key::*;
    let mut keys = keyboard::Keyboard::default();
    keys.reset_input(false);
    keys.mode(Shift, 0.);
    assert!(keys.upper && !keys.locked);
    keys.mode(Shift, 349.);
    assert!(keys.upper && keys.locked);
    keys.mode(Char('Y'), 410.);
    keys.mode(Symbols, 530.);
    keys.mode(Shift, 640.);
    keys.mode(Symbols, 730.);
    assert!(keys.upper && keys.locked);
    keys.mode(Shift, 900.);
    assert!(!keys.upper && !keys.locked);
    keys.mode(Shift, 1400.);
    keys.mode(Char('B'), 1500.);
    assert!(!keys.upper && !keys.locked);
}

#[test]
fn prediction_centers_follow_both_recorded_caret_positions() {
    for (row, centers) in [
        (
            "You Yes Yeah I Yea U Ya Year Your",
            [38., 105., 175., 234., 284., 341., 390., 453.],
        ),
        (
            "I U My By KY NY Yd. Yr.",
            [23., 64., 118., 176., 230., 288., 347., 405.],
        ),
    ] {
        let words: Vec<_> = row.split_whitespace().map(str::to_owned).collect();
        let mut ui = Phone::new(BLUE);
        ui.keyboard(
            rect(0., 331., 360., keyboard::HEIGHT),
            &keyboard::Keyboard::default(),
            None,
            &words,
            |key| key,
        );
        for (i, cx) in centers.into_iter().enumerate() {
            let key = keyboard::Key::Word(i);
            let b = ui.targets.iter().find(|t| t.action == key).unwrap().bounds;
            if cx < 450. {
                assert!(((b.x + b.width * 0.5) * 1.25 - cx).abs() < 3., "{row} {i}");
            }
            assert!(b.x + b.width <= 360.01);
            assert_eq!(ui.hit([cx.min(449.) * 0.8, 350.]), Some(&key));
        }
    }
}

#[test]
fn start_return_small_tiles_fade_separately_from_zoom() {
    let pose = |f: f32, depth: f32| {
        motion::tile_wave(
            (f - 47.) * 1000. / 60.,
            (2. + depth * 356. / 3.) / 566.,
            true,
            false,
        )
    };
    for (f, upper, lower) in [
        (62., 0., 0.),
        (65., 0., 0.38),
        (66., 0., 0.53),
        (67., 0.26, 0.77),
        (68., 0.41, 0.85),
        (71., 0.77, 1.),
        (74., 1., 1.),
    ] {
        assert!((pose(f, 0.5).alpha - upper).abs() < 0.001);
        assert!((pose(f, 2.5).alpha - lower).abs() < 0.001);
        let zoom = (pose(f, 2.).scale + pose(f, 3.).scale) / 2.;
        assert!((pose(f, 2.5).scale - zoom).abs() < 0.0001);
    }
    assert!((pose(63.5, 2.5).alpha - 0.19).abs() < 0.001);
}

#[test]
fn projected_grid_has_uniform_half_rows_and_gutters() {
    let board = Grid {
        width: 352.,
        gap: 4.,
    }
    .snapped(1.25);
    for row in 0..14 {
        let b = board.at(2, row, Span::Small);
        assert!((b.y * 1.25 - 74. * row as f32).abs() < 0.001);
        assert!((b.height * 1.25 - 69.).abs() < 0.001);
    }
}

#[test]
fn control_composition() {
    use controls::*;
    let mut ui = Phone::new(BLUE);
    let mut c = ui.controls(Plane::Light);
    c.split_button(rect(0., 0., 300., 48.), "Save", 1, 2);
    c.button(
        rect(0., 50., 300., 48.),
        "Unavailable",
        Button::Primary,
        None,
    );
    c.field(
        rect(0., 100., 300., 104.),
        Field {
            label: "PIN",
            value: "1234",
            secret: true,
            hint: "Enter code",
            error: None,
            focused: true,
        },
        3,
    );
    assert_eq!(
        c.segments(rect(0., 220., 200., 48.), &["A", "B", "C"], 1, |i| i + 4),
        96.
    );
    assert_eq!(ui.hit([251., 20.]), Some(&1));
    assert_eq!(ui.hit([252., 20.]), Some(&2));
    assert_eq!(ui.hit([10., 70.]), None);
    assert_eq!(ui.hit([10., 280.]), Some(&6));
    assert_eq!(ui.targets[2].label, "PIN");
}
#[test]
fn selection_and_progress() {
    use controls::*;
    assert_eq!(Check::aggregate([]), Check::Off);
    assert_eq!(Check::aggregate([true, false]), Check::Mixed);
    assert!(Check::Mixed.next_value());
    assert!(!Check::aggregate([true, true]).next_value());
    assert_eq!(on_color(WHITE), BLACK);
    assert_eq!(on_color(BLACK), WHITE);
    assert_eq!(progress_position(199., 0), None);
    assert_eq!(progress_position(200., 0), Some(0.));
    assert_eq!(progress_position(1100., 1), Some(0.5));
    assert_eq!(progress_position(3500., 1), Some(0.5));
    assert_eq!(progress_position(2201., 4), None);
}

#[test]
fn picker_commit_and_cancel() {
    use controls::*;
    let leap = DateValue::new(2000, 2, 29);
    let mut date = Draft::new(leap);
    date.begin();
    *date.edit().unwrap() = leap.with_year(1900);
    assert_eq!(date.pending().unwrap().parts(), (1900, 2, 28));
    assert!(date.cancel());
    assert_eq!(date.value, leap);
    date.begin();
    *date.edit().unwrap() = leap.with_month(3).with_day(31).with_month(4);
    assert_eq!(date.apply().unwrap().parts(), (2000, 4, 30));
    assert!(date.apply().is_none());
}
#[test]
fn drawer_return_follows_capture() {
    use drawer::NavigationReturn::*;
    for (kind, frame6, end) in [(FromStart, 752., 9.), (FromSettings, 759., 10.)] {
        assert_eq!(kind.offset(0.), 47.);
        assert!((kind.offset(400.) - (frame6 - 741.25) * 0.8).abs() < 0.01);
        assert!(kind.offset(end * 1000. / 15.) < 0.01);
    }
}

#[test]
fn settings_flick_keeps_the_navigation_strip_above_the_panel() {
    for (i, (edge, row)) in [
        (741.25, 88.),
        (741.25, 100.),
        (771., 98.),
        (800., 94.),
        (800., 88.),
        (800., 86.),
    ]
    .into_iter()
    .enumerate()
    {
        let (offset, bounce) = drawer::Drawer::settings_flick(i as f32 * 1000. / 15.);
        assert!((741.25 + offset * 1.25 - edge).abs() < 0.01);
        assert!((86. + bounce * 1.25 - row).abs() < 0.01);
    }
}

#[test]
fn settings_expanded_shade_moves_independently_of_the_navigation_bar() {
    use drawer::*;
    for (i, (row, edge, opacity)) in [
        (86., 800., 1.),
        (272., 484., 0.53),
        (318., 255., 0.25),
        (322., 0., 0.),
    ]
    .into_iter()
    .enumerate()
    {
        let elapsed = i as f32 * 1000. / 15.;
        let fraction = SETTINGS_EXPAND.sample(elapsed / SETTINGS_EXPAND_MS);
        let opening = Drawer::new(640., 1., 1. - fraction);
        assert!((opening.last_row * 1.25 - row).abs() < 1.);
        let closing = Drawer::new(
            640.,
            1. - SETTINGS_CLOSE.sample(elapsed / SETTINGS_CLOSE_MS),
            0.,
        )
        .returning_to_settings(640.);
        assert!((closing.bottom * 1.25 - edge).abs() < 1.);
        assert!((closing.dim - opacity).abs() < 0.01);
        if i == 1 {
            assert!((closing.last_row * 1.25 - 192.).abs() < 2.)
        }
    }
}

#[test]
fn phone_search_caret_holds_during_first_pulse() {
    let mut age = 0.;
    for (i, frame) in [48., 62., 77., 92., 107., 121., 136., 150., 165.]
        .into_iter()
        .enumerate()
    {
        let (lit, wake) = keyboard::search_focus_caret(age);
        assert_eq!(lit, i.is_multiple_of(2));
        assert!((age + wake - frame * 1000. / 15.).abs() < 0.001);
        age += wake;
    }
}

#[test]
fn cursor_at_end_blinks_until_the_first_committed_step() {
    let mut k = keyboard::Keyboard::default();
    k.update_pad(true, 250., false);
    for (age, lit) in [
        (0., false),
        (12., true),
        (1199., true),
        (1200., false),
        (2333., false),
        (2334., true),
    ] {
        let (visible, wake) = k.cursor_caret(250. + age, 0., true);
        assert_eq!(visible, lit);
        assert!(wake > 0.);
    }
    assert!(k.cursor_caret(3900., 2600., false).0);
    assert!(!k.cursor_caret(4400., 2600., false).0);
    assert!(!k.cursor_caret(1200., 0., false).0);
}

#[test]
fn old_stroke_does_not_consume_a_later_flick() {
    use keyboard::{Key, Keyboard};
    let mut k = Keyboard::default();
    k.update_pad(true, 0., false);
    k.drag_pad(32., 0., 40., false);
    k.update_pad(true, 40., false);
    k.release_pad(800., true);
    k.update_pad(false, 800., false);
    assert!(k.flick_arrow(800.).is_none());
    k.update_pad(false, 1500., false);
    assert!(!k.pad_active());
    k.update_pad(true, 1600., false);
    k.drag_pad(-32., 0., 1830., false);
    k.update_pad(true, 1830., false);
    k.release_pad(1990., true);
    k.update_pad(false, 1990., false);
    assert_eq!(k.flick_arrow(2120.), Some((Key::Left, 1.)));
    assert!(k.flick_arrow(2530.).is_none());
}

#[test]
fn short_last_direction_survives_a_sustained_pad_contact() {
    use keyboard::{Key, Keyboard};
    let mut k = Keyboard::default();
    k.update_pad(true, 0., false);
    k.drag_pad(6., 0., 40., false);
    assert_eq!(k.direction, None);
    assert!(k.next_pad_step(1200.).is_none());
    k.drag_pad(16., 0., 1250., false);
    k.update_pad(true, 1250., false);
    k.drag_pad(0., 0., 2200., false);
    k.update_pad(true, 2200., false);
    k.drag_pad(-16., 0., 2350., false);
    k.update_pad(true, 2350., false);
    k.release_pad(2620., true);
    k.update_pad(false, 2620., false);
    assert_eq!(k.flick_arrow(3000.), Some((Key::Left, 1.)));
    assert!(k.flick_arrow(3160.).is_none());
}

#[test]
fn pad_crossing_after_a_move_leads_the_boundary_reversal() {
    use keyboard::{Key, Keyboard};
    let mut k = Keyboard::default();
    k.update_pad(true, 0., false);
    k.drag_pad(-16., 0., 100., false);
    k.update_pad(true, 100., false);
    assert_eq!(k.next_pad_step(840.).unwrap().0, Key::Left);
    k.commit_pad_step();
    k.drag_pad(0., 0., 850., false);
    k.update_pad(true, 850., false);
    k.drag_pad(16., 0., 950., false);
    k.update_pad(true, 950., false);
    assert!(k.next_pad_step(1990.).is_none());
    assert_eq!(k.next_pad_step(2000.).unwrap().0, Key::Right);
}

#[test]
fn an_early_lift_keeps_expanding_after_the_other_chevrons_clear() {
    use keyboard::{Key, Keyboard};
    let frame = 1000. / 15.;
    for (lift, third) in [(4.22, 0.86), (4.55, 1.)] {
        let mut k = Keyboard::default();
        k.update_pad(true, 0., false);
        k.drag_pad(-32., 0., 3. * frame, false);
        k.update_pad(true, 3. * frame, false);
        k.release_pad(lift * frame, true);
        k.update_pad(false, lift * frame, false);
        let at = |age: f64| k.flick_arrow((lift + age) * frame).unwrap();
        assert_eq!(at(0.).0, Key::Left);
        assert!(at(0.).1 < at(1.).1 && at(1.).1 < at(2.).1);
        assert!((at(3.).1 - third).abs() < 0.03);
        assert_eq!(at(4.).1, 1.);
        assert!(k.flick_arrow((lift + 8.) * frame).is_none());
    }
}

#[test]
fn disclosure_clips_both_bodies_and_reverses_without_invisible_targets() {
    use controls::{Disclosure, Plane};
    let paint = |state: &Disclosure, now| {
        let mut u = Phone::new(BLUE);
        let mut c = u.controls(Plane::Dark);
        c.option(rect(0., 0., 160., 48.), "Header", false, Some(0));
        c.disclosure(
            rect(0., 48., 160., 144.),
            state,
            now,
            |c| {
                for n in 1..=3 {
                    c.option(rect(0., n as f32 * 48., 160., 48.), "Row", false, Some(n))
                }
            },
            |c| c.option(rect(0., 144., 160., 48.), "Closed", false, Some(4)),
        );
        u.targets.iter().map(|t| t.action).collect::<Vec<_>>()
    };
    let mut d = Disclosure::default();
    assert_eq!(paint(&d, 0.), [0, 4]);
    d.set(true, 0., false);
    assert_eq!(paint(&d, 0.), [0]);
    assert_eq!(paint(&d, 80.), [0, 1, 2]);
    let h = d.height(144., 80.);
    d.set(false, 80., false);
    assert_eq!(d.height(144., 80.), h);
    assert_eq!(paint(&d, 80.), [0]);
    assert_eq!(paint(&d, 240.), [0, 4]);
    d.set(true, 250., true);
    assert_eq!(paint(&d, 250.), [0, 1, 2, 3]);
    assert!(!d.active(250.));
    d.set(false, 300., false);
    d.finish();
    assert_eq!(paint(&d, 300.), [0, 4]);
}

#[test]
fn islands_parallax_is_continuous_across_grab_and_both_limits() {
    use motion::picture_travel;
    assert_eq!(picture_travel(-4., 312.), 0.);
    assert!(picture_travel(0.001, 312.) < 0.001);
    for (offset, observed) in [
        (0., 0.),
        (18., 6.49),
        (152., 51.13),
        (274., 91.6),
        (390., 130.43),
        (416., 130.43),
    ] {
        assert!((picture_travel(offset * 0.8, 312.) * 1.25 - observed).abs() < 0.2);
    }
    assert_eq!(picture_travel(330., 312.), picture_travel(312., 312.));
    assert_eq!(picture_travel(500., 700.), 104.32);
}

#[test]
fn keycap_ink_moves_with_the_pane_and_preserves_the_uppercase_echo() {
    use keyboard::{Key, Keyboard, Legend};
    let mut keys = Keyboard::default();
    keys.light = true;
    keys.legend = Some(|legend, white| {
        let n = match (legend, white) {
            (Legend::Key('y'), true) => 28,
            (Legend::Preview('Y'), true) => 40,
            _ => return None,
        };
        Some(bhoo::Image::rgba(n, n, vec![255; (n * n * 4) as usize]).unwrap())
    });
    keys.release_letter(Key::Char('Y'), 0.);
    for lift in [0., 43.25] {
        let mut u = Phone::new(BLUE);
        u.keyboard(
            rect(0., 331. - lift, 360., keyboard::HEIGHT),
            &keys,
            None,
            &[],
            |key| key,
        );
        let mut images = 0;
        for cmd in &u.commands {
            if let bhoo::DrawCommand::Image { bounds, image, .. } = cmd {
                let center = bounds.y + bounds.height / 2.;
                let expected = if image.width() == 28 { 502. } else { 431. };
                assert!((center + lift - expected * 0.8).abs() < 0.001);
                images += 1;
            }
        }
        assert_eq!(images, 2);
        assert_eq!(u.hit([202., 400. - lift]), Some(&Key::Char('y')));
        assert!(
            u.commands
                .iter()
                .any(|cmd| matches!(cmd,bhoo::DrawCommand::Text{text,..} if text.as_ref()=="q"))
        );
    }
}

#[test]
fn keyboard_drag_tracks_the_grab_without_rounding_each_move() {
    use keyboard::drag_lift;
    let at = |y| drag_lift(0., 565., y, 566.);
    assert_eq!(at(563.6), 1.);
    assert_eq!(at(563.4), 2.);
    assert_eq!(at(395.1), 170.);
    assert_eq!(at(566.), 0.);
    assert_eq!(drag_lift(35., 440., 455.2, 566.), 20.);
    assert_eq!(drag_lift(35., 440., 0., 500.25), 238.25);
    assert_eq!(drag_lift(0., 440., 240., 210.), 0.);
}

#[test]
fn language_caption_slides_while_space_stays_put() {
    let mut language = keyboard::Language::default();
    let tick = 1000. / 15.;
    language.begin(0.7 * tick, false);
    let at = |frame: f64| language.presentation(frame * tick).1 * 1.25;
    for (frame, x) in [(1., -3.), (2., -8.), (3., -14.), (4., -20.)] {
        assert!((at(frame) - x).abs() < 0.001);
    }
    language.finish(true, 10. * tick, false);
    assert!((language.presentation(12. * tick).1 - 16.).abs() < 0.001);
    let before = language.presentation(13. * tick);
    language.begin(13. * tick, false);
    assert_eq!(before, language.presentation(13. * tick));
    let before = language.presentation(16. * tick);
    assert!(before.1 < 0.);
    language.finish(false, 16. * tick, false);
    assert_eq!(language.presentation(16. * tick), before);
    for f in 17..24 {
        let x = language.presentation(f as f64 * tick).1;
        assert!((before.1..=0.).contains(&x));
    }
    assert_eq!(language.presentation(24. * tick), (1., 0.));
    language.begin(25. * tick, true);
    assert_eq!(language.presentation(25. * tick).1, 0.);
    language.finish(true, 26. * tick, true);
    assert_eq!(language.presentation(26. * tick), (1., 0.));
}

#[test]
fn suggestion_artwork_and_grip_follow_the_moving_keyboard() {
    use bhoo::DrawCommand as D;
    use keyboard::{Key, Keyboard};
    let mut keys = Keyboard::default();
    keys.light = true;
    keys.prediction = Some(|s, _| {
        (s == "You").then(|| bhoo::Image::rgba(48, 28, vec![255; 48 * 28 * 4]).unwrap())
    });
    for (lift, pressed) in [
        (0., None),
        (71.25, Some(Key::Char(' '))),
        (112., Some(Key::Word(0))),
    ] {
        let mut u = Phone::new(BLUE);
        let y = 331. - lift;
        u.keyboard(
            rect(0., y, 360., keyboard::HEIGHT),
            &keys,
            pressed,
            &["You".into(), "Other".into()],
            |key| key,
        );
        let mut grips = 0;
        let mut images = 0;
        for cmd in &u.commands {
            match cmd {
                D::RoundedRect { bounds, color, .. }
                    if bounds.width == 14. && bounds.height == 1.6 =>
                {
                    assert!((bounds.y - y - 213.8 - grips as f32 * 2.4).abs() < 0.001);
                    assert_eq!(
                        *color,
                        if pressed == Some(Key::Char(' ')) {
                            WHITE.opacity(0.49)
                        } else {
                            BLACK.opacity(0.25)
                        }
                    );
                    grips += 1;
                }
                D::Image { bounds, .. } => {
                    assert!((bounds.y - y - 13.0).abs() < 0.001);
                    images += 1;
                }
                _ => {}
            }
        }
        assert_eq!(grips, 2);
        assert_eq!(images, usize::from(pressed != Some(Key::Word(0))));
        assert_eq!(u.hit([32., y + 24.]), Some(&Key::Word(0)));
        assert_eq!(u.hit([86., y + 24.]), Some(&Key::Word(1)));
    }
}

#[test]
fn ice_exit_fades_camera_before_the_last_green_tile() {
    // At 52–53, the unoccluded Continuum texture at (254,675) retains
    // about 63% of its green channel. Money below it retains 127/134.
    for frame in [52, 53] {
        let age = (frame - 38) as f32 * 1000. / 60.;
        for (row, opacity) in [(3., 0.63), (4., 0.95)] {
            let pose = motion::tile_wave(age, (2. + row * 356. / 3.) / 566., false, false);
            assert!((pose.alpha - opacity).abs() < 0.001);
        }
    }
}

#[test]
fn frame_reuse_clears_input_and_keeps_bounded_zoom_origin() {
    use bhoo::DrawCommand as D;
    let mut phone = Phone::new(BLUE);
    let frame = rect(0., 0., 360., 640.);
    let tile = rect(8., 29., 114., 114.);
    phone.target(tile, "Open", 1);
    phone.press = Some(PressFeedback {
        bounds: tile,
        down: true,
        compression: 1.,
    });
    phone.begin_bounded_pose(frame, tile, motion::Pose::zoom(0.8, 0.6));
    phone.end_pose();
    assert!(matches!(phone.commands.as_slice(),[
        D::PushTransform{origin:[180.,320.],..},
        D::PushLayer{bounds,alpha:0.6},
        D::PopLayer,D::PopTransform
    ] if *bounds==tile));
    let capacity = (phone.commands.capacity(), phone.targets.capacity());
    phone.begin_frame(WHITE);
    assert_eq!(phone.accent, WHITE);
    assert!(phone.press.is_none() && phone.hit([10., 30.]).is_none() && phone.commands.is_empty());
    assert_eq!(
        (phone.commands.capacity(), phone.targets.capacity()),
        capacity
    );
}

#[path = "metro/layout.rs"]
mod layout_tests;

#[test]
fn eight_grid_and_tile_sequence() {
    use Span::*;
    let view = rect(0., 0., 360., 720.);
    let tiles = wp8::StartGrid {
        area: view,
        gap: 6.,
    }
    .pack([Square, Small, Wide, Square, Small, Wide]);
    for (i, b) in tiles.iter().enumerate() {
        assert!(b.x + b.width <= view.width);
        for a in &tiles[..i] {
            assert!(
                a.x + a.width <= b.x
                    || b.x + b.width <= a.x
                    || a.y + a.height <= b.y
                    || b.y + b.height <= a.y
            );
        }
        assert_eq!(wp8::departure(220., view, *b, false), 1.);
        assert_eq!(wp8::departure(220., view, *b, true), 0.);
    }
    assert!(wp8::arrival(280., view, tiles[0]) < wp8::arrival(280., view, tiles[1]));
    assert_eq!(wp8::app_turn(380., true), 1.);
}

#[test]
fn settings_matches_lumia_samples_in_both_directions() {
    for (back, offsets, opacity) in [
        (false, [12., 8., 6., 4., 0.], [0., 0.63, 0.73, 0.84, 1.]),
        (true, [-14., -11., -5., -3., 0.], [0., 0.29, 0.66, 0.79, 1.]),
    ] {
        for i in 0..5 {
            let (old, new) = motion::settings_page(i as f32 * 1000. / 15., back);
            assert_eq!(new.x, 0.);
            assert!((new.y - offsets[i]).abs() < 0.001);
            assert!((new.alpha - opacity[i]).abs() < 0.001);
            assert!((old.alpha - if i == 0 { 1. } else { 0. }).abs() < 0.001);
        }
    }
}

#[test]
fn classic_launch_projects_to_shared_edge_then_unfolds_in_center() {
    let view = rect(0., 27., 360., 726.);
    let tile = rect(245., 35., 104., 104.);
    let fold = wp8::LaunchPlane::tile(view, 0.65).bounds(tile).unwrap();
    assert!(fold.x < tile.x && fold.y < tile.y && fold.width < tile.width);
    assert!(wp8::LaunchPlane::tile(view, 1.).bounds(tile).is_none());
    let first = wp8::LaunchPlane::app(view, wp8::app_turn(460., true))
        .bounds(view)
        .unwrap();
    assert!(first.x > view.width * 0.2 && first.x < view.width * 0.5);
    assert!(first.width > 0. && first.width < view.width * 0.55);
    assert_eq!(
        wp8::LaunchPlane::app(view, wp8::app_turn(710., true)).bounds(view),
        Some(view)
    );
}

#[test]
fn checkbox_rows_keep_their_footprint_and_expose_state() {
    use bhoo::DrawCommand as D;
    use controls::{Check, Plane};
    let r = rect(16., 32., 300., 48.);
    for plane in [Plane::Dark, Plane::Light] {
        for state in [Check::Off, Check::On, Check::Mixed] {
            let mut u = Phone::new(BLUE);
            u.controls(plane).check_box(r, "Sync", state, 7);
            assert_eq!(u.targets[0].check, Some(state));
            assert_eq!(u.targets[0].label, "Sync");
            assert_eq!(u.hit([17., 33.]), Some(&7));
            assert_eq!(u.hit([260., 55.]), Some(&7));
            assert_eq!(
                u.commands
                    .iter()
                    .filter(|d| matches!(d, D::Line { .. }))
                    .count(),
                if state == Check::On { 2 } else { 0 }
            );
            match u.commands[0] {
                D::Outline { bounds, width, .. } => {
                    assert_eq!(bounds, rect(17., 45., 22., 22.));
                    assert_eq!(width, 2.);
                }
                D::RoundedRect { bounds, .. } => assert_eq!(bounds, rect(16., 44., 24., 24.)),
                _ => panic!("missing box"),
            }
        }
    }
}

#[test]
fn live_cycles_sleep_between_faces_and_preserve_hidden_time() {
    let mut c = live::Cycle::default();
    let sample = |c: &mut live::Cycle, t| c.sample(t, true, 4, 3200., 720.);
    assert_eq!(sample(&mut c, 0.).wake_after, Some(3200.));
    c.pause(1000.);
    assert_eq!(sample(&mut c, 9000.).wake_after, Some(2200.));
    let frame = sample(&mut c, 11400.);
    assert!(frame.moving && frame.progress > 0. && frame.progress < 1.);
    assert_eq!(frame.wake_after, None);
    assert_eq!(sample(&mut c, 11920.).index, 1);
    assert_eq!(sample(&mut c, 23680.).index, 0);
    assert_eq!(c.sample(25000., true, 1, 1., 1.).wake_after, None);
}

#[test]
fn phone81_weather_turn_matches_edge_and_face_samples() {
    let mut clock = live::Cycle::default();
    let sample = |clock: &mut live::Cycle, ms| clock.flip81(ms, true, 2, 4500.);
    assert_eq!(sample(&mut clock, 0.).wake_after, Some(4500.));
    for (n, height) in [
        (0, 1.),
        (2, 0.72),
        (4, 0.13),
        (5, -0.16),
        (8, -0.68),
        (12, -0.96),
    ] {
        let f = sample(&mut clock, 4500. + 1000. * n as f64 / 60.);
        assert!(f.moving && f.wake_after.is_none());
        assert!(((f.progress * std::f32::consts::PI).cos() - height).abs() < 0.001);
        let mut u = Phone::<()>::new(BLUE);
        let mut face = 99;
        u.flip_tile81(rect(16., 67., 328., 161.), f, |_, i| face = i);
        assert_eq!(face, usize::from(n >= 5));
    }
    let flat = sample(&mut clock, 4734.);
    assert_eq!(flat.index, 1);
    assert!(!flat.moving);
}

#[test]
fn phone8_command_center_and_hit_area_follow_the_bar() {
    use bhoo::DrawCommand as D;
    for width in [320., 360., 411.] {
        let page = wp8::PageLayout::new(rect(7., 23., width, 540.), 104., 55.);
        assert_eq!(page.body, rect(7., 127., width, 381.));
        let mut u = Phone::new(BLUE);
        wp8::AppBar(page.bar).show(
            &mut u,
            &[("Add", Symbol::Glyph("+"), 1)],
            Some(("Tools", 2)),
        );
        let cx = 7. + width * 0.5;
        let cy = 535.5;
        let mut lines = 0;
        for cmd in &u.commands {
            if let D::Line { from, to, .. } = cmd {
                assert_eq!([(from[0] + to[0]) * 0.5, (from[1] + to[1]) * 0.5], [cx, cy]);
                lines += 1;
            }
        }
        assert_eq!(lines, 2);
        assert_eq!(u.hit([cx, cy]), Some(&1));
        assert_eq!(u.hit([width - 10., cy]), Some(&2));
    }
}

#[test]
fn phone8_routes_use_one_clock_and_respect_reduced_motion() {
    use wp8::{Phase, Transition::*};
    let r = rect(0., 0., 360., 640.);
    for route in [Classic, Page, Staggered, Panorama, Return] {
        assert!(matches!(route.sample(r, 0., false, true), Phase::Settled));
        assert!(matches!(
            route.sample(r, route.duration(), false, false),
            Phase::Settled
        ));
    }
    assert!(matches!(Panorama.sample(r, 401., false, false), Phase::Gap));
    assert!(matches!(
        Panorama.sample(r, 505., false, false),
        Phase::Hub(_)
    ));
    assert!(matches!(
        Staggered.sample(r, 500., false, false),
        Phase::Bands(35.)
    ));
    assert!(matches!(
        Page.sample(r, 500., false, false),
        Phase::Plane(_)
    ));
}

#[test]
fn phone8_alarm_edit_and_toggle_are_separate_targets() {
    let mut u = Phone::new(BLUE);
    wp8::AlarmRow {
        time: "7 AM",
        description: "On",
        repeat: "daily",
        enabled: true,
        position: 1.,
    }
    .show(&mut u, rect(32., 64., 320., 98.), 1, 2);
    assert_eq!(u.hit([55., 79.]), Some(&1));
    assert_eq!(u.hit([300., 90.]), Some(&2));
    assert_eq!(u.hit([18., 80.]), None);
}

#[test]
fn airplane_has_clear_space_below_both_wings() {
    use bhoo::{Color, SystemIcon, icons::system_icon_image};
    let image = system_icon_image(SystemIcon::Airplane, Color(255, 255, 255, 255));
    let alpha = |x: usize, y: usize| image.pixels()[(y * image.width() as usize + x) * 4 + 3];
    for y in 67..96 {
        for x in 0..28 {
            assert_eq!(
                (alpha(x, y), alpha(95 - x, y)),
                (0, 0),
                "stray coverage at {x},{y}"
            );
        }
    }
    for y in 0..96 {
        for x in 0..48 {
            assert!(
                alpha(x, y).abs_diff(alpha(95 - x, y)) <= 1,
                "asymmetric at {x},{y}"
            );
        }
    }
    assert_eq!(alpha(12, 56), 255);
}
