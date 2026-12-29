use super::*;

fn step(
    ui: &mut Ui,
    demo: &mut LauncherDemo,
    time: f64,
    pos: Option<[f32; 2]>,
    pressed: bool,
    released: bool,
    kind: PointerKind,
) {
    let mut gmail = String::new();
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 411.0,
        height: 846.0,
    };
    let input = Input {
        pointer: pos,
        pointer_kind: kind,
        pressed,
        released,
        time,
        ..Input::default()
    };
    ui.frame(input, bounds, 0.0, |f| {
        demo.show(f, 411.0, 846.0, input, &mut gmail);
    });
}

#[test]
fn slow_mo_notification_bar_scrub_and_collapse() {
    let mut ui = Ui::default();
    let mut demo = LauncherDemo::<NoopEmbeddedApps>::default();
    // Prime initial frame
    step(
        &mut ui,
        &mut demo,
        0.0,
        None,
        false,
        false,
        PointerKind::Mouse,
    );
    assert_eq!(demo.shade_stage, 0);

    // Each pull can traverse one shade stage.
    step(
        &mut ui,
        &mut demo,
        0.05,
        Some([200.0, 12.0]),
        true,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo,
        0.15,
        Some([200.0, 145.0]),
        false,
        false,
        PointerKind::Mouse,
    );
    let mid_s1 = demo.shade_anim.value;
    assert!(
        mid_s1 > 0.30 && mid_s1 < 0.70,
        "expected continuous slow-mo Stage 1 fraction, got {mid_s1}"
    );

    // Drag beyond the compact stage. The first gesture should stop there.
    step(
        &mut ui,
        &mut demo,
        0.35,
        Some([200.0, 440.0]),
        false,
        false,
        PointerKind::Mouse,
    );
    assert_eq!(demo.shade_anim.value, 1.0);

    // Drag BACK UP in slow-mo while still holding finger down!
    step(
        &mut ui,
        &mut demo,
        0.55,
        Some([200.0, 180.0]),
        false,
        false,
        PointerKind::Mouse,
    );
    assert!(
        (0.50..0.70).contains(&demo.shade_anim.value),
        "expected dragging back up to reverse slow-mo morph smoothly"
    );

    // Release at ~0.58 -> settles to Stage 1
    step(
        &mut ui,
        &mut demo,
        0.75,
        Some([200.0, 180.0]),
        false,
        true,
        PointerKind::Mouse,
    );
    assert_eq!(demo.shade_stage, 1);

    // Wait for settle
    for i in 1..=25 {
        step(
            &mut ui,
            &mut demo,
            0.75 + i as f64 * 0.02,
            None,
            false,
            false,
            PointerKind::Mouse,
        );
    }
    assert!((demo.shade_anim.value - 1.0).abs() < 0.02);

    // Drag down from ANYWHERE on open Stage 1 Shade body -> expands smoothly to Stage 2!
    step(
        &mut ui,
        &mut demo,
        1.40,
        Some([200.0, 110.0]),
        true,
        false,
        PointerKind::Touch,
    );
    step(
        &mut ui,
        &mut demo,
        1.44,
        Some([200.0, 360.0]),
        false,
        false,
        PointerKind::Touch,
    );
    // The full sheet follows the finger through the remaining screen height.
    assert!((1.35..1.45).contains(&demo.shade_anim.value));
    step(
        &mut ui,
        &mut demo,
        1.48,
        Some([200.0, 480.0]),
        false,
        true,
        PointerKind::Touch,
    );
    assert_eq!(demo.shade_stage, 2);

    // Settle to Stage 2
    for i in 1..=25 {
        step(
            &mut ui,
            &mut demo,
            1.48 + i as f64 * 0.02,
            None,
            false,
            false,
            PointerKind::Touch,
        );
    }
    assert!((demo.shade_anim.value - 2.0).abs() < 0.02);

    // Drag UP from open Stage 2 body -> smoothly retreats toward Stage 1!
    step(
        &mut ui,
        &mut demo,
        2.20,
        Some([200.0, 620.0]),
        true,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo,
        2.35,
        Some([200.0, 300.0]),
        false,
        false,
        PointerKind::Mouse,
    );
    assert!(demo.shade_anim.value > 1.0 && demo.shade_anim.value < 1.6);
    step(
        &mut ui,
        &mut demo,
        2.55,
        Some([200.0, 250.0]),
        false,
        true,
        PointerKind::Mouse,
    );
    assert_eq!(demo.shade_stage, 1);
}

#[test]
fn overview_drag_right_moves_older_cards_into_center_and_swipe_up_dismisses() {
    let mut ui = Ui::default();
    let mut demo = LauncherDemo::<NoopEmbeddedApps>::default();
    demo.set_capture_preset("overview");
    let initial_tasks = demo.tasks.len();
    step(
        &mut ui,
        &mut demo,
        0.0,
        None,
        false,
        false,
        PointerKind::Mouse,
    );
    assert_eq!(demo.overview_scroll, 0.0);

    // A moderate swipe moves one card. Faster flicks coast across multiple cards.
    step(
        &mut ui,
        &mut demo,
        0.05,
        Some([110.0, 420.0]),
        true,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo,
        0.22,
        Some([220.0, 420.0]),
        false,
        false,
        PointerKind::Mouse,
    );
    assert!(
        demo.overview_scroll > 80.0,
        "dragging RIGHT must increase overview_scroll, got {}",
        demo.overview_scroll
    );
    step(
        &mut ui,
        &mut demo,
        0.40,
        Some([340.0, 420.0]),
        false,
        true,
        PointerKind::Mouse,
    );
    for i in 1..=25 {
        step(
            &mut ui,
            &mut demo,
            0.40 + i as f64 * 0.02,
            None,
            false,
            false,
            PointerKind::Mouse,
        );
    }
    assert!(
        (demo.overview_scroll - demo.last_overview_step).abs() < 4.0,
        "expected snap to card 1 (~{}), got {}",
        demo.last_overview_step,
        demo.overview_scroll
    );

    // Vertical swipe UP on centered card dismisses it!
    step(
        &mut ui,
        &mut demo,
        1.00,
        Some([205.0, 450.0]),
        true,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo,
        1.05,
        Some([205.0, 360.0]),
        false,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo,
        1.10,
        Some([205.0, 220.0]),
        false,
        true,
        PointerKind::Mouse,
    );
    assert_eq!(demo.tasks.len(), initial_tasks);
    step(
        &mut ui,
        &mut demo,
        1.40,
        None,
        false,
        false,
        PointerKind::Mouse,
    );
    assert_eq!(demo.tasks.len(), initial_tasks - 1);
}

#[test]
fn app_drawer_continuous_swipe_up_from_dock_and_swipe_down_close() {
    let mut ui = Ui::default();
    let mut demo = LauncherDemo::<NoopEmbeddedApps>::default();
    step(
        &mut ui,
        &mut demo,
        0.0,
        None,
        false,
        false,
        PointerKind::Mouse,
    );

    // Swipe UP starting directly on Hotseat dock icon (y=775) -> scrubs drawer 1:1 without launching icon!
    step(
        &mut ui,
        &mut demo,
        0.05,
        Some([205.0, 775.0]),
        true,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo,
        0.15,
        Some([205.0, 560.0]),
        false,
        false,
        PointerKind::Mouse,
    );
    assert!(
        demo.drawer_anim.value > 0.35 && demo.drawer_anim.value < 0.75,
        "expected continuous drawer scrub, got {}",
        demo.drawer_anim.value
    );
    step(
        &mut ui,
        &mut demo,
        0.20,
        Some([205.0, 460.0]),
        false,
        true,
        PointerKind::Mouse,
    );
    assert!(demo.drawer_open);
    assert_eq!(demo.mode, ShellMode::Home); // Hotseat Contacts icon MUST NOT accidentally launch!

    for i in 1..=25 {
        step(
            &mut ui,
            &mut demo,
            0.20 + i as f64 * 0.02,
            None,
            false,
            false,
            PointerKind::Mouse,
        );
    }
    assert!((demo.drawer_anim.value - 1.0).abs() < 0.02);

    // Swipe DOWN from App Drawer -> scrubs back down & closes!
    step(
        &mut ui,
        &mut demo,
        1.00,
        Some([205.0, 120.0]),
        true,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo,
        1.08,
        Some([205.0, 420.0]),
        false,
        true,
        PointerKind::Mouse,
    );
    assert!(!demo.drawer_open);
}

#[test]
fn password_unlock_reveals_home_only_after_authentication() {
    let mut ui = Ui::default();
    let mut demo = LauncherDemo::<NoopEmbeddedApps>::default();
    demo.sys.anim_scale_idx = SystemState::ANIMATION_SCALES
        .iter()
        .position(|&scale| scale == 1.0)
        .unwrap();
    demo.set_capture_preset("lock_password");
    demo.sys.lock_secret = "test credential".into();
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 411.0,
        height: 846.0,
    };
    let mut gmail = String::new();
    let enter = KeyInput {
        key: Key::Enter,
        pressed: true,
        repeat: false,
        shift: false,
    };

    demo.lockscreen.entry = "incorrect".into();
    let input = Input {
        time: 0.1,
        key: Some(enter),
        ..Input::default()
    };
    ui.frame(input, bounds, 0.0, |f| {
        demo.show(f, bounds.width, bounds.height, input, &mut gmail);
    });
    assert!(demo.lockscreen.locked);
    assert!(!demo.lockscreen.is_unlocking());

    demo.lockscreen.entry = demo.sys.lock_secret.clone();
    demo.lockscreen.show_password = true;
    let input = Input { time: 0.2, ..input };
    let commands = ui.frame(input, bounds, 0.0, |f| {
        demo.show(f, bounds.width, bounds.height, input, &mut gmail);
    });
    assert!(!demo.lockscreen.locked);
    assert!(demo.lockscreen.is_unlocking());
    assert_eq!(demo.lockscreen.home_reveal_alpha(), 0.0);
    assert!(demo.lockscreen.entry.is_empty());
    assert!(!demo.lockscreen.show_password);
    assert!(!commands.iter().any(|command| matches!(command,
        DrawCommand::Text { text, .. } if &**text == "test credential")));

    step(
        &mut ui,
        &mut demo,
        0.42,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert!(demo.lockscreen.home_reveal_alpha() > 0.0);
    step(
        &mut ui,
        &mut demo,
        0.55,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert!(!demo.lockscreen.is_unlocking());
    assert_eq!(demo.lockscreen.home_reveal_alpha(), 1.0);
}

#[test]
fn fullscreen_wayland_shade_follows_the_swipe_over_the_app() {
    let mut ui = Ui::default();
    let mut demo = LauncherDemo::<NoopEmbeddedApps>::default();
    demo.set_active_wayland_app(Some(AppId::Clock));
    demo.wayland_surface_ready = true;
    let touch = PointerKind::Touch;
    step(
        &mut ui,
        &mut demo,
        0.0,
        Some([200.0, 8.0]),
        true,
        false,
        touch,
    );

    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 411.0,
        height: 846.0,
    };
    let input = Input {
        time: 0.1,
        pointer: Some([200.0, 160.0]),
        pointer_kind: touch,
        ..Input::default()
    };
    let commands = ui.frame(input, bounds, 0.0, |f| {
        demo.show(f, bounds.width, bounds.height, input, &mut String::new());
    });
    assert!(matches!(demo.gesture, ActiveGesture::ShadeScrub { .. }));
    assert!(demo.shade_anim.value > 0.0 && demo.shade_anim.value < 1.0);
    assert!(demo.shows_wayland_surface());
    assert!(!demo.is_wayland_passthrough());
    assert!(
        commands
            .iter()
            .any(|command| matches!(command, DrawCommand::Clear(Color(0, 0, 0, 0))))
    );

    let saved_frame = Image::rgba(2, 4, vec![255; 32]).unwrap();
    demo.wayland_shade_frame = Some(saved_frame.clone());
    let input = Input { time: 0.2, ..input };
    let commands = ui.frame(input, bounds, 0.0, |f| {
        demo.show(f, bounds.width, bounds.height, input, &mut String::new());
    });
    assert!(demo.shows_wayland_surface());
    assert!(!demo.composites_wayland_surface());
    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::Image { image, .. } if image.width() == 2 && image.height() == 4)));

    step(
        &mut ui,
        &mut demo,
        0.4,
        Some([200.0, 160.0]),
        false,
        true,
        touch,
    );
    assert_eq!(demo.shade_stage, 1);
    assert_eq!(demo.mode, ShellMode::Fullscreen(AppId::Clock));
    assert!(demo.shows_wayland_surface());
    demo.go_back(1.0);
    step(&mut ui, &mut demo, 4.0, None, false, false, touch);
    assert!(demo.is_wayland_passthrough());
    assert!(demo.composites_wayland_surface());
}

#[test]
fn desktop_changes_during_home_gesture_keep_the_closing_app_identity() {
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    demo.sys.anim_scale_idx = SystemState::ANIMATION_SCALES
        .iter()
        .position(|&s| s == 1.0)
        .unwrap();
    let id = "return.Shiraz.desktop";
    let app = freedesktop::parse_desktop_entry(
        id,
        std::path::Path::new("return.Shiraz.desktop"),
        "[Desktop Entry]\nType=Application\nName=Return\nExec=shiraz-launch org.example.Return\n",
        "",
        &[],
    )
    .unwrap();
    demo.set_native_compositor(true);
    demo.desktop_registry.apps = vec![app.clone()];
    demo.set_active_wayland_desktop(Some(id));
    demo.go_home_now(1.0);
    let mut next = demo.desktop_registry.clone();
    let mut added = app;
    added.id = "added.desktop".into();
    next.apps.insert(0, added);
    demo.apply_desktop_registry(next.clone());
    assert!(matches!(
        demo.app_transition,
        AppTransition::ClosingDesktop { idx: 1, .. }
    ));
    assert!(demo.tasks.contains(&TaskEntry::Desktop(1)));
    next.apps.pop();
    demo.apply_desktop_registry(next);
    assert!(matches!(demo.app_transition, AppTransition::None));
    assert!(!demo.tasks.contains(&TaskEntry::Desktop(1)));
}

#[test]
fn desktop_return_uses_the_wayland_frame_and_honors_reduced_motion() {
    let mut ui = Ui::default();
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    demo.sys.anim_scale_idx = SystemState::ANIMATION_SCALES
        .iter()
        .position(|&s| s == 1.0)
        .unwrap();
    let id = "org.example.Return.Shiraz.desktop";
    let app = freedesktop::parse_desktop_entry(
        id,
        std::path::Path::new("/tmp/org.example.Return.Shiraz.desktop"),
        "[Desktop Entry]\nType=Application\nName=Return\nExec=shiraz-launch org.example.Return\n",
        "",
        &["Wisp".into()],
    )
    .unwrap();
    let idx = demo.desktop_registry.apps.len();
    demo.desktop_registry.apps.push(app);
    demo.wayland_task_frames
        .insert(id.into(), Image::rgba(3, 5, vec![255; 60]).unwrap());
    let phone = Rect {
        x: 0.0,
        y: 0.0,
        width: 411.0,
        height: 846.0,
    };
    demo.last_phone_rect = phone;
    demo.set_active_wayland_desktop(Some(id));
    demo.go_home_now(1.0);
    assert!(
        matches!(demo.app_transition, AppTransition::ClosingDesktop {
        target_icon: None, idx: app, .. } if app == idx)
    );
    let input = Input {
        time: 1.1,
        ..Input::default()
    };
    let commands = ui.frame(input, phone, 0.0, |f| {
        demo.show(f, phone.width, phone.height, input, &mut String::new());
    });
    assert!(
        commands
            .iter()
            .any(|cmd| matches!(cmd, DrawCommand::Image { image, bounds, .. }
        if image.width() == 3 && image.height() == 5 && bounds.width < phone.width))
    );
    step(
        &mut ui,
        &mut demo,
        1.5,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert!(matches!(demo.app_transition, AppTransition::None));
    let shortcut = HomeApp::Desktop(id.into());
    demo.home_dock[0] = Some(shortcut.clone());
    demo.set_active_wayland_desktop(Some(id));
    demo.go_home_with_rect(Some((phone.inset(24.0), 22.0)), 2.0);
    assert!(demo.returning_desktop_icon(&shortcut));
    assert!(
        matches!(demo.app_transition, AppTransition::ClosingDesktop {
        from_rect, target_icon: Some(_), .. } if from_rect == phone.inset(24.0))
    );
    demo.remove_wayland_task(None, Some(id));
    assert!(!demo.wayland_task_frames.contains_key(id));
    assert!(demo.wayland_exit_frame.is_some());
    step(
        &mut ui,
        &mut demo,
        2.4,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert!(demo.wayland_exit_frame.is_none());
    demo.sys.anim_scale_idx = SystemState::ANIMATION_SCALES
        .iter()
        .position(|&s| s == 0.0)
        .unwrap();
    demo.set_active_wayland_desktop(Some(id));
    demo.go_home_now(2.5);
    assert!(matches!(demo.app_transition, AppTransition::None));
}

#[test]
fn wayland_activation_preserves_the_icon_launch_until_the_surface_is_ready() {
    let mut ui = Ui::default();
    let mut demo = LauncherDemo::<NoopEmbeddedApps>::default();
    demo.sys.anim_scale_idx = SystemState::ANIMATION_SCALES
        .iter()
        .position(|&scale| scale == 1.0)
        .unwrap();
    let id = "org.example.Window.desktop";
    let desktop = freedesktop::parse_desktop_entry(
        id,
        std::path::Path::new("/tmp/org.example.Window.desktop"),
        "[Desktop Entry]\nType=Application\nName=Window\nExec=window\n",
        "",
        &["Wisp".into()],
    )
    .expect("valid desktop entry");
    demo.desktop_registry.apps.push(desktop);
    let icon = Rect {
        x: 16.0,
        y: 100.0,
        width: 48.0,
        height: 48.0,
    };

    demo.open_desktop_app_from(0, None, Some(icon), false, 0.0);
    demo.set_active_wayland_desktop(Some(id));
    demo.wayland_surface_ready = true;
    assert!(
        matches!(demo.app_transition, AppTransition::OpeningDesktop {
        origin, from_icon: true, .. } if origin == icon)
    );
    assert!(!demo.is_wayland_passthrough());
    step(
        &mut ui,
        &mut demo,
        0.2,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert!(!demo.is_wayland_passthrough());
    step(
        &mut ui,
        &mut demo,
        0.4,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert!(demo.is_wayland_passthrough());

    demo.wayland_task_frames.insert(
        id.to_owned(),
        Image::rgba(1, 1, vec![1, 2, 3, 255]).unwrap(),
    );
    demo.open_desktop_app(0, 1.0);
    assert!(demo.wayland_launch_frame.is_some());
    demo.set_active_wayland_desktop(Some(id));
    step(
        &mut ui,
        &mut demo,
        1.4,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert!(matches!(demo.app_transition, AppTransition::None));
    assert!(!demo.is_wayland_passthrough());
    demo.wayland_surface_ready = true;
    assert!(demo.is_wayland_passthrough());

    demo.sys.nav_mode = NavMode::Gestural;
    let touch = PointerKind::Touch;
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 411.0,
        height: 846.0,
    };
    let input = Input {
        time: 1.5,
        ..Input::default()
    };
    let commands = ui.frame(input, bounds, 0.0, |f| {
        demo.show(f, bounds.width, bounds.height, input, &mut String::new());
    });
    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::RoundedRect { bounds, .. } if bounds.width == 108.0 && bounds.height == 4.0)));

    step(
        &mut ui,
        &mut demo,
        1.6,
        Some([200.0, 835.0]),
        true,
        false,
        touch,
    );
    step(
        &mut ui,
        &mut demo,
        1.7,
        Some([200.0, 620.0]),
        false,
        false,
        touch,
    );
    step(
        &mut ui,
        &mut demo,
        2.0,
        Some([200.0, 620.0]),
        false,
        true,
        touch,
    );
    assert_eq!(demo.mode, ShellMode::Overview);
}

#[test]
fn tapping_recents_background_slides_the_card_away_to_home() {
    let mut ui = Ui::default();
    let mut demo = LauncherDemo::<NoopEmbeddedApps>::default();
    demo.sys.anim_scale_idx = SystemState::ANIMATION_SCALES
        .iter()
        .position(|&scale| scale == 1.0)
        .unwrap();
    demo.tasks = vec![TaskEntry::Single(AppId::Settings)];
    demo.mode = ShellMode::Overview;
    demo.overview_anim.snap(1.0);
    let touch = PointerKind::Touch;

    step(&mut ui, &mut demo, 0.0, None, false, false, touch);
    let initial_card = demo.last_overview_cards[0].1;
    step(
        &mut ui,
        &mut demo,
        0.1,
        Some([34.0, 260.0]),
        true,
        false,
        touch,
    );
    step(
        &mut ui,
        &mut demo,
        0.15,
        Some([34.0, 260.0]),
        false,
        true,
        touch,
    );
    assert_eq!(demo.mode, ShellMode::Home);
    assert!(demo.overview_exiting);
    assert_eq!(demo.tasks, vec![TaskEntry::Single(AppId::Settings)]);

    step(&mut ui, &mut demo, 0.20, None, false, false, touch);
    let moving_card = demo.last_overview_cards[0].1;
    assert!(moving_card.x < initial_card.x);
    assert_eq!(moving_card.y, initial_card.y);
    assert_eq!(moving_card.width, initial_card.width);
    assert_eq!(moving_card.height, initial_card.height);

    step(&mut ui, &mut demo, 0.45, None, false, false, touch);
    assert!(!demo.overview_exiting);
    assert!(demo.last_overview_cards.is_empty());

    demo.open_overview(0.5);
    step(&mut ui, &mut demo, 0.9, None, false, false, touch);
    step(
        &mut ui,
        &mut demo,
        1.0,
        Some([200.0, 260.0]),
        true,
        false,
        touch,
    );
    step(
        &mut ui,
        &mut demo,
        1.05,
        Some([200.0, 260.0]),
        false,
        true,
        touch,
    );
    assert_eq!(demo.mode, ShellMode::Fullscreen(AppId::Settings));
    assert!(!demo.overview_exiting);
}

#[test]
fn home_bottom_swipe_previews_and_opens_empty_recents() {
    let mut ui = Ui::default();
    let mut demo = LauncherDemo::<NoopEmbeddedApps>::default();
    demo.tasks.clear();
    demo.sys.nav_mode = NavMode::Gestural;
    let touch = PointerKind::Touch;

    step(
        &mut ui,
        &mut demo,
        0.0,
        Some([200.0, 836.0]),
        true,
        false,
        touch,
    );
    step(
        &mut ui,
        &mut demo,
        0.1,
        Some([200.0, 665.0]),
        false,
        false,
        touch,
    );
    let preview = demo.overview_anim.value;
    assert!(preview > 0.0 && preview < 1.0);
    assert_eq!(demo.mode, ShellMode::Home);
    assert_eq!(demo.drawer_anim.value, 0.0);

    step(
        &mut ui,
        &mut demo,
        0.4,
        Some([200.0, 665.0]),
        false,
        true,
        touch,
    );
    assert_eq!(demo.mode, ShellMode::Overview);
    assert_eq!(demo.overview_anim.value, preview);
    assert_eq!(demo.overview_anim.target, 1.0);
    step(&mut ui, &mut demo, 4.0, None, false, false, touch);
    assert_eq!(demo.overview_anim.value, 1.0);

    demo.go_home(4.1);
    step(&mut ui, &mut demo, 4.1, None, false, false, touch);
    step(&mut ui, &mut demo, 7.0, None, false, false, touch);
    assert_eq!(demo.mode, ShellMode::Home);
    assert_eq!(demo.overview_anim.value, 0.0);
}

#[test]
fn compact_quick_settings_rows_shrink_without_overlapping() {
    let mut ui = Ui::default();
    let mut demo = LauncherDemo::<NoopEmbeddedApps>::default();
    demo.set_capture_preset("shade");
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 411.0,
        height: 846.0,
    };
    let input = Input::default();
    let mut gmail = String::new();
    let mut rows = |stage| {
        demo.shade_anim.snap(stage);
        ui.frame(input, bounds, 0.0, |f| {
            demo.show(f, bounds.width, bounds.height, input, &mut gmail);
        })
        .into_iter()
        .filter_map(|command| match command {
            DrawCommand::RoundedRect {
                bounds: tile,
                radius,
                ..
            } if tile.x == 16.0 && tile.width == (bounds.width - 40.0) * 0.5 && radius > 0.0 => {
                Some(tile)
            }
            _ => None,
        })
        .collect::<Vec<_>>()
    };
    let full = rows(1.0);
    let mid = rows(0.65);
    assert_eq!(full.len(), 2);
    assert_eq!(mid.len(), 2);
    assert!(mid[0].height < full[0].height && mid[1].height < full[1].height);
    assert_eq!(mid[0].height, mid[1].height);
    assert!(mid[0].y + mid[0].height < mid[1].y);

    let late = rows(0.42);
    assert_eq!(late.len(), 1);
    assert_eq!(late[0].height, QS_MIN_TILE_HEIGHT);
    assert!(rows(0.28).is_empty());
}

#[test]
fn first_notification_pull_moves_the_rounded_edge_with_the_finger() {
    let mut ui = Ui::default();
    let mut demo = LauncherDemo::<NoopEmbeddedApps>::default();
    let backdrop = demo.sys.palette().qs_backdrop;
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 411.0,
        height: 846.0,
    };
    let mut gmail = String::new();
    let touch = PointerKind::Touch;
    step(
        &mut ui,
        &mut demo,
        0.0,
        Some([200.0, 8.0]),
        true,
        false,
        touch,
    );

    let mut edge = |time, y| {
        let input = Input {
            time,
            pointer: Some([200.0, y]),
            pointer_kind: touch,
            ..Input::default()
        };
        let commands = ui.frame(input, bounds, 0.0, |f| {
            demo.show(f, bounds.width, bounds.height, input, &mut gmail);
        });
        let cap = commands
            .iter()
            .find_map(|command| match command {
                DrawCommand::RoundedRect {
                    bounds: rect,
                    color,
                    ..
                } if rect.y == bounds.y && rect.width == bounds.width && *color == backdrop => {
                    Some(rect.height)
                }
                _ => None,
            })
            .expect("opaque top panel");
        // The backdrop overlaps the sheet by one pixel to avoid a hairline.
        let edge = cap - 1.0;
        let tint = commands
            .iter()
            .find_map(|command| match command {
                DrawCommand::RoundedRect {
                    bounds: rect,
                    color,
                    ..
                } if rect.y == edge && rect.width == bounds.width => Some(color.3),
                _ => None,
            })
            .expect("tint only below the panel");
        assert!(commands.iter().any(|command| matches!(command,
            DrawCommand::Image { bounds, .. } if bounds.x == 0.0 && bounds.y == edge)));
        (edge, tint)
    };
    let (early_edge, early_tint) = edge(0.1, 42.0);
    let (later_edge, later_tint) = edge(0.2, 105.0);
    let (returned_edge, returned_tint) = edge(0.3, 42.0);
    assert!(later_edge > early_edge && later_tint > early_tint && later_tint < 255);
    assert_eq!((early_edge, early_tint), (returned_edge, returned_tint));
}

#[test]
fn opening_notification_shade_bounces_and_settles_the_sheet() {
    let mut ui = Ui::default();
    let mut demo = LauncherDemo::<NoopEmbeddedApps>::default();
    demo.sys.anim_scale_idx = SystemState::ANIMATION_SCALES
        .iter()
        .position(|&scale| scale == 1.0)
        .unwrap();
    // The drag can already have reached the compact position when it releases.
    demo.shade_anim.snap(1.0);
    demo.settle_shade(1, 0.0);
    let touch = PointerKind::Touch;

    step(&mut ui, &mut demo, 0.0, None, false, false, touch);
    let rest_y = demo.last_notif_container.y;
    assert!(rest_y > 0.0);
    step(&mut ui, &mut demo, 0.08, None, false, false, touch);
    assert!((demo.last_notif_container.y - rest_y - 4.0).abs() < 0.01);
    step(&mut ui, &mut demo, 0.16, None, false, false, touch);
    assert_eq!(demo.last_notif_container.y, rest_y);
    assert_eq!(demo.shade_anim.value, 1.0);
}

#[test]
fn brightness_controls_fade_until_compact_shade() {
    let mut ui = Ui::default();
    let mut demo = LauncherDemo::<NoopEmbeddedApps>::default();
    demo.set_capture_preset("qs");
    demo.sys.auto_brightness = true;
    let p = demo.sys.palette();
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 411.0,
        height: 846.0,
    };
    let input = Input::default();
    let mut gmail = String::new();
    let mut paint_opacities = |stage| {
        demo.shade_anim.snap(stage);
        let commands = ui.frame(input, bounds, 0.0, |f| {
            demo.show(f, bounds.width, bounds.height, input, &mut gmail);
        });
        let mut fill = 0;
        let mut auto = 0;
        for command in commands {
            if let DrawCommand::RoundedRect { bounds, color, .. } = command
                && bounds.y < 100.0
                && bounds.height < 12.0
            {
                if bounds.x == 16.0
                    && color == Color(p.primary.0, p.primary.1, p.primary.2, color.3)
                {
                    fill = color.3;
                }
                if bounds.x > 350.0
                    && color
                        == Color(
                            p.primary_container.0,
                            p.primary_container.1,
                            p.primary_container.2,
                            color.3,
                        )
                {
                    auto = color.3;
                }
            }
        }
        (fill, auto)
    };
    let (fill_early, auto_early) = paint_opacities(1.40);
    let (fill_late, auto_late) = paint_opacities(1.32);
    assert!(0 < fill_late && fill_late < fill_early);
    assert!(0 < auto_late && auto_late < auto_early);
    assert_eq!(paint_opacities(1.0), (0, 0));
}

#[test]
fn notification_sheet_tracks_upward_swipe_distance() {
    let mut ui = Ui::default();
    let mut demo = LauncherDemo::<NoopEmbeddedApps>::default();
    demo.set_capture_preset("qs");
    let touch = PointerKind::Touch;

    step(&mut ui, &mut demo, 0.0, None, false, false, touch);
    step(
        &mut ui,
        &mut demo,
        0.1,
        Some([200.0, 790.0]),
        true,
        false,
        touch,
    );
    step(
        &mut ui,
        &mut demo,
        0.2,
        Some([200.0, 400.0]),
        false,
        false,
        touch,
    );
    let sheet_y = demo.last_notif_container.y;
    assert!(demo.last_notif_container.width > 0.0);

    step(
        &mut ui,
        &mut demo,
        0.3,
        Some([200.0, 330.0]),
        false,
        false,
        touch,
    );
    assert!((sheet_y - demo.last_notif_container.y - 70.0).abs() < 0.01);

    step(
        &mut ui,
        &mut demo,
        0.4,
        Some([200.0, 292.0]),
        false,
        false,
        touch,
    );
    assert!((sheet_y - demo.last_notif_container.y - 108.0).abs() < 0.01);
}

#[test]
fn expanded_quick_settings_reopens_on_first_page() {
    let mut ui = Ui::default();
    let mut demo = LauncherDemo::<NoopEmbeddedApps>::default();
    demo.sys.anim_scale_idx = SystemState::ANIMATION_SCALES
        .iter()
        .position(|&scale| scale == 1.0)
        .unwrap();
    demo.set_capture_preset("qs");
    demo.qs_page = 1;
    demo.qs_page_anim.snap(1.0);

    demo.go_back(0.0);
    step(
        &mut ui,
        &mut demo,
        0.0,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert_eq!(demo.qs_page, 1);

    step(
        &mut ui,
        &mut demo,
        3.0,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert_eq!(demo.shade_stage, 1);
    assert_eq!(demo.qs_page, 0);
    assert_eq!(demo.qs_page_anim.value, 0.0);

    demo.tap_shade_header(3.0);
    step(
        &mut ui,
        &mut demo,
        6.0,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert_eq!(demo.shade_anim.value, 2.0);
    assert_eq!(demo.qs_page, 0);
    assert_eq!(demo.qs_page_anim.value, 0.0);
}

#[test]
fn qs_page_horizontal_swipe_and_notification_swipe_to_dismiss() {
    let mut ui = Ui::default();
    let mut demo = LauncherDemo::<NoopEmbeddedApps>::default();
    // Test QS Page 1 -> Page 2 swipe
    demo.set_capture_preset("qs");
    step(
        &mut ui,
        &mut demo,
        0.0,
        None,
        false,
        false,
        PointerKind::Mouse,
    );
    assert_eq!(demo.qs_page, 0);

    step(
        &mut ui,
        &mut demo,
        0.05,
        Some([340.0, 320.0]),
        true,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo,
        0.12,
        Some([140.0, 320.0]),
        false,
        false,
        PointerKind::Mouse,
    );
    assert!(demo.qs_page_anim.value > 0.35);
    step(
        &mut ui,
        &mut demo,
        0.16,
        Some([80.0, 320.0]),
        false,
        true,
        PointerKind::Mouse,
    );
    assert_eq!(demo.qs_page, 1);

    // Test Notification horizontal swipe-to-dismiss: smooth fly-off + lower-card collapse!
    let mut demo2 = LauncherDemo::<NoopEmbeddedApps>::default();
    demo2.set_capture_preset("shade");
    step(
        &mut ui,
        &mut demo2,
        1.0,
        None,
        false,
        false,
        PointerKind::Mouse,
    );
    let before = demo2.notifications.len();
    let first_card = demo2.last_notif_rects[0].2;
    let cy = first_card.y + first_card.height * 0.5;
    // Slow partial swipe (<30% width, low velocity) springs smoothly back to 0 without dismissing
    step(
        &mut ui,
        &mut demo2,
        1.02,
        Some([80.0, cy]),
        true,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo2,
        1.24,
        Some([138.0, cy]),
        false,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo2,
        1.32,
        Some([140.0, cy]),
        false,
        true,
        PointerKind::Mouse,
    );
    assert!(!demo2.notifications[0].dismissing);
    for i in 1..=15 {
        step(
            &mut ui,
            &mut demo2,
            1.32 + i as f64 * 0.02,
            None,
            false,
            false,
            PointerKind::Mouse,
        );
    }
    assert!(demo2.notifications[0].swipe_anim.value.abs() < 1.0);
    // Full swipe (>30%) enters smooth dismissing collapse and removes item upon completion!
    step(
        &mut ui,
        &mut demo2,
        1.80,
        Some([80.0, cy]),
        true,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo2,
        1.87,
        Some([280.0, cy]),
        false,
        true,
        PointerKind::Mouse,
    );
    assert!(demo2.notifications[0].dismissing);
    // Swipe-out takes up to 240 ms, followed by 360 ms of list reflow.
    for i in 1..=31 {
        step(
            &mut ui,
            &mut demo2,
            1.87 + i as f64 * 0.02,
            None,
            false,
            false,
            PointerKind::Mouse,
        );
    }
    assert_eq!(demo2.notifications.len(), before - 1);
}

#[test]
fn qs_edit_pencil_opens_circular_reveal_and_reorders_tiles() {
    let mut ui = Ui::default();
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    demo.set_capture_preset("qs");
    step(
        &mut ui,
        &mut demo,
        0.0,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert!(demo.last_qs_edit_btn.width >= 40.0);
    let cx = demo.last_qs_edit_btn.x + demo.last_qs_edit_btn.width * 0.5;
    let cy = demo.last_qs_edit_btn.y + demo.last_qs_edit_btn.height * 0.5;
    // Tapping Pencil opens QS Edit with a 450ms circular reveal (never intercepted by EdgeBack!)
    step(
        &mut ui,
        &mut demo,
        0.05,
        Some([cx, cy]),
        true,
        false,
        PointerKind::Touch,
    );
    step(
        &mut ui,
        &mut demo,
        0.10,
        Some([cx, cy]),
        false,
        true,
        PointerKind::Touch,
    );
    assert!(demo.qs_edit_open);
    step(
        &mut ui,
        &mut demo,
        0.24,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert!(demo.qs_edit_anim.value > 0.20 && demo.qs_edit_anim.value < 0.98);
    step(
        &mut ui,
        &mut demo,
        0.56,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert!((demo.qs_edit_anim.value - 1.0).abs() < 0.02);
    // Back collapses circular reveal smoothly back to 0!
    demo.go_back(0.60);
    assert!(!demo.qs_edit_open);
    step(
        &mut ui,
        &mut demo,
        0.79,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert!(demo.qs_edit_anim.value > 0.02 && demo.qs_edit_anim.value < 0.98);
    step(
        &mut ui,
        &mut demo,
        1.06,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert!(demo.qs_edit_anim.value < 0.02);
}

#[test]
fn client_recents_follow_content_bounds_for_desktop_and_builtin_tasks() {
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    let desktop = freedesktop::parse_desktop_entry(
        "org.example.App.desktop", std::path::Path::new("/test/org.example.App.desktop"),
        "[Desktop Entry]\nType=Application\nName=App\nExec=example\n", "C", &[],
    ).unwrap();
    let desktop_id=desktop.id.clone();
    demo.desktop_registry.apps=vec![desktop];
    let slot=Rect{x:12.,y:19.,width:200.,height:416.};
    for (task, id) in [(TaskEntry::Desktop(0),desktop_id.as_str()),
            (TaskEntry::Single(AppId::DeltaChat),AppId::DeltaChat.package())] {
        assert_eq!(demo.overview_client_rect(task,slot),slot);
        for (w,h) in [(80,153),(120,72),(40,120)] {
            demo.wayland_task_frames.insert(id.to_owned(),
                Image::rgba(w,h,vec![120; (w*h*4) as usize]).unwrap());
            let actual=demo.overview_client_rect(task,slot);
            assert!((actual.height/actual.width - h as f32/w as f32).abs()<0.0001);
            assert!((actual.x+actual.width*0.5-112.).abs()<0.001);
            assert!((actual.y+actual.height*0.5-227.).abs()<0.001);
            assert!(actual.width<=slot.width+0.001 && actual.height<=slot.height+0.001);
            assert!((slot.width-actual.width).abs()<0.001 || (slot.height-actual.height).abs()<0.001);
        }
    }
}

#[test]
fn overview_card_phone_aspect_ratio_and_swipe_up_hold_morph() {
    let mut ui = Ui::default();
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    demo.open_app(AppId::Clock, 0.0);
    step(
        &mut ui,
        &mut demo,
        0.50,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    // Bottom pill swipe up and hold -> enters Overview with overview_enter_from morph!
    step(
        &mut ui,
        &mut demo,
        0.55,
        Some([205.0, 836.0]),
        true,
        false,
        PointerKind::Touch,
    );
    step(
        &mut ui,
        &mut demo,
        0.65,
        Some([205.0, 680.0]),
        false,
        false,
        PointerKind::Touch,
    );
    step(
        &mut ui,
        &mut demo,
        0.85,
        Some([205.0, 678.0]),
        false,
        false,
        PointerKind::Touch,
    );
    step(
        &mut ui,
        &mut demo,
        0.90,
        Some([205.0, 678.0]),
        false,
        true,
        PointerKind::Touch,
    );
    assert_eq!(demo.mode, ShellMode::Overview);
    assert!(demo.overview_enter_from.is_some());
    for i in 1..=20 {
        step(
            &mut ui,
            &mut demo,
            0.90 + i as f64 * 0.02,
            None,
            false,
            false,
            PointerKind::Touch,
        );
    }
    assert!((demo.overview_anim.value - 1.0).abs() < 0.02);
    let (_, card0) = demo.last_overview_cards[0];
    let ratio = card0.height / card0.width;
    // Phone aspect ratio is 846/411 = 2.058; card height must closely match phone proportions!
    assert!(
        ratio > 1.85 && ratio < 2.15,
        "Overview card must match phone aspect ratio (~2.06), got {ratio:.2} ({}x{})",
        card0.width,
        card0.height
    );
}

#[test]
fn settings_home_scroll_and_desktop_bezel_render_cleanly() {
    let mut ui = Ui::default();
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    demo.set_capture_preset("settings_scrolled");
    let mut gmail = String::new();
    // Exercise desktop 1280x860 viewport (rounded bezel mask path) + scrolled Settings Home!
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 1280.0,
        height: 860.0,
    };
    let input = Input {
        time: 0.1,
        ..Input::default()
    };
    ui.frame(input, bounds, 0.0, |f| {
        demo.show(f, 1280.0, 860.0, input, &mut gmail);
    });
    assert_eq!(demo.mode, ShellMode::Fullscreen(AppId::Settings));
    assert!(demo.last_phone_rect.x > 300.0);
    assert!((demo.last_phone_rect.width - 411.0).abs() < 1.0);
}

#[test]
fn home_icon_long_press_drag_repositions_on_grid_and_nav_pill_gestures() {
    // Box LauncherDemo in debug unit tests so thread stack stays small
    let mut ui = Ui::default();
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    step(
        &mut ui,
        &mut demo,
        0.0,
        None,
        false,
        false,
        PointerKind::Mouse,
    );
    let (_, _, [cx, cy]) = demo.last_home_icon_rects[0];

    // Long-press ArcaneChat icon (0.40s) then drag to cell (3, 2)
    step(
        &mut ui,
        &mut demo,
        0.05,
        Some([cx, cy]),
        true,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo,
        0.48,
        Some([cx, cy]),
        false,
        false,
        PointerKind::Mouse,
    );
    assert!(matches!(demo.home_popup, HomePopup::AppShortcuts { .. }));
    let target_x = demo.last_ws_rect.x + demo.last_ws_rect.width * 0.70; // col 3
    let target_y = demo.last_ws_rect.y + demo.last_ws_rect.height * 0.50; // row 2
    step(
        &mut ui,
        &mut demo,
        0.56,
        Some([target_x, target_y]),
        false,
        false,
        PointerKind::Mouse,
    );
    assert!(matches!(demo.gesture, ActiveGesture::HomeIconDrag { .. }));
    step(
        &mut ui,
        &mut demo,
        0.64,
        Some([target_x, target_y]),
        false,
        true,
        PointerKind::Mouse,
    );
    assert_eq!((demo.home_icons[0].0, demo.home_icons[0].1), (3, 2));

    // Bottom gesture pill: open Clock (lightweight app for debug stack), drag up & hold -> Overview
    demo.open_app(AppId::Clock, 1.0);
    step(
        &mut ui,
        &mut demo,
        1.5,
        None,
        false,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo,
        1.55,
        Some([205.0, 836.0]),
        true,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo,
        1.65,
        Some([205.0, 720.0]),
        false,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo,
        1.85,
        Some([205.0, 718.0]),
        false,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo,
        1.90,
        Some([205.0, 718.0]),
        false,
        true,
        PointerKind::Mouse,
    );
    assert_eq!(demo.mode, ShellMode::Overview);
}

#[test]
fn edge_back_gesture_pops_settings_and_returns_app_to_icon() {
    let mut ui = Ui::default();
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    step(
        &mut ui,
        &mut demo,
        0.0,
        None,
        false,
        false,
        PointerKind::Mouse,
    );

    // Open Settings -> Display subpage, then swipe from RIGHT edge to pop Display -> Home
    demo.open_app(AppId::Settings, 0.1);
    demo.settings_app
        .navigate(settings::SettingsPage::Display, 0.2);
    step(
        &mut ui,
        &mut demo,
        0.7,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert_eq!(
        demo.settings_app.current_page(),
        settings::SettingsPage::Display
    );

    // Right-edge inward drag (x: 406 -> 332, pull = 74dp >= 44dp commit)
    step(
        &mut ui,
        &mut demo,
        0.80,
        Some([406.0, 420.0]),
        true,
        false,
        PointerKind::Touch,
    );
    step(
        &mut ui,
        &mut demo,
        0.88,
        Some([332.0, 420.0]),
        false,
        false,
        PointerKind::Touch,
    );
    assert!(matches!(
        demo.gesture,
        ActiveGesture::EdgeBack {
            right_edge: true,
            ..
        }
    ));
    step(
        &mut ui,
        &mut demo,
        0.94,
        Some([332.0, 420.0]),
        false,
        true,
        PointerKind::Touch,
    );
    assert_eq!(demo.mode, ShellMode::Fullscreen(AppId::Settings));
    assert_eq!(
        demo.settings_app.current_page(),
        settings::SettingsPage::Home
    );

    // Open Phone (in Dock) and swipe from LEFT edge -> Predictive Back + Return-to-Icon Close!
    demo.open_app(AppId::Phone, 1.0);
    step(
        &mut ui,
        &mut demo,
        1.5,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    step(
        &mut ui,
        &mut demo,
        1.60,
        Some([5.0, 440.0]),
        true,
        false,
        PointerKind::Touch,
    );
    step(
        &mut ui,
        &mut demo,
        1.70,
        Some([92.0, 445.0]),
        false,
        false,
        PointerKind::Touch,
    );
    assert!(matches!(
        demo.gesture,
        ActiveGesture::EdgeBack {
            right_edge: false,
            ..
        }
    ));
    step(
        &mut ui,
        &mut demo,
        1.75,
        Some([92.0, 445.0]),
        false,
        true,
        PointerKind::Touch,
    );
    assert_eq!(demo.mode, ShellMode::Home);
    assert!(matches!(
        demo.app_transition,
        AppTransition::Closing {
            app: AppId::Phone,
            target_icon: Some(_),
            ..
        }
    ));
}

#[test]
fn app_open_from_dock_and_close_returning_to_icon_rect() {
    let mut ui = Ui::default();
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    step(
        &mut ui,
        &mut demo,
        0.0,
        None,
        false,
        false,
        PointerKind::Mouse,
    );

    // Tap Phone icon in Hotseat Dock (index 0 of 5)
    let (_, dock_cell) = demo.last_dock_icon_rects[0];
    let cx = dock_cell.x + dock_cell.width * 0.5;
    let cy = dock_cell.y + dock_cell.height * 0.5;
    step(
        &mut ui,
        &mut demo,
        0.10,
        Some([cx, cy]),
        true,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo,
        0.15,
        Some([cx, cy]),
        false,
        true,
        PointerKind::Mouse,
    );
    assert_eq!(demo.mode, ShellMode::Fullscreen(AppId::Phone));
    assert!(matches!(
        demo.app_transition,
        AppTransition::Opening {
            app: AppId::Phone,
            from_icon: true,
            from_shade: false,
            ..
        }
    ));
    // Mid-open and settle
    step(
        &mut ui,
        &mut demo,
        0.28,
        None,
        false,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo,
        0.65,
        None,
        false,
        false,
        PointerKind::Mouse,
    );
    assert!(matches!(demo.app_transition, AppTransition::None));

    // Exit to Home -> Return-to-Icon Closing animation targeting Phone's Dock icon!
    demo.go_home(0.80);
    assert_eq!(demo.mode, ShellMode::Home);
    let expected_dock = demo
        .find_home_or_dock_icon_rect(AppId::Phone, demo.last_phone_rect, 31.0, 24.0)
        .expect("Phone dock icon rect");
    match demo.app_transition {
        AppTransition::Closing {
            app: AppId::Phone,
            target_icon: Some(t),
            ..
        } => {
            assert!((t.x - expected_dock.x).abs() < 1.0);
            assert!((t.y - expected_dock.y).abs() < 1.0);
        }
        other => panic!("expected Closing->Dock icon transition, got {other:?}"),
    }
    // Step through mid-close and completion
    step(
        &mut ui,
        &mut demo,
        0.96,
        None,
        false,
        false,
        PointerKind::Mouse,
    );
    step(
        &mut ui,
        &mut demo,
        1.30,
        None,
        false,
        false,
        PointerKind::Mouse,
    );
    assert!(matches!(demo.app_transition, AppTransition::None));
}

#[test]
fn settings_search_page_and_notification_tap_launch_animation() {
    let mut ui = Ui::default();
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    demo.set_capture_preset("settings_search_results");
    step(
        &mut ui,
        &mut demo,
        0.0,
        None,
        false,
        false,
        PointerKind::Mouse,
    );
    assert_eq!(
        demo.settings_app.current_page(),
        settings::SettingsPage::Search
    );
    // Back exits Settings Search -> Settings Home
    demo.go_back(0.2);
    assert_eq!(
        demo.settings_app.current_page(),
        settings::SettingsPage::Home
    );

    // Notification Shade: tap F-Droid card -> full-card ripple + expanding card launch over shade!
    let mut demo2 = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    demo2.set_capture_preset("shade");
    step(
        &mut ui,
        &mut demo2,
        0.0,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    let first_card = demo2.last_notif_rects[0].2;
    let tx = first_card.x + 80.0;
    let ty = first_card.y + 30.0;
    step(
        &mut ui,
        &mut demo2,
        0.10,
        Some([tx, ty]),
        true,
        false,
        PointerKind::Touch,
    );
    assert!(demo2.notifications[0].ripple.is_some());
    step(
        &mut ui,
        &mut demo2,
        0.16,
        Some([tx, ty]),
        false,
        true,
        PointerKind::Touch,
    );
    assert!(matches!(
        demo2.app_transition,
        AppTransition::Opening {
            from_shade: true,
            ..
        }
    ));
    // Shade remains visible during NotificationLaunchAnimator and clears upon completion!
    step(
        &mut ui,
        &mut demo2,
        0.28,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert_eq!(demo2.shade_stage, 1);
    step(
        &mut ui,
        &mut demo2,
        0.65,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert!(matches!(demo2.app_transition, AppTransition::None));
    assert_eq!(demo2.shade_stage, 0);
}

#[test]
fn settings_about_phone_top_and_bottom_edge_stretch_overscroll() {
    let mut ui = Ui::default();
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    demo.open_app(AppId::Settings, 0.0);
    demo.settings_app
        .set_subpage_preview(settings::SettingsPage::About, 0.0);
    step(
        &mut ui,
        &mut demo,
        0.5,
        None,
        false,
        false,
        PointerKind::Touch,
    );

    // Pull DOWN at very top of About phone -> positive TOP stretch (> 1.04) & recoil back to 1.0!
    step(
        &mut ui,
        &mut demo,
        0.55,
        Some([200.0, 260.0]),
        true,
        false,
        PointerKind::Touch,
    );
    step(
        &mut ui,
        &mut demo,
        0.70,
        Some([200.0, 580.0]),
        false,
        false,
        PointerKind::Touch,
    );
    let (st_top, sign_top) = demo.target_stretch(ScrollTarget::Settings);
    assert!(
        st_top > 1.04 && sign_top > 0.0,
        "expected top EdgeStretch > 1.04, got ({st_top}, {sign_top})"
    );
    step(
        &mut ui,
        &mut demo,
        0.75,
        Some([200.0, 580.0]),
        false,
        true,
        PointerKind::Touch,
    );
    for i in 1..=35 {
        step(
            &mut ui,
            &mut demo,
            0.75 + i as f64 * 0.02,
            None,
            false,
            false,
            PointerKind::Touch,
        );
    }
    assert_eq!(demo.target_stretch(ScrollTarget::Settings), (1.0, 0.0));

    // Scroll to bottom of About phone, then pull UP -> negative BOTTOM stretch (> 1.04) & recoil!
    let max_s = demo.settings_app.scroll_state_mut().1;
    assert!(
        max_s > 80.0,
        "About phone should be scrollable, max_s={max_s}"
    );
    demo.settings_app
        .set_subpage_preview(settings::SettingsPage::About, max_s);
    step(
        &mut ui,
        &mut demo,
        1.6,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    step(
        &mut ui,
        &mut demo,
        1.65,
        Some([200.0, 620.0]),
        true,
        false,
        PointerKind::Touch,
    );
    step(
        &mut ui,
        &mut demo,
        1.80,
        Some([200.0, 280.0]),
        false,
        false,
        PointerKind::Touch,
    );
    let (st_bot, sign_bot) = demo.target_stretch(ScrollTarget::Settings);
    assert!(
        st_bot > 1.04 && sign_bot < 0.0,
        "expected bottom EdgeStretch > 1.04, got ({st_bot}, {sign_bot})"
    );
    step(
        &mut ui,
        &mut demo,
        1.85,
        Some([200.0, 280.0]),
        false,
        true,
        PointerKind::Touch,
    );
    for i in 1..=35 {
        step(
            &mut ui,
            &mut demo,
            1.85 + i as f64 * 0.02,
            None,
            false,
            false,
            PointerKind::Touch,
        );
    }
    assert_eq!(demo.target_stretch(ScrollTarget::Settings), (1.0, 0.0));
}

#[test]
fn settings_one_second_hold_then_drag_down_shows_ripple_without_selecting() {
    let mut ui = Ui::default();
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    demo.open_app(AppId::Settings, 0.0);
    step(
        &mut ui,
        &mut demo,
        0.5,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert_eq!(
        demo.settings_app.current_page(),
        settings::SettingsPage::Home
    );

    // Press & HOLD for 1.0s on a Settings list item (y = 380) -> Material ink ripple MUST appear & stay held!
    step(
        &mut ui,
        &mut demo,
        0.60,
        Some([200.0, 380.0]),
        true,
        false,
        PointerKind::Touch,
    );
    step(
        &mut ui,
        &mut demo,
        0.85,
        Some([200.0, 380.0]),
        false,
        false,
        PointerKind::Touch,
    );
    let mut gmail = String::new();
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 411.0,
        height: 846.0,
    };
    let hold_input = Input {
        pointer: Some([200.0, 380.0]),
        pointer_kind: PointerKind::Touch,
        time: 1.60,
        ..Input::default()
    };
    let hold_cmds = ui.frame(hold_input, bounds, 0.0, |f| {
        demo.show(f, 411.0, 846.0, hold_input, &mut gmail);
    });
    assert!(
        hold_cmds
            .iter()
            .any(|c| matches!(c, DrawCommand::Ripple { .. })),
        "holding 1s on Settings item must emit an active Material ink ripple"
    );
    assert_eq!(
        demo.settings_app.current_page(),
        settings::SettingsPage::Home
    );

    // Move touch DOWN (exceeding TOUCH_SLOP) -> cancels click, ripple STILL smoothly fades out while scrolling!
    let drag_input = Input {
        pointer: Some([200.0, 440.0]),
        pointer_kind: PointerKind::Touch,
        time: 1.68,
        ..Input::default()
    };
    let drag_cmds = ui.frame(drag_input, bounds, 0.0, |f| {
        demo.show(f, 411.0, 846.0, drag_input, &mut gmail);
    });
    assert!(matches!(demo.gesture, ActiveGesture::ListScroll { .. }));
    assert!(
        drag_cmds
            .iter()
            .any(|c| matches!(c, DrawCommand::Ripple { .. })),
        "dragging down after 1s hold must smoothly fade out the ripple (not abruptly vanish)"
    );
    step(
        &mut ui,
        &mut demo,
        1.76,
        Some([200.0, 520.0]),
        false,
        true,
        PointerKind::Touch,
    );
    step(
        &mut ui,
        &mut demo,
        1.80,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert_eq!(
        demo.settings_app.current_page(),
        settings::SettingsPage::Home,
        "1s hold followed by drag down must NOT select the Settings item!"
    );
}

#[test]
fn overview_variable_speed_gradual_deceleration_short_settles_back_fast_coasts_multicard() {
    let mut ui = Ui::default();
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    demo.set_capture_preset("overview");
    step(
        &mut ui,
        &mut demo,
        0.0,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    let step_px = demo.last_overview_step;

    // 1. Short slow swipe right (~55dp over 300ms) -> settles smoothly BACK to card 0!
    step(
        &mut ui,
        &mut demo,
        0.10,
        Some([160.0, 420.0]),
        true,
        false,
        PointerKind::Touch,
    );
    step(
        &mut ui,
        &mut demo,
        0.25,
        Some([195.0, 420.0]),
        false,
        false,
        PointerKind::Touch,
    );
    step(
        &mut ui,
        &mut demo,
        0.42,
        Some([215.0, 420.0]),
        false,
        true,
        PointerKind::Touch,
    );
    assert!(demo.overview_glide.is_some());
    for i in 1..=45 {
        step(
            &mut ui,
            &mut demo,
            0.42 + i as f64 * 0.02,
            None,
            false,
            false,
            PointerKind::Touch,
        );
    }
    assert!(
        demo.overview_scroll < 4.0,
        "slow short swipe must settle back to card 0, got {}",
        demo.overview_scroll
    );

    // 2. Fast flick right (40 -> 340 in 70ms -> ~4000dp/s!) -> coasts smoothly across >= 2 cards!
    step(
        &mut ui,
        &mut demo,
        1.50,
        Some([40.0, 420.0]),
        true,
        false,
        PointerKind::Touch,
    );
    step(
        &mut ui,
        &mut demo,
        1.535,
        Some([190.0, 420.0]),
        false,
        false,
        PointerKind::Touch,
    );
    step(
        &mut ui,
        &mut demo,
        1.57,
        Some([340.0, 420.0]),
        false,
        true,
        PointerKind::Touch,
    );
    for i in 1..=50 {
        step(
            &mut ui,
            &mut demo,
            1.57 + i as f64 * 0.02,
            None,
            false,
            false,
            PointerKind::Touch,
        );
    }
    assert!(
        demo.overview_scroll >= step_px * 1.9,
        "fast flick must coast across >= 2 cards ({}), got {}",
        step_px * 2.0,
        demo.overview_scroll
    );
}

#[test]
fn quiet_download_updates_do_not_restart_the_banner_or_wake_the_screen() {
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    demo.set_native_compositor(true);
    demo.lockscreen.unlock();
    demo.sys.dnd_enabled = false;
    demo.sys.wake_screen_for_notifs = true;
    demo.sys.notification_history_enabled = false;
    let progress = |replaces_id, percent, urgency| notifications::IncomingNotification {
        id: 101,
        replaces_id,
        app_name: "Downloads".into(),
        app_icon: String::new(),
        summary: format!("Downloading ({percent}%)"),
        body: String::new(),
        actions: vec![],
        urgency,
        category: None,
        desktop_entry: Some("example.Shiraz".into()),
        resident: false,
        transient: false,
        suppress_sound: true,
        image_data: None,
        image_path: None,
        icon_data: None,
        expire_timeout_ms: 0,
    };
    assert!(demo.push_freedesktop_notification(progress(0, 0, 1), 1.0));
    let until = demo.notifications[0].heads_up_until.unwrap();
    demo.notifications[0].expanded = true;
    assert!(!demo.push_freedesktop_notification(progress(101, 20, 1), 2.0));
    assert_eq!(demo.notifications[0].heads_up_until, Some(until));
    assert!(!demo.push_freedesktop_notification(progress(101, 80, 1), until + 0.1));
    assert_eq!(demo.notifications.len(), 1);
    assert!(demo.notifications[0].heads_up_until.is_none());
    assert_eq!(demo.notifications[0].title, "Downloading (80%)");
    assert!(demo.notifications[0].expanded);
    demo.lockscreen.lock();
    assert!(!demo.push_freedesktop_notification(progress(101, 90, 1), until + 0.2));
    assert!(demo.push_freedesktop_notification(progress(101, 95, 2), until + 0.3));
    demo.close_freedesktop_notification(101);
    assert!(demo.notifications.is_empty());
    demo.lockscreen.unlock();
    assert!(!demo.push_freedesktop_notification(progress(0, 0, 0), 10.0));
    for pct in 1..=100 {
        assert!(!demo.push_freedesktop_notification(progress(101, pct, 0), 10.0 + f64::from(pct)));
    }
    assert_eq!(demo.notifications.len(), 1);
    assert!(demo.notifications[0].heads_up_until.is_none());
    let mut complete = progress(101, 100, 1);
    complete.summary = "Download complete".into();
    complete.expire_timeout_ms = -1;
    assert!(demo.push_freedesktop_notification(complete, 111.0));
    assert_eq!(demo.notifications.len(), 1);
    assert!(demo.notifications[0].heads_up_until.is_some());
}

#[test]
fn freedesktop_notification_lifecycle_and_lockscreen_privacy_dismiss() {
    let mut ui = Ui::default();
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    demo.set_native_compositor(true);
    assert!(demo.notifications.is_empty());

    // 1. Push a normal D-Bus notification & a silent notification & a critical notification
    let wake1 = demo.push_freedesktop_notification(
        notifications::IncomingNotification {
            id: 101,
            replaces_id: 0,
            app_name: "Chat".into(),
            app_icon: String::new(),
            summary: "Secret message".into(),
            body: "OTP code is 492011".into(),
            actions: vec![
                ("default".into(), "Open".into()),
                ("reply".into(), "Reply".into()),
            ],
            urgency: 1,
            category: Some("im.received".into()),
            desktop_entry: None,
            resident: false,
            transient: false,
            suppress_sound: false,
            image_data: None,
            image_path: None,
            icon_data: None,
            expire_timeout_ms: 5000,
        },
        1.0,
    );
    assert!(wake1);
    assert_eq!(demo.notifications.len(), 1);

    // Atomic replaces_id updates notification 101 in place
    demo.push_freedesktop_notification(
        notifications::IncomingNotification {
            id: 101,
            replaces_id: 101,
            app_name: "Chat".into(),
            app_icon: String::new(),
            summary: "Secret updated".into(),
            body: "Updated OTP 881122".into(),
            actions: vec![("default".into(), "Open".into())],
            urgency: 1,
            category: Some("im.received".into()),
            desktop_entry: None,
            resident: false,
            transient: false,
            suppress_sound: false,
            image_data: None,
            image_path: None,
            icon_data: None,
            expire_timeout_ms: 0,
        },
        1.2,
    );
    assert_eq!(demo.notifications.len(), 1);
    assert_eq!(demo.notifications[0].title, "Secret updated");

    // Critical notification MUST NOT auto-expire even if expire_timeout_ms > 0
    demo.push_freedesktop_notification(
        notifications::IncomingNotification {
            id: 102,
            replaces_id: 0,
            app_name: "Battery".into(),
            app_icon: String::new(),
            summary: "Battery critically low".into(),
            body: "2% remaining".into(),
            actions: Vec::new(),
            urgency: 2,
            category: Some("device".into()),
            desktop_entry: None,
            resident: false,
            transient: false,
            suppress_sound: false,
            image_data: None,
            image_path: None,
            icon_data: None,
            expire_timeout_ms: 1000,
        },
        1.5,
    );
    // Heads-up expires at t=8.5s (returning true for redraw), while critical notification MUST NOT auto-expire!
    let _ = demo.tick_notifications(10.0);
    assert_eq!(demo.notifications.len(), 2);
    assert!(demo.notifications.iter().any(|n| n.id == 102));

    // 2. Lock screen privacy modes: HideSensitive redacts body/title text; DontShow hides all cards!
    demo.lockscreen.lock();
    demo.sys.lock_screen_notifs = LockScreenNotifMode::HideSensitive;
    let mut gmail = String::new();
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 411.0,
        height: 846.0,
    };
    let inp = Input {
        time: 2.0,
        ..Input::default()
    };
    let cmds_sensitive = ui.frame(inp, bounds, 0.0, |f| {
        demo.show(f, 411.0, 846.0, inp, &mut gmail);
    });
    let texts_sensitive: Vec<String> = cmds_sensitive
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect();
    assert!(
        texts_sensitive.iter().any(|t| t.contains("Content hidden")),
        "HideSensitive must redact sensitive notification text on lock screen"
    );
    assert!(
        !texts_sensitive.iter().any(|t| t.contains("881122")),
        "HideSensitive must never leak notification body on lock screen"
    );

    demo.sys.lock_screen_notifs = LockScreenNotifMode::DontShow;
    let cmds_hidden = ui.frame(inp, bounds, 0.0, |f| {
        demo.show(f, 411.0, 846.0, inp, &mut gmail);
    });
    let texts_hidden: Vec<String> = cmds_hidden
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect();
    assert!(
        texts_hidden
            .iter()
            .any(|t| t.contains("notifications hidden")),
        "DontShow must hide notification cards on lock screen"
    );

    // 3. Dismiss emits Freedesktop NotificationClosed(id, 2)
    demo.sys.lock_screen_notifs = LockScreenNotifMode::ShowAll;
    demo.dismiss_notification(101, notifications::CLOSE_REASON_DISMISSED);
    let host_cmds = demo.take_host_commands();
    assert!(
        host_cmds.contains(&HostCommand::NotifyClosed {
            id: 101,
            reason: notifications::CLOSE_REASON_DISMISSED,
        }),
        "dismissing a D-Bus notification must emit NotificationClosed(id, 2)"
    );
}

#[test]
fn notification_center_shows_shiraz_tile_and_launcher_auto_enables_android_apps() {
    let mut demo: LauncherDemo = LauncherDemo::default();
    demo.native_compositor = true;
    demo.sys.shiraz_enabled = false;

    // Register a Freedesktop Shiraz Android app in the launcher registry
    let osmand = freedesktop::parse_desktop_entry(
        "net.osmand.plus.Shiraz.desktop",
        std::path::Path::new("/tmp/net.osmand.plus.Shiraz.desktop"),
        "[Desktop Entry]\nType=Application\nVersion=1.5\nName=OsmAnd~\nExec=shiraz-launch net.osmand.plus\nIcon=net.osmand.plus.Shiraz\nStartupWMClass=net.osmand.plus.Shiraz\nX-Shiraz-Package=net.osmand.plus\n",
        "",
        &["Wisp".into()],
    )
    .expect("valid Shiraz .desktop entry");
    demo.desktop_registry.apps.push(osmand);

    // 1. Pulling down Notification Center renders the Shiraz tile ("Enable Shiraz")
    demo.shade_stage = 1;
    demo.shade_anim.snap(1.0);
    let mut ui = Ui::default();
    let mut gmail = String::new();
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 411.0,
        height: 846.0,
    };
    let cmds = ui.frame(Input::default(), bounds, 1.0, |f| {
        demo.show(f, 411.0, 846.0, Input::default(), &mut gmail);
    });
    let texts: Vec<String> = cmds
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect();
    assert!(
        texts.iter().any(|t| t == "Shiraz"),
        "Notification Center Stage 1 must expose the Shiraz tile, got: {texts:?}"
    );

    // 2. Opening a Shiraz Android app from the Launcher auto-enables Shiraz & emits ShirazLaunchPackage
    demo.open_desktop_app(0, 2.0);
    assert!(
        demo.sys.shiraz_enabled,
        "Launching an Android app while Shiraz is off must auto-enable Shiraz"
    );
    let host_cmds = demo.take_host_commands();
    assert!(
        host_cmds.contains(&HostCommand::ShirazLaunchPackage {
            package: "net.osmand.plus".into(),
            desktop_id: Some("net.osmand.plus.Shiraz.desktop".into()),
        }),
        "Expected ShirazLaunchPackage command, got: {host_cmds:?}"
    );
}

#[test]
fn wallpapers_can_paint_both_pages_during_forward_and_back_transitions() {
    let mut ui = Ui::default();
    let mut shell = LauncherDemo::<NoopEmbeddedApps>::default();
    let kind = PointerKind::Touch;
    shell.launcher_sub = LauncherSub::WallpaperStyle;
    shell.set_launcher_sub(LauncherSub::WallpaperPicker, true, 0.0);
    step(&mut ui, &mut shell, 0.01, None, false, false, kind);
    shell
        .wallpaper_files
        .set_picker(spectre_files::PickerRequest::Open {
            filter: spectre_files::Filter::Images,
            multiple: false,
        });
    shell.set_launcher_sub(LauncherSub::WallpaperFiles, true, 1.0);
    step(&mut ui, &mut shell, 1.01, None, false, false, kind);
    shell.set_launcher_sub(LauncherSub::WallpaperPicker, false, 2.0);
    step(&mut ui, &mut shell, 2.01, None, false, false, kind);
}

#[test]
fn radio_tiles_distinguish_enabled_from_connected_in_airplane_mode() {
    let mut demo = LauncherDemo::<NoopEmbeddedApps>::default();
    demo.sys.wifi_available = true;
    demo.sys.wifi_enabled = true;
    demo.sys.wifi_connected = false;
    demo.sys.bluetooth_available = true;
    demo.sys.bluetooth_enabled = true;
    demo.sys.set_airplane_mode(true);
    assert!(!demo.qs_tile_meta(QsTileKind::Wifi).3);
    assert!(!demo.qs_tile_meta(QsTileKind::Bluetooth).3);
    demo.sys.wifi_enabled = true;
    let (title, subtitle, _, enabled) = demo.qs_tile_meta(QsTileKind::Wifi);
    assert_eq!(
        (title.as_str(), subtitle.as_str(), enabled),
        ("Wi-Fi", "Not connected", true)
    );
    assert!(demo.sys.airplane_mode);
    demo.sys.set_airplane_mode(false);
    assert!(demo.sys.bluetooth_enabled);
}

#[test]
fn drawer_icon_hold_then_drag_places_and_launches_a_home_shortcut() {
    let mut ui = Ui::default();
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    let touch = PointerKind::Touch;
    step(&mut ui, &mut demo, 0.0, None, false, false, touch);
    demo.drawer_search = "Clock".into();
    demo.drawer_open = true;
    demo.drawer_anim.snap(1.0);
    step(&mut ui, &mut demo, 0.1, None, false, false, touch);

    let app = HomeApp::Builtin(AppId::Clock);
    let (_, _, origin) = demo
        .last_drawer_icon_rects
        .iter()
        .find(|(icon, _, _)| *icon == app)
        .unwrap();
    let origin = *origin;
    let workspace = demo.last_ws_rect;
    let drop = [
        workspace.x + workspace.width * 0.5,
        workspace.y + workspace.height * 0.5,
    ];

    step(&mut ui, &mut demo, 0.2, Some(origin), true, false, touch);
    step(&mut ui, &mut demo, 0.62, Some(origin), false, false, touch);
    assert!(demo.long_press_fired);
    assert!(demo.drawer_open);
    step(&mut ui, &mut demo, 0.75, Some(drop), false, false, touch);
    assert!(!demo.drawer_open);
    assert!(matches!(
        demo.gesture,
        ActiveGesture::HomeIconDrag { ws_idx: None, .. }
    ));
    step(&mut ui, &mut demo, 1.2, Some(drop), false, true, touch);
    let index = demo
        .home_icons
        .iter()
        .position(|(col, row, icon)| (*col, *row, icon) == (2, 2, &app))
        .unwrap();
    assert_eq!(demo.mode, ShellMode::Home);

    step(&mut ui, &mut demo, 1.6, None, false, false, touch);
    let (_, _, center) = *demo
        .last_home_icon_rects
        .iter()
        .find(|(i, _, _)| *i == index)
        .unwrap();
    step(&mut ui, &mut demo, 1.7, Some(center), true, false, touch);
    step(&mut ui, &mut demo, 1.8, Some(center), false, true, touch);
    assert_eq!(demo.mode, ShellMode::Fullscreen(AppId::Clock));
}

#[test]
fn desktop_home_shortcut_resolves_stable_id_when_registry_order_changes() {
    let mut ui = Ui::default();
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    let touch = PointerKind::Touch;
    let id = "org.example.HomeShortcut.desktop";
    let entry = freedesktop::parse_desktop_entry(
        id,
        std::path::Path::new("/example/org.example.HomeShortcut.desktop"),
        "[Desktop Entry]\nType=Application\nName=Home Shortcut Example\nExec=example\n",
        "C",
        &[],
    )
    .unwrap();
    demo.desktop_registry.apps.push(entry);
    step(&mut ui, &mut demo, 0.0, None, false, false, touch);
    demo.drawer_search = "Home Shortcut Example".into();
    demo.drawer_open = true;
    demo.drawer_anim.snap(1.0);
    step(&mut ui, &mut demo, 0.1, None, false, false, touch);

    let app = HomeApp::Desktop(id.into());
    let (_, _, origin) = *demo
        .last_drawer_icon_rects
        .iter()
        .find(|(icon, _, _)| *icon == app)
        .unwrap();
    let workspace = demo.last_ws_rect;
    let drop = [
        workspace.x + workspace.width * 0.5,
        workspace.y + workspace.height * 0.5,
    ];
    step(&mut ui, &mut demo, 0.2, Some(origin), true, false, touch);
    step(&mut ui, &mut demo, 0.62, Some(origin), false, false, touch);
    step(&mut ui, &mut demo, 0.75, Some(drop), false, false, touch);
    step(&mut ui, &mut demo, 1.2, Some(drop), false, true, touch);
    let index = demo
        .home_icons
        .iter()
        .position(|(_, _, icon)| *icon == app)
        .unwrap();

    let decoy = freedesktop::parse_desktop_entry(
        "org.example.Decoy.desktop",
        std::path::Path::new("/example/org.example.Decoy.desktop"),
        "[Desktop Entry]\nType=Application\nName=Decoy\nExec=decoy\n",
        "C",
        &[],
    )
    .unwrap();
    demo.desktop_registry.apps.insert(0, decoy);
    // Enable host commands after placement so the test uses only an in-memory layout.
    demo.native_compositor = true;
    step(&mut ui, &mut demo, 1.6, None, false, false, touch);
    let (_, _, center) = *demo
        .last_home_icon_rects
        .iter()
        .find(|(i, _, _)| *i == index)
        .unwrap();
    step(&mut ui, &mut demo, 1.7, Some(center), true, false, touch);
    step(&mut ui, &mut demo, 1.8, Some(center), false, true, touch);
    assert!(
        demo.take_host_commands()
            .contains(&HostCommand::LaunchDesktopApp(id.into(), None))
    );
}

#[test]
fn phone_provider_only_receives_deliberate_calls_and_redacts_targets() {
    for number in ["", "+", "++1", "123;other", "tel:123", "*123#", "12345678901234567"] {
        assert!(DialTarget::new(number).is_none());
    }
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    demo.set_native_compositor(true);
    let id = "org.gnome.Calls.desktop";
    demo.desktop_registry.apps = vec![freedesktop::parse_desktop_entry(
        id,
        &std::path::Path::new("/example").join(id),
        "[Desktop Entry]\nType=Application\nName=Calls\nExec=gnome-calls %u\n",
        "C",
        &[],
    ).unwrap()];
    demo.open_app(AppId::Phone, 0.1);
    assert!(!demo.take_host_commands().iter().any(|c| matches!(c, HostCommand::Dial(..))));
    demo.apply_shell_action(ShellAction::Dial("+12025550180".into()), 0.4);
    let cmds = demo.take_host_commands();
    assert!(cmds.iter().any(|c| matches!(c, HostCommand::Dial(d, number)
        if d == id && number.0 == "tel:+12025550180")));
    assert!(!format!("{cmds:?}").contains("2025550180"));
}

#[test]
fn phone_and_messages_home_shortcuts_reuse_existing_pins() {
    check_native_app_home_shortcut(
        AppId::Phone,
        "org.gnome.Calls.desktop",
        "Calls",
        "gnome-calls",
    );
    check_native_app_home_shortcut(
        AppId::Camera,
        "org.spectre.Camera.desktop",
        "Camera",
        "spectre-camera",
    );
    check_native_app_home_shortcut(
        AppId::Messaging,
        "sm.puri.Chatty.desktop",
        "Chatty",
        "chatty",
    );
}

fn check_native_app_home_shortcut(app_id: AppId, desktop_id: &str, name: &str, executable: &str) {
    let mut ui = Ui::default();
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    let touch = PointerKind::Touch;
    let entry = freedesktop::parse_desktop_entry(
        desktop_id,
        &std::path::Path::new("/example").join(desktop_id),
        &format!("[Desktop Entry]\nType=Application\nName={name}\nExec={executable}\n"),
        "C",
        &[],
    )
    .unwrap();
    demo.desktop_registry.apps.insert(0, entry);
    let index = demo.home_icons.len();
    demo.home_icons
        .push((0, 0, HomeApp::Desktop(desktop_id.into())));
    demo.home_icon_pages.push(0);
    step(&mut ui, &mut demo, 0.0, None, false, false, touch);
    demo.drawer_search = name.into();
    demo.drawer_open = true;
    demo.drawer_anim.snap(1.0);
    step(&mut ui, &mut demo, 0.1, None, false, false, touch);
    let [(app, _, origin)] = demo.last_drawer_icon_rects.as_slice() else {
        panic!("{name} search must show one launcher entry");
    };
    assert_eq!(*app, HomeApp::Builtin(app_id));
    let origin = *origin;
    let workspace = demo.last_ws_rect;
    let drop = [
        workspace.x + workspace.width * 0.5,
        workspace.y + workspace.height * 0.5,
    ];
    step(&mut ui, &mut demo, 0.2, Some(origin), true, false, touch);
    step(&mut ui, &mut demo, 0.62, Some(origin), false, false, touch);
    step(&mut ui, &mut demo, 0.75, Some(drop), false, false, touch);
    step(&mut ui, &mut demo, 1.2, Some(drop), false, true, touch);
    assert_eq!(demo.home_icons.len(), index + 1);
    assert_eq!(demo.home_icons[index], (2, 2, HomeApp::Builtin(app_id)));

    // Enable the native launch command while keeping this test's layout in memory.
    demo.native_compositor = true;
    step(&mut ui, &mut demo, 1.6, None, false, false, touch);
    let (_, _, center) = *demo
        .last_home_icon_rects
        .iter()
        .find(|(i, _, _)| *i == index)
        .unwrap();
    step(&mut ui, &mut demo, 1.7, Some(center), true, false, touch);
    step(&mut ui, &mut demo, 1.8, Some(center), false, true, touch);
    let commands = demo.take_host_commands();
    if matches!(app_id, AppId::Camera | AppId::Phone) {
        assert_eq!(demo.mode, ShellMode::Fullscreen(app_id));
        assert!(!commands.contains(&HostCommand::LaunchOrFocus(app_id)));
        demo.open_desktop_app(0, 2.4);
        assert_eq!(demo.mode, ShellMode::Fullscreen(app_id));
        assert!(!demo.take_host_commands().iter().any(|cmd|
            matches!(cmd, HostCommand::LaunchOrFocus(_) | HostCommand::LaunchDesktopApp(..))));
        demo.sys.camera_access = true;
        demo.apply_shell_action(ShellAction::OpenSystemTool(app_id), 2.8);
        assert!(demo.take_host_commands().contains(
            &HostCommand::LaunchDesktopApp(desktop_id.into(), None)));
        demo.open_desktop_app_from(0, None, None, true, 3.2);
        assert_eq!(demo.mode, ShellMode::FullscreenDesktop(0));
        if app_id == AppId::Camera {
            demo.take_host_commands();
            demo.sys.camera_access = false;
            demo.apply_shell_action(ShellAction::OpenSystemTool(app_id), 3.6);
            assert!(!demo.take_host_commands().iter().any(|cmd|
                matches!(cmd, HostCommand::LaunchDesktopApp(..))));
        }
    } else {
        assert!(commands.contains(&HostCommand::LaunchOrFocus(app_id)));
    }
}

#[test]
fn native_messages_stays_hidden_with_only_a_console_installed() {
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    let mut ui = Ui::default();
    demo.native_compositor = true;
    demo.desktop_registry.apps = vec![
        freedesktop::parse_desktop_entry(
            "org.gnome.Console.desktop",
            std::path::Path::new("/example/org.gnome.Console.desktop"),
            "[Desktop Entry]\nType=Application\nName=Console\nExec=kgx\n",
            "C",
            &[],
        )
        .unwrap(),
    ];
    assert!(demo.is_app_hidden(AppId::Messaging));
    demo.open_app(AppId::Messaging, 0.0);
    assert!(demo.take_host_commands().is_empty());

    demo.drawer_search = "Console".into();
    demo.drawer_open = true;
    demo.drawer_anim.snap(1.0);
    step(
        &mut ui,
        &mut demo,
        0.1,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert_eq!(
        demo.last_drawer_icon_rects[0].0,
        HomeApp::Desktop("org.gnome.Console.desktop".into())
    );
}

#[test]
fn dark_fingerprint_unlock_reveals_immediately_and_respects_reduced_motion() {
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    let lock = &mut demo.lockscreen;
    lock.lock();
    lock.fingerprint_unlock(true);
    assert!(!lock.locked);
    lock.advance_unlock(1.0, 1.0, false);
    assert_eq!(lock.wake_reveal_remaining(), 1.0);
    assert_eq!(lock.home_reveal_alpha(), 1.0);
    lock.advance_unlock(1.11, 1.0, false);
    assert!((lock.wake_reveal_remaining() - 0.125).abs() < 0.001);
    lock.advance_unlock(1.23, 1.0, false);
    assert!(!lock.is_unlocking());
    lock.lock();
    lock.fingerprint_unlock(true);
    lock.advance_unlock(2.0, 1.0, true);
    assert_eq!(lock.wake_reveal_remaining(), 0.0);
    assert!(!lock.is_unlocking());
}

#[test]
fn clock_uses_device_date_and_minute_across_midnight_in_the_shade() {
    let mut demo = LauncherDemo::<NoopEmbeddedApps>::default();
    demo.lockscreen.unlock();
    demo.shade_stage = 1;
    demo.shade_anim.snap(1.0);
    let mut ui = Ui::default();
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 411.0,
        height: 846.0,
    };
    for (stamp, hm, date) in [
        ("2026-11-24T23:59:59.750+05:30", "23:59", "Tue, Nov 24"),
        ("2026-11-25T00:00:00.750+05:30", "00:00", "Wed, Nov 25"),
    ] {
        let reading = ClockReading(chrono::DateTime::parse_from_rfc3339(stamp).unwrap());
        demo.time_service = TimeService(std::sync::Arc::new(reading));
        let cmds = ui.frame(Input::default(), bounds, 0.0, |f| {
            demo.show(
                f,
                bounds.width,
                bounds.height,
                Input::default(),
                &mut String::new(),
            );
        });
        for expected in [hm, date] {
            assert!(
                cmds.iter()
                    .any(|c| matches!(c, DrawCommand::Text { text, .. } if &**text == expected)),
                "{expected}"
            );
        }
        assert_eq!(reading.until_second(), 0.25);
    }
}

#[test]
fn wallpaper_service_events_live_transparency_and_portal_bridge_work() {
    use crate::wallpaper_service::WallpaperServiceEvent;
    use spectre_sdk::wallpaper::{WallpaperColorsInfo, WallpaperDestination, WallpaperTarget};

    let mut ui = Ui::default();
    let mut demo = LauncherDemo::<NoopEmbeddedApps>::default();
    demo.set_native_compositor(true);
    demo.set_wallpaper_dimensions([1080, 2246]);
    demo.lockscreen.unlock();

    // 1. Set preset on Lock screen and live wallpaper on Home screen
    let s1 = demo
        .apply_wallpaper_service_event(
            WallpaperServiceEvent::SetPreset {
                index: 2,
                destination: WallpaperDestination::Lock,
            },
            1.0,
        )
        .expect("preset state update");
    assert_eq!(s1.lock, WallpaperTarget::Preset(2));

    let s2 = demo
        .apply_wallpaper_service_event(
            WallpaperServiceEvent::SetLive {
                id: "org.spectreos.live.aurora".into(),
                destination: WallpaperDestination::Home,
            },
            1.1,
        )
        .expect("live state update");
    assert_eq!(
        s2.home,
        WallpaperTarget::Live {
            id: "org.spectreos.live.aurora".into()
        }
    );
    assert!(s2.revision > s1.revision);
    assert_eq!(
        demo.active_live_wallpaper_id(),
        Some("org.spectreos.live.aurora")
    );

    // 2. When a WlrLayer::Background surface is mapped, Home becomes transparent while static Lock stays opaque
    demo.set_live_bg_mapped(true);
    assert!(demo.is_live_wallpaper_visible());
    assert!(demo.has_transparent_background());

    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 411.0,
        height: 846.0,
    };
    let cmds = ui.frame(
        Input {
            time: 2.0,
            ..Input::default()
        },
        bounds,
        0.0,
        |f| {
            demo.show(
                f,
                bounds.width,
                bounds.height,
                Input {
                    time: 2.0,
                    ..Input::default()
                },
                &mut String::new(),
            );
        },
    );
    assert!(
        cmds.iter()
            .any(|c| matches!(c, DrawCommand::Clear(Color(0, 0, 0, 0))))
    );

    demo.lockscreen.lock();
    assert!(!demo.is_live_wallpaper_visible());
    assert!(!demo.has_transparent_background());
    demo.lockscreen.unlock();

    // 3. ReportLiveColors updates Monet state
    let reported = WallpaperColorsInfo {
        primary: [0x22, 0xaa, 0xdd],
        secondary: Some([0x11, 0x55, 0x88]),
        tertiary: None,
        seeds: vec![[0x22, 0xaa, 0xdd], [0xee, 0x77, 0x33]],
        supports_dark_text: false,
        supports_dark_theme: true,
    };
    let s3 = demo
        .apply_wallpaper_service_event(
            WallpaperServiceEvent::ReportLiveColors {
                colors: reported.clone(),
            },
            2.1,
        )
        .expect("live colors update");
    assert_eq!(s3.home_colors, reported);

    // 4. PortalPreview emits HostCommand::LaunchWallpaperApp
    let _ = demo.apply_wallpaper_service_event(
        WallpaperServiceEvent::PortalPreview {
            path_or_uri: "file:///tmp/photo.png".into(),
            destination: WallpaperDestination::Both,
        },
        2.2,
    );
    let cmds_host = demo.take_host_commands();
    assert!(cmds_host.contains(&HostCommand::LaunchWallpaperApp {
        preview_path: Some("file:///tmp/photo.png".into()),
        destination: Some("both".into()),
    }));

    // 5. Drawer expansion drives WallpaperDepthController into EngineRuntimeState::zoom_out
    demo.drawer_open = true;
    demo.drawer_anim.snap(1.0);
    step(
        &mut ui,
        &mut demo,
        2.5,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    let engine = demo.engine_runtime_state(true);
    assert!(engine.visible);
    assert!(!engine.locked);
    assert!((engine.zoom_out - 1.0).abs() < 1e-3);
    assert!(!demo.engine_runtime_state(false).visible);
}

#[test]
fn quick_switch_keeps_recents_order_until_one_minute_in_the_foreground() {
    let mut ui = Ui::default();
    let mut shell = LauncherDemo::<NoopEmbeddedApps>::default();
    let clock = TaskEntry::Single(AppId::Clock);
    let contacts = TaskEntry::Single(AppId::Contacts);
    let mail = TaskEntry::Single(AppId::Gmail);
    shell.open_app(AppId::Clock, 0.0);
    shell.tasks = vec![clock, contacts, mail];

    let arrive = |ui: &mut Ui, shell: &mut LauncherDemo, now, outgoing, incoming| {
        shell.quick_switch = Some(QuickSwitch {
            outgoing,
            incoming,
            offset: Anim::at(411.0),
        });
        step(ui, shell, now, None, false, false, PointerKind::Touch);
    };
    arrive(&mut ui, &mut shell, 1.0, clock, contacts);
    shell.set_active_wayland_app(Some(AppId::Contacts));
    assert_eq!(shell.fullscreen_task(), Some(contacts));
    assert_eq!(shell.tasks, [clock, contacts, mail]);
    assert_eq!(
        shell.quick_switch_tasks([100.0, 0.0]),
        Some((contacts, mail))
    );
    assert_eq!(
        shell.quick_switch_tasks([-100.0, 0.0]),
        Some((contacts, clock))
    );

    arrive(&mut ui, &mut shell, 20.0, contacts, mail);
    step(
        &mut ui,
        &mut shell,
        79.99,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert_eq!(shell.tasks, [clock, contacts, mail]);
    step(
        &mut ui,
        &mut shell,
        80.0,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert_eq!(shell.tasks, [mail, clock, contacts]);

    arrive(&mut ui, &mut shell, 81.0, mail, clock);
    shell.open_overview(82.0);
    step(
        &mut ui,
        &mut shell,
        145.0,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    assert_eq!(shell.tasks, [mail, clock, contacts]);
    assert_eq!(shell.overview_scroll, shell.last_overview_step);
}

#[test]
fn status_bar_shows_wifi_only_when_connected() {
    let mut shell = LauncherDemo::<NoopEmbeddedApps>::default();
    shell.sys.wifi_enabled = true;
    shell.sys.wifi_connected = false;
    assert!(shell.status_network_icon().is_none());
    shell.sys.wifi_connected = true;
    assert!(matches!(shell.status_network_icon(), Some(SysIcon::Wifi)));
    shell.sys.wifi_enabled = false;
    assert!(shell.status_network_icon().is_none());
    shell.sys.airplane_mode = true;
    assert!(matches!(
        shell.status_network_icon(),
        Some(SysIcon::Airplane)
    ));
}

#[test]
fn opening_drawer_interrupts_app_close() {
    let mut ui = Ui::default();
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    step(
        &mut ui,
        &mut demo,
        0.0,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    demo.open_app(AppId::Contacts, 0.1);
    step(
        &mut ui,
        &mut demo,
        1.0,
        None,
        false,
        false,
        PointerKind::Touch,
    );
    demo.go_home(1.1);
    assert!(matches!(demo.app_transition, AppTransition::Closing { .. }));
    step(
        &mut ui,
        &mut demo,
        1.12,
        Some([205.0, 715.0]),
        true,
        false,
        PointerKind::Touch,
    );
    step(
        &mut ui,
        &mut demo,
        1.18,
        Some([205.0, 565.0]),
        false,
        false,
        PointerKind::Touch,
    );
    assert!(demo.drawer_anim.value > 0.0);
    assert!(matches!(demo.app_transition, AppTransition::None));
    step(
        &mut ui,
        &mut demo,
        1.21,
        Some([205.0, 495.0]),
        false,
        true,
        PointerKind::Touch,
    );
    assert!(demo.drawer_open);
}

#[test]
fn metro_home_opens_notifications_drawer_and_settings_from_touch() {
    let mut ui = Ui::default();
    let mut demo = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    demo.sys.shell_style = settings::ShellStyle::WindowsPhone;
    let touch = PointerKind::Touch;
    let tap = |ui: &mut Ui, demo: &mut LauncherDemo, when, point| {
        step(ui, demo, when, Some(point), true, false, touch);
        step(ui, demo, when + 0.05, Some(point), false, true, touch);
    };

    step(&mut ui, &mut demo, 0.0, None, false, false, touch);
    assert!(!ui.semantics().iter().any(|node| node.label.as_ref() == "Notifications"));
    tap(&mut ui, &mut demo, 0.1, [90.0, 12.0]);
    assert_eq!(demo.shade_stage, 1);
    demo.shade_stage = 0;
    demo.shade_anim.snap(0.0);

    demo.start_scroll = demo.last_scroll_max[ScrollTarget::Start as usize];
    step(&mut ui, &mut demo, 0.6, None, false, false, touch);
    let list = ui.semantics().iter().find(|node| node.label.as_ref() == "All apps").unwrap().bounds;
    tap(&mut ui, &mut demo, 0.7, [list.x + list.width / 2., list.y + list.height / 2.]);
    assert!(demo.drawer_open);
    demo.drawer_open = false;
    demo.drawer_anim.snap(0.0);

    demo.start_scroll = 0.;
    let origin = demo
        .find_home_or_dock_icon_rect(AppId::Settings, demo.last_phone_rect, 31.0, 44.0)
        .expect("Metro Settings tile");
    let point = [origin.x + origin.width / 2.0, origin.y + origin.height / 2.0];
    step(&mut ui, &mut demo, 1.2, None, false, false, touch);
    tap(&mut ui, &mut demo, 1.3, point);
    assert_eq!(demo.mode, ShellMode::Fullscreen(AppId::Settings));
    assert!(matches!(
        demo.app_transition,
        AppTransition::Opening { app: AppId::Settings, from_icon: true, .. }
    ));
}

#[test]
fn metro_action_center_uses_pinned_actions_and_real_notification_targets() {
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::WindowsPhone;
    shell.shade_stage = 1;
    shell.shade_anim.snap(1.0);
    shell.qs_tiles.retain(|kind| *kind != QsTileKind::Dnd);
    shell.qs_tiles.insert(0, QsTileKind::Dnd);
    let touch = PointerKind::Touch;
    let tap = |ui: &mut Ui, shell: &mut LauncherDemo, label: &str, time: f64| {
        let bounds = ui.semantics().iter().find(|node| node.label.as_ref() == label && node.enabled)
            .unwrap_or_else(|| panic!("missing target {label}")).bounds;
        let point = [bounds.x + bounds.width * 0.5, bounds.y + bounds.height * 0.5];
        step(ui, shell, time, Some(point), true, false, touch);
        step(ui, shell, time + 0.05, Some(point), false, true, touch);
    };
    step(&mut ui, &mut shell, 0.0, None, false, false, touch);
    let initial = shell.sys.dnd_enabled;
    tap(&mut ui, &mut shell, "Do Not Disturb", 0.1);
    assert_ne!(shell.sys.dnd_enabled, initial);
    tap(&mut ui, &mut shell, "Expand", 0.3);
    step(&mut ui, &mut shell, 0.8, None, false, false, touch);
    assert_eq!(shell.shade_stage, 2);
    assert!(!shell.last_notif_rects.is_empty());
    tap(&mut ui, &mut shell, "Collapse", 0.9);
    step(&mut ui, &mut shell, 1.4, None, false, false, touch);
    assert_eq!(shell.shade_stage, 1);
    tap(&mut ui, &mut shell, "Clear all notifications", 1.5);
    assert!(shell.notifications.iter().all(|item| item.ongoing));
    tap(&mut ui, &mut shell, "All settings", 1.7);
    assert_eq!(shell.mode, ShellMode::Fullscreen(AppId::Settings));
    shell.settings_app.navigate(settings::SettingsPage::Display, 1.9);
    step(&mut ui, &mut shell, 2.8, None, false, false, touch);
    tap(&mut ui, &mut shell, "System style", 3.);
    step(&mut ui, &mut shell, 3.6, None, false, false, touch);
    for style in settings::ShellStyle::ALL {
        assert!(ui.semantics().iter().any(|node| {
            node.label.as_ref() == style.profile().label && node.role == Role::Radio && node.enabled
        }));
    }
}

#[test]
fn metro_pull_tracks_finger_and_notification_opens_app() {
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::WindowsPhone;
    let touch = PointerKind::Touch;
    step(&mut ui, &mut shell, 0.0, None, false, false, touch);
    step(&mut ui, &mut shell, 0.1, Some([200., 10.]), true, false, touch);
    step(&mut ui, &mut shell, 0.3, Some([200., 433.]), false, false, touch);
    assert!((shell.shade_anim.value - 0.5).abs() < 0.03);
    step(&mut ui, &mut shell, 0.4, Some([200., 433.]), false, true, touch);
    step(&mut ui, &mut shell, 0.9, None, false, false, touch);
    assert_eq!(shell.shade_stage, 1);
    let bounds = shell.last_notif_rects[0].2;
    let point = [bounds.x + 80., bounds.y + 30.];
    step(&mut ui, &mut shell, 1.0, Some(point), true, false, touch);
    step(&mut ui, &mut shell, 1.05, Some(point), false, true, touch);
    assert!(matches!(shell.app_transition, AppTransition::Opening { from_shade: true, .. }));
}

#[test]
fn metro_list_launch_settings_navigation_and_return() {
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::WindowsPhone;
    shell.drawer_open = true;
    shell.drawer_anim.snap(1.);
    let touch = PointerKind::Touch;
    let tap = |ui: &mut Ui, shell: &mut LauncherDemo, label: &str, time: f64| {
        let bounds = ui.semantics().iter().find(|node| node.label.as_ref() == label && node.enabled)
            .unwrap_or_else(|| panic!("missing {label}")).bounds;
        let point = [bounds.x + bounds.width * 0.5, bounds.y + bounds.height * 0.5];
        step(ui, shell, time, Some(point), true, false, touch);
        step(ui, shell, time + 0.05, Some(point), false, true, touch);
    };
    step(&mut ui, &mut shell, 0., None, false, false, touch);
    let rows = &shell.last_drawer_icon_rects;
    assert_eq!(rows[0].1.x, rows[1].1.x);
    assert!(rows[1].1.y > rows[0].1.y);
    shell.drawer_search = "settings".into();
    step(&mut ui, &mut shell, 0.1, None, false, false, touch);
    tap(&mut ui, &mut shell, "Settings", 0.2);
    assert_eq!(shell.mode, ShellMode::Fullscreen(AppId::Settings));
    step(&mut ui, &mut shell, 0.45, None, false, false, touch);
    assert!(matches!(shell.app_transition, AppTransition::Opening { duration, .. }
        if duration == metro_launch::OPEN_SECONDS));
    step(&mut ui, &mut shell, 1.2, None, false, false, touch);
    tap(&mut ui, &mut shell, "Network & internet", 1.25);
    step(&mut ui, &mut shell, 1.35, None, false, false, touch);
    step(&mut ui, &mut shell, 1.6, None, false, false, touch);
    assert_eq!(shell.settings_app.current_page(), settings::SettingsPage::Network);
    tap(&mut ui, &mut shell, "Navigate up", 1.65);
    step(&mut ui, &mut shell, 1.99, None, false, false, touch);
    tap(&mut ui, &mut shell, "Search settings", 2.);
    step(&mut ui, &mut shell, 2.4, None, false, false, touch);
    assert_eq!(shell.settings_app.current_page(), settings::SettingsPage::Search);
    shell.go_back(2.5);
    step(&mut ui, &mut shell, 2.9, None, false, false, touch);
    shell.go_home(3.);
    step(&mut ui, &mut shell, 3.03, None, false, false, touch);
    assert!(matches!(shell.app_transition, AppTransition::Closing { duration, .. }
        if duration == metro_launch::RETURN_SECONDS));
    step(&mut ui, &mut shell, 4., None, false, false, touch);
    assert!(matches!(shell.app_transition, AppTransition::None));
    assert_eq!(shell.mode, ShellMode::Home);
}

#[test]
fn metro_start_shows_tiles_and_spectre_mark_without_launcher_headings() {
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::WindowsPhone;
    let bounds = Rect { x: 0., y: 0., width: 411., height: 846. };
    for dark in [true, false] {
        shell.sys.dark_theme = dark;
        let input = Input::default();
        let commands = ui.frame(input, bounds, 0., |f| {
            shell.show(f, bounds.width, bounds.height, input, &mut String::new());
        });
        assert!(!commands.iter().any(|cmd| matches!(cmd, bhoo::DrawCommand::Text { text, .. }
            if matches!(text.as_ref(), "Start" | "All apps" | "Notifications"))));
        assert!(commands.iter().any(|cmd| matches!(cmd, bhoo::DrawCommand::Image { image, bounds, .. }
            if image.id() == settings::spectre_ghost(!dark).id() && bounds.y >= 799.)));
        let layout = shell.start_layout(bounds, 31., 47.);
        assert_eq!(layout.apps[0].1.y, 39.);
    }
}

#[test]
fn phone_navigation_returns_searches_and_preserves_android_mode() {
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.nav_mode = NavMode::Gestural;
    shell.sys.shell_style = settings::ShellStyle::WindowsPhone;
    let touch = PointerKind::Touch;
    let tap = |ui: &mut Ui, shell: &mut LauncherDemo, x, time| {
        step(ui, shell, time, Some([x, 815.]), true, false, touch);
        step(ui, shell, time + 0.05, Some([x, 815.]), false, true, touch);
    };
    assert_eq!(shell.nav_touch_height(), 47.);
    shell.set_capture_preset("settings_display");
    step(&mut ui, &mut shell, 0., None, false, false, touch);
    for label in ["Back", "Start", "Search"] {
        assert!(ui.semantics().iter().any(|node| node.label.as_ref() == label && node.bounds.y == 799.));
    }
    tap(&mut ui, &mut shell, 80., 0.1);
    assert_eq!(shell.settings_app.current_page(), settings::SettingsPage::Home);
    tap(&mut ui, &mut shell, 200., 0.6);
    assert_eq!(shell.mode, ShellMode::Fullscreen(AppId::Settings));
    assert!(ui.next_wakeup().is_some_and(|t| t <= 0.911));
    step(&mut ui, &mut shell, 0.92, None, false, false, touch);
    assert_eq!(shell.mode, ShellMode::Home);
    step(&mut ui, &mut shell, 1.4, None, false, false, touch);
    tap(&mut ui, &mut shell, 340., 1.5);
    step(&mut ui, &mut shell, 1.9, None, false, false, touch);
    assert!(shell.drawer_open);
    assert!(shell.chat_active());
    assert!(shell.ime_target.is_none());
    shell.go_home(2.);
    shell.sys.shell_style = settings::ShellStyle::Android;
    assert_eq!(shell.nav_bar_height(), 24.);
    assert_eq!(shell.nav_touch_height(), 34.);
    step(&mut ui, &mut shell, 2.5, None, false, false, touch);
    assert!(ui.semantics().iter().any(|node| node.label.as_ref() == "Home gesture"));
}

#[test]
fn phone_tile_page_and_return_use_projective_frames_with_fixed_navigation() {
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::WindowsPhone;
    let bounds = Rect { x: 0., y: 0., width: 411., height: 846. };
    let mut check = |shell: &mut LauncherDemo, time| {
        let input = Input { time, ..Default::default() };
        let commands = ui.frame(input, bounds, 0., |f| {
            shell.show(f, bounds.width, bounds.height, input, &mut String::new());
        });
        assert!(commands.iter().any(|cmd| matches!(cmd, bhoo::DrawCommand::PushProjective { .. })), "at {time}");
        assert!(ui.semantics().iter().any(|n| n.label.as_ref() == "Start" && n.bounds.y == 799.));
    };
    shell.open_app(AppId::Settings, 0.);
    check(&mut shell, 0.11);
    check(&mut shell, 0.54);
    shell.go_home(1.);
    check(&mut shell, 1.08);
    check(&mut shell, 1.35);
    shell.open_app(AppId::Clock, 2.);
    check(&mut shell, 2.5);
}

#[test]
fn metro_back_hold_switches_tasks_and_list_swipes_both_ways() {
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::WindowsPhone;
    let touch = PointerKind::Touch;
    step(&mut ui, &mut shell, 0., None, false, false, touch);
    for (time, start, end, open) in [(0.1, 350., 50., true), (0.8, 50., 350., false)] {
        step(&mut ui, &mut shell, time, Some([start, 350.]), true, false, touch);
        step(&mut ui, &mut shell, time + 0.1, Some([end, 350.]), false, false, touch);
        step(&mut ui, &mut shell, time + 0.15, Some([end, 350.]), false, true, touch);
        step(&mut ui, &mut shell, time + 0.6, None, false, false, touch);
        assert_eq!(shell.drawer_open, open);
    }
    shell.open_app(AppId::Settings, 1.5);
    step(&mut ui, &mut shell, 2.5, None, false, false, touch);
    let point = Some([70., 820.]);
    step(&mut ui, &mut shell, 2.6, point, true, false, touch);
    step(&mut ui, &mut shell, 3.2, point, false, false, touch);
    step(&mut ui, &mut shell, 3.3, point, false, true, touch);
    step(&mut ui, &mut shell, 4., None, false, false, touch);
    assert_eq!(shell.mode, ShellMode::Overview);
    let target = ui.semantics().iter().find(|node| node.label.as_ref() == "Resume Settings").unwrap().bounds;
    let center = Some([target.x + target.width / 2., target.y + target.height / 2.]);
    step(&mut ui, &mut shell, 4.1, center, true, false, touch);
    step(&mut ui, &mut shell, 4.2, center, false, true, touch);
    assert_eq!(shell.mode, ShellMode::Fullscreen(AppId::Settings));
}

#[test]
fn start_can_scroll_to_the_last_tile_in_every_background_mode() {
    for style in [settings::ShellStyle::WindowsPhone, settings::ShellStyle::Windows8] {
        check_start_scroll(style);
    }
}

fn check_start_scroll(style: settings::ShellStyle) {
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = style;
    shell.home_icons.extend(AppId::ALL.iter().enumerate().map(|(i, app)| (1, i, HomeApp::Builtin(*app))));
    let mut ui = Ui::default();
    let touch = PointerKind::Touch;
    use settings::StartBackground::*;
    for (i, background) in [FullScreen, Tiles, Accent].into_iter().enumerate() {
        shell.sys.start_background = background;
        shell.start_scroll = 0.;
        let t = i as f64;
        step(&mut ui, &mut shell, t, None, false, false, touch);
        let limit = shell.last_scroll_max[ScrollTarget::Start as usize];
        assert!(limit > 0.);
        step(&mut ui, &mut shell, t + 0.1, Some([160., 670.]), true, false, touch);
        step(&mut ui, &mut shell, t + 0.2, Some([160., 375.]), false, false, touch);
        let drag = (shell.press_ctx, shell.gesture, shell.start_scroll);
        step(&mut ui, &mut shell, t + 0.3, Some([160., 80.]), false, false, touch);
        step(&mut ui, &mut shell, t + 0.4, Some([160., 80.]), false, true, touch);
        assert!(shell.start_scroll > 0. && shell.start_scroll <= limit, "{background:?} {drag:?} end {} / {limit}", shell.start_scroll);
        assert!(!shell.drawer_open);
        assert_eq!(shell.mode, ShellMode::Home);
        shell.scroll_fling = None;
        shell.start_scroll = limit;
        step(&mut ui, &mut shell, t + 0.6, None, false, false, touch);
        let list = ui.semantics().iter().find(|node| node.label.as_ref() == "All apps").unwrap().bounds;
        assert!(list.y > 690. && list.y + list.height < 810.);
    }
}

#[test]
fn metro_settings_turns_nested_pages_both_ways_and_honors_motion_scale() {
    use settings::SettingsPage as Page;
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::Windows8;
    shell.set_capture_preset("settings");
    let bounds = Rect { x: 0., y: 0., width: 411., height: 846. };
    let mut projections = |shell: &mut LauncherDemo, time| {
        let input = Input { time, ..Default::default() };
        let commands = ui.frame(input, bounds, 0., |f| {
            shell.show(f, bounds.width, bounds.height, input, &mut String::new());
        });
        commands.iter().filter(|cmd| matches!(cmd, bhoo::DrawCommand::PushProjective { .. })).count()
    };
    let mut t = 0.;
    let path = [Page::Network, Page::Internet, Page::WifiPreferences];
    for page in path {
        shell.settings_app.navigate(page.clone(), t);
        assert_eq!(projections(&mut shell, t + 0.03), 1, "depart for {page:?}");
        assert!(projections(&mut shell, t + 0.14) >= 2, "enter {page:?}");
        assert_eq!(projections(&mut shell, t + 0.4), 0);
        t += 0.5;
    }
    for page in [Page::Internet, Page::Network, Page::Home] {
        shell.go_back(t);
        assert!(projections(&mut shell, t + 0.1) > 0, "{page:?}");
        assert_eq!(projections(&mut shell, t + 0.4), 0);
        assert_eq!(shell.settings_app.current_page(), page);
        t += 0.5;
    }
    shell.settings_app.navigate(Page::Search, t);
    assert!(projections(&mut shell, t + 0.1) > 0);
    shell.sys.anim_scale_idx = 0;
    shell.settings_app.navigate(Page::Display, t + 0.5);
    assert_eq!(projections(&mut shell, t + 0.6), 0);
    shell.sys.anim_scale_idx = 2;
    shell.sys.shell_style = settings::ShellStyle::Android;
    shell.settings_app.navigate(Page::Notifications, t + 1.);
    assert_eq!(projections(&mut shell, t + 1.1), 0);
}

#[test]
fn metro_display_timeout_dialog_turns_on_open_and_back() {
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::Windows8;
    shell.set_capture_preset("settings_display");
    let touch = PointerKind::Touch;
    step(&mut ui, &mut shell, 0., None, false, false, touch);
    let row = ui.semantics().iter().find(|n| n.label.as_ref() == "Screen timeout").unwrap().bounds;
    let pt = Some([row.x + row.width * 0.5, row.y + row.height * 0.5]);
    step(&mut ui, &mut shell, 0.1, pt, true, false, touch);
    step(&mut ui, &mut shell, 0.15, pt, false, true, touch);
    assert!(shell.settings_app.is_dialog_open());
    let bounds = Rect { x: 0., y: 0., width: 411., height: 846. };
    for (time, moving) in [(0.23, true), (0.5, false), (0.68, true), (0.9, false)] {
        if time == 0.68 {
            shell.go_back(0.6);
        }
        let input = Input { time, ..Default::default() };
        let commands = ui.frame(input, bounds, 0., |f| {
            shell.show(f, bounds.width, bounds.height, input, &mut String::new());
        });
        assert_eq!(commands.iter().any(|cmd| matches!(cmd, bhoo::DrawCommand::PushProjective { .. })), moving);
    }
    assert!(!shell.settings_app.is_dialog_open());
    assert_eq!(shell.settings_app.current_page(), settings::SettingsPage::Display);
}

#[test]
fn windows_eight_groups_swipe_zoom_launch_and_restore() {
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::Grouped;
    let touch = PointerKind::Touch;
    let tap = |ui: &mut Ui, shell: &mut LauncherDemo, label: &str, time: f64| {
        let b = ui.semantics().iter().find(|node| node.enabled && node.label.as_ref() == label)
            .unwrap_or_else(|| panic!("missing {label}")).bounds;
        let point = Some([b.x + b.width * 0.5, b.y + b.height * 0.5]);
        step(ui, shell, time, point, true, false, touch);
        step(ui, shell, time + 0.05, point, false, true, touch);
        step(ui, shell, time + 0.5, None, false, false, touch);
    };
    step(&mut ui, &mut shell, 0., None, false, false, touch);
    let first = shell.start_layout(shell.last_phone_rect, 31., 47.);
    assert!(first.groups.len() >= 2);
    step(&mut ui, &mut shell, 0.1, Some([320., 310.]), true, false, touch);
    step(&mut ui, &mut shell, 0.2, Some([60., 310.]), false, false, touch);
    step(&mut ui, &mut shell, 0.25, Some([60., 310.]), false, true, touch);
    step(&mut ui, &mut shell, 0.7, None, false, false, touch);
    assert!(!shell.drawer_open);
    assert!(shell.tile_groups.can_go_back());
    let second = shell.start_layout(shell.last_phone_rect, 31., 47.);
    // The pager also lays out neighboring tiles just outside the viewport.
    let leading = second.apps.iter().find(|(_, r, _)| r.x >= shell.last_phone_rect.x).unwrap();
    assert_ne!(first.apps[0].0, leading.0);
    assert!((first.apps[0].1.x - leading.1.x).abs() < 1.);
    tap(&mut ui, &mut shell, "Groups", 1.);
    assert!(shell.tile_groups.directory);
    tap(&mut ui, &mut shell, &first.groups[0], 2.);
    assert!(!shell.tile_groups.can_go_back());
    tap(&mut ui, &mut shell, "Settings", 3.);
    assert_eq!(shell.mode, ShellMode::Fullscreen(AppId::Settings));
    step(&mut ui, &mut shell, 4., None, false, false, touch);
    shell.go_home(4.1);
    step(&mut ui, &mut shell, 5., None, false, false, touch);
    tap(&mut ui, &mut shell, "All apps", 5.1);
    assert!(shell.drawer_open);
}

#[test]
fn wp8_uses_libbhoo_rectangles_for_scroll_and_launch() {
    use bhoo::systems::metro::{self, Span, wp8};
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::Windows8;
    for (width, height) in [(360., 690.), (846., 411.), (411., 846.)] {
        let view = metro::rect(0., 0., width, height);
        let layout = shell.start_layout(view, 31., 47.);
        assert!(layout.groups.is_empty());
        let w = (width - 24_f32).min(620.);
        let expected = wp8::StartGrid {
            area: metro::rect((width - w) / 2., 39., w, height - 86.),
            gap: 6.,
        }.pack(shell.start_pins().into_iter().map(|(_, span)| span));
        assert_eq!(layout.apps.iter().map(|tile| tile.1).collect::<Vec<_>>(), expected);
        let row = &layout.apps[2..6];
        assert!(row.iter().all(|(_, r, span)| *span == Span::Small && r.y == row[0].1.y));
        assert_eq!(row[3].1.x + row[3].1.width, (width + w) / 2.);
        assert!(layout.limit > 0.);
        shell.start_scroll = layout.limit;
        let end = shell.start_layout(view, 31., 47.);
        assert!(end.all_apps.y + end.all_apps.height <= height - 47.);
        assert_eq!(end.apps[0].1.y, expected[0].y - layout.limit);
        shell.start_scroll = 0.;
    }
    let mut ui = Ui::default();
    let touch = PointerKind::Touch;
    step(&mut ui, &mut shell, 0., None, false, false, touch);
    let r = ui.semantics().iter().find(|n| n.enabled && n.label.as_ref() == "Settings").unwrap().bounds;
    assert!(r.width < 100.);
    let point = Some([r.x + r.width / 2., r.y + r.height / 2.]);
    step(&mut ui, &mut shell, 0.1, point, true, false, touch);
    step(&mut ui, &mut shell, 0.16, point, false, true, touch);
    step(&mut ui, &mut shell, 1.5, None, false, false, touch);
    assert_eq!(shell.mode, ShellMode::Fullscreen(AppId::Settings));
}

#[test]
fn windows_eight_grid_fits_landscape_and_preserves_phone_pins() {
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    let pins = shell.home_icons.clone();
    shell.sys.shell_style = settings::ShellStyle::Grouped;
    for (width, height) in [(360., 800.), (846., 411.), (1280., 720.)] {
        let layout = shell.start_layout(Rect { x: 0., y: 0., width, height }, 31., 47.);
        assert!(!layout.apps.is_empty());
        for (_, cell, _) in layout.apps {
            assert!(cell.y >= 31. && cell.y + cell.height <= height - 47.);
            assert!(cell.height > 64. && cell.width > 64.);
        }
    }
    assert_eq!(pins, shell.home_icons);
}

#[test]
fn start_editor_holds_drag_resize_unpin_and_pin_from_apps() {
    use bhoo::systems::metro::Span;
    for style in [settings::ShellStyle::WindowsPhone, settings::ShellStyle::Windows8, settings::ShellStyle::Grouped] {
        let mut ui = Ui::default();
        let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
        shell.sys.shell_style = style;
        shell.sys.lock_layout = false;
        let original = shell.start_pins();
        let first = original[0].0.clone();
        let home = shell.home_icons.clone();
        let touch = PointerKind::Touch;
        let center = |r: Rect| [r.x + r.width * 0.5, r.y + r.height * 0.5];
        let tap = |ui: &mut Ui, shell: &mut LauncherDemo, label: &str, time: f64| {
            let r = ui.semantics().iter().find(|node| node.enabled && node.label.as_ref() == label)
                .unwrap_or_else(|| panic!("missing {label} on {style:?}")).bounds;
            step(ui, shell, time, Some(center(r)), true, false, touch);
            step(ui, shell, time + 0.05, Some(center(r)), false, true, touch);
            step(ui, shell, time + 0.5, None, false, false, touch);
        };
        step(&mut ui, &mut shell, 0., None, false, false, touch);
        let point = |name: &str| center(ui.semantics().iter()
            .find(|n| n.enabled && n.label.as_ref() == name).unwrap().bounds);
        let src = point(shell.home_shortcut_name(&first));
        let dst = point(shell.home_shortcut_name(&original[1].0));
        step(&mut ui, &mut shell, 0.1, Some(src), true, false, touch);
        step(&mut ui, &mut shell, 0.6, Some(src), false, false, touch);
        assert!(shell.start_editor.active);
        step(&mut ui, &mut shell, 0.7, Some(dst), false, false, touch);
        step(&mut ui, &mut shell, 0.8, Some(dst), false, true, touch);
        step(&mut ui, &mut shell, 0.9, None, false, false, touch);
        assert_eq!(shell.mode, ShellMode::Home);
        if style.profile().start_grid != settings::StartGrid::Free {
            assert_eq!(shell.start_pins()[1].0, first);
        } else {
            assert_eq!(shell.start_editor.positions(&shell.start_pins())[0][0], 2);
        }
        step(&mut ui, &mut shell, 1.9, None, false, false, touch);
        assert!(!ui.semantics().iter().any(|n| matches!(n.label.as_ref(), "Earlier" | "Later" | "Done")));
        let bounds = |label: &str| ui.semantics().iter().find(|node| node.enabled && node.label.as_ref()==label)
            .unwrap_or_else(|| panic!("missing {label}")).bounds;
        let selected = bounds(shell.home_shortcut_name(&first));
        for (label,y) in [("Resize",selected.y+selected.height),("Unpin",selected.y)] {
            let [cx,cy] = center(bounds(label));
            assert!((cx-selected.x-selected.width).abs()<4. && (cy-y).abs()<4.);
        }
        tap(&mut ui, &mut shell, "Resize", 2.);
        assert!(shell.start_pins().contains(&(first.clone(), Span::Wide)));
        tap(&mut ui, &mut shell, "Unpin", 3.);
        assert!(!shell.start_pins().iter().any(|(app, _)| app == &first));
        shell.drawer_open = true;
        shell.drawer_anim.set(1., 4., 0.2, 0.2);
        step(&mut ui, &mut shell, 5., None, false, false, touch);
        let (app, rect, _) = shell.last_drawer_icon_rects.iter().find(|(a, r, _)|
            r.height > 42. && !shell.start_pins().iter().any(|(pin, _)| a == pin)).unwrap().clone();
        let row = Some(center(rect));
        step(&mut ui, &mut shell, 5.1, row, true, false, touch);
        step(&mut ui, &mut shell, 5.6, row, false, false, touch);
        step(&mut ui, &mut shell, 5.7, row, false, true, touch);
        assert_eq!(shell.mode, ShellMode::Home);
        tap(&mut ui, &mut shell, "Pin to Start", 6.);
        assert_eq!(shell.start_pins().last().unwrap().0, app);
        assert!(!shell.drawer_open && !shell.start_editor.active);
        assert_eq!(shell.home_icons, home);
        for other in settings::ShellStyle::ALL {
            if other.profile().start_grid != style.profile().start_grid {
                assert!(shell.start_editor.layout(other.profile().start_grid).is_none());
            }
        }
    }
}

#[test]
fn start_edit_matches_libbhoo_motion_and_exits_on_empty_space() {
    use bhoo::systems::metro::edit;
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::WindowsPhone;
    shell.sys.lock_layout = false;
    let touch = PointerKind::Touch;
    let bounds = |ui: &Ui, label: &str| ui.semantics().iter()
        .find(|node| node.label.as_ref()==label && node.enabled).unwrap().bounds;
    step(&mut ui, &mut shell, 0., None, false, false, touch);
    let initial = bounds(&ui,"Phone");
    let neighbor = bounds(&ui,"Messages");
    let press = Some([initial.x+45.,initial.y+45.]);
    step(&mut ui, &mut shell, 0.1, press, true, false, touch);
    step(&mut ui, &mut shell, 0.61, press, false, false, touch);
    step(&mut ui, &mut shell, 0.7, press, false, true, touch);
    step(&mut ui, &mut shell, 1.65, None, false, false, touch);
    assert_eq!(bounds(&ui,"Phone").width,initial.width);
    let expected = edit::tile_bounds(neighbor,[205.5,415.],1.,false);
    let actual = bounds(&ui,"Messages");
    assert!((actual.width-expected.width).abs()<0.1);
    assert!((actual.x-expected.x).abs()<2.);
    let blank = Some([200.,730.]);
    step(&mut ui, &mut shell, 1.7, blank, true, false, touch);
    step(&mut ui, &mut shell, 1.8, blank, false, true, touch);
    step(&mut ui, &mut shell, 2.5, None, false, false, touch);
    assert!(!shell.start_editor.active);
    assert_eq!(bounds(&ui,"Phone"),initial);
    assert_eq!(shell.mode, ShellMode::Home);
}

#[test]
fn start_insert_dwell_edge_pan_and_cancel_preserve_layout() {
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::WindowsPhone;
    shell.home_icons.extend(AppId::ALL.iter().enumerate().map(|(i,a)|(1,i,HomeApp::Builtin(*a))));
    let mut ui=Ui::default();
    let touch=PointerKind::Touch;
    let src=Some([68.,95.]);
    step(&mut ui,&mut shell,0.,None,false,false,touch);
    step(&mut ui,&mut shell,0.1,src,true,false,touch);
    step(&mut ui,&mut shell,0.65,src,false,false,touch);
    step(&mut ui,&mut shell,1.8,src,false,false,touch);
    let before=shell.start_pins();
    let positions=shell.start_editor.positions(&before);
    let view=Rect{x:0.,y:31.,width:411.,height:768.};
    let middle=[205.,415.+(39.+392./3.-2.5-415.)*0.9];
    shell.carry_tile(view,middle,2.);
    assert!(shell.start_editor.strip.is_none());
    shell.carry_tile(view,middle,2.7);
    assert!(shell.start_editor.strip.is_some());
    shell.carry_tile(view,[205.,792.],3.);
    shell.carry_tile(view,[205.,792.],3.2);
    assert!(shell.start_scroll>0.);
    shell.drop_tile(view,false,3.3);
    assert_eq!(positions,shell.start_editor.positions(&shell.start_pins()));
    assert!(shell.start_editor.drag.is_none() && shell.start_editor.strip.is_none());
}

#[test]
fn spectre_double_tap_lowers_current_app_and_restores_from_gap() {
    for style in [settings::ShellStyle::WindowsPhone, settings::ShellStyle::Windows8, settings::ShellStyle::Grouped] {
        let mut ui = Ui::default();
        let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
        shell.sys.shell_style = style;
        shell.sys.anim_scale_idx = 2;
        shell.set_capture_preset("settings_display");
        let touch = PointerKind::Touch;
        let tap = |ui: &mut Ui, shell: &mut LauncherDemo, point, t| {
            step(ui, shell, t, Some(point), true, false, touch);
            step(ui, shell, t + 0.04, Some(point), false, true, touch);
        };
        let bounds = |ui: &Ui, label: &str| ui.semantics().iter()
            .find(|n| n.label.as_ref()==label && n.enabled)
            .unwrap_or_else(|| panic!("missing {label}")).bounds;
        step(&mut ui, &mut shell, 1., None, false, false, touch);
        let full = bounds(&ui, "System style");
        let start = bounds(&ui, "Start");
        tap(&mut ui, &mut shell, [205.,820.], 1.1);
        tap(&mut ui, &mut shell, [205.,820.], 1.3);
        step(&mut ui, &mut shell, 1.54, None, false, false, touch);
        assert!((shell.reach.offset - 423. * 0.94).abs() < 0.1);
        step(&mut ui, &mut shell, 2., None, false, false, touch);
        assert_eq!(shell.mode, ShellMode::Fullscreen(AppId::Settings));
        assert_eq!(bounds(&ui, "Start"), start);
        assert_eq!(bounds(&ui, "Restore full height").height, 423.);
        let shifted = bounds(&ui, "System style");
        assert_eq!(shifted, Rect { y: full.y + 423., ..full });
        tap(&mut ui, &mut shell, [205., shifted.y+shifted.height/2.], 2.1);
        step(&mut ui, &mut shell, 2.6, None, false, false, touch);
        assert!(ui.semantics().iter().any(|n| n.label.as_ref()=="Android" && n.role==Role::Radio));
        tap(&mut ui, &mut shell, [200.,140.], 2.7);
        step(&mut ui, &mut shell, 3.4, None, false, false, touch);
        assert_eq!(shell.reach.offset, 0.);
        assert_eq!(shell.mode, ShellMode::Fullscreen(AppId::Settings));
        assert!(!ui.semantics().iter().any(|n| n.label.as_ref()=="Restore full height"));
    }
}

#[test]
fn spectre_double_tap_toggles_with_motion_disabled_and_resets_on_lock() {
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::WindowsPhone;
    shell.sys.anim_scale_idx = 0;
    let touch = PointerKind::Touch;
    step(&mut ui, &mut shell, 0., None, false, false, touch);
    for (t, offset) in [(1.,423.), (2.,0.), (3.,423.)] {
        for at in [t, t+0.15] {
            step(&mut ui, &mut shell, at, Some([205.,820.]), true, false, touch);
            step(&mut ui, &mut shell, at+0.04, Some([205.,820.]), false, true, touch);
        }
        step(&mut ui, &mut shell, t+0.21, None, false, false, touch);
        assert_eq!(shell.reach.offset, offset);
        assert_eq!(shell.mode, ShellMode::Home);
    }
    shell.lockscreen.lock();
    step(&mut ui, &mut shell, 4., None, false, false, touch);
    assert_eq!(shell.reach.offset, 0.);
}

#[test]
fn spectre_cancelled_second_tap_does_not_arm_the_next_tap() {
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::WindowsPhone;
    shell.set_capture_preset("settings");
    let touch = PointerKind::Touch;
    let pos = Some([205.,820.]);
    step(&mut ui, &mut shell, 0., None, false, false, touch);
    step(&mut ui, &mut shell, 0.1, pos, true, false, touch);
    step(&mut ui, &mut shell, 0.15, pos, false, true, touch);
    step(&mut ui, &mut shell, 0.2, pos, true, false, touch);
    let bounds = shell.last_phone_rect;
    let input = Input { time: 0.25, cancelled: true, pointer_kind: touch, ..Input::default() };
    ui.frame(input, bounds, 0., |f| shell.show(f, bounds.width, bounds.height, input, &mut String::new()));
    step(&mut ui, &mut shell, 0.8, None, false, false, touch);
    assert_eq!(shell.mode, ShellMode::Fullscreen(AppId::Settings));
    step(&mut ui, &mut shell, 1., pos, true, false, touch);
    step(&mut ui, &mut shell, 1.05, pos, false, true, touch);
    step(&mut ui, &mut shell, 1.32, None, false, false, touch);
    assert_eq!(shell.mode, ShellMode::Home);
    assert_eq!(shell.reach.offset, 0.);
}

#[test]
fn native_ime_dismisses_once_and_back_preserves_search() {
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.native_compositor = true;
    shell.drawer_open = true;
    shell.open_ime_for(ID_DRAWER_SEARCH);
    shell.apply_osk_text("map");
    shell.go_back(1.);
    assert!(shell.drawer_open);
    assert_eq!(shell.drawer_search, "map");
    assert!(shell.ime_target.is_none());
    shell.dismiss_ime(1.1);
    shell.open_ime_for(ID_DRAWER_SEARCH);
    shell.go_home(2.);
    let visibility: Vec<_> = shell.take_host_commands().into_iter().filter_map(|cmd| {
        if let HostCommand::SetOskVisible(show) = cmd { Some(show) } else { None }
    }).collect();
    assert_eq!(visibility, [true, false, true, false]);
}

#[test]
fn native_ime_closes_on_context_changes() {
    for action in 0..5 {
        let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
        shell.native_compositor = true;
        shell.open_ime_for(ID_DRAWER_SEARCH);
        match action {
            0 => shell.open_overview(1.),
            1 => shell.settle_shade(1, 1.),
            2 => shell.dismiss_drawer_for_launch(true, 1.),
            3 => shell.apply_osk_key("enter", 1.),
            _ => shell.apply_osk_key("escape", 1.),
        }
        assert!(shell.ime_target.is_none());
        assert!(!shell.ime_pending_open);
        assert!(shell.take_host_commands().iter().any(|cmd| matches!(cmd, HostCommand::SetOskVisible(false))));
    }
}

#[test]
fn native_ime_closes_during_drawer_exit_even_while_field_is_painted() {
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    let mut ui = Ui::default();
    shell.native_compositor = true;
    shell.drawer_open = true;
    shell.drawer_anim.snap(1.);
    shell.open_ime_for(ID_DRAWER_SEARCH);
    step(&mut ui, &mut shell, 0., None, false, false, PointerKind::Touch);
    assert_eq!(shell.ime_target, Some(ID_DRAWER_SEARCH));
    shell.drawer_open = false;
    shell.drawer_anim.set(0., 1., 0.28, 0.22);
    step(&mut ui, &mut shell, 1.01, None, false, false, PointerKind::Touch);
    assert!(shell.ime_target.is_none());
    assert!(shell.take_host_commands().contains(&HostCommand::SetOskVisible(false)));
}

#[test]
fn metro_short_drag_and_flick_page_without_committing_jitter() {
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::WindowsPhone;
    let touch = PointerKind::Touch;
    step(&mut ui, &mut shell, 0., None, false, false, touch);
    for (time, delta, duration, open) in [
        (0.1, -18., 0.18, false),
        (1.1, -72., 0.25, true),
        (2.1, 18., 0.18, true),
        (3.1, 72., 0.25, false),
        (4.1, -35., 0.05, true),
        (5.1, 35., 0.05, false),
    ] {
        let start = [200., 350.];
        let end = [200. + delta, 351.];
        step(&mut ui, &mut shell, time, Some(start), true, false, touch);
        step(&mut ui, &mut shell, time + duration, Some(end), false, false, touch);
        step(&mut ui, &mut shell, time + duration + 0.01, Some(end), false, true, touch);
        step(&mut ui, &mut shell, time + 0.85, None, false, false, touch);
        assert_eq!(shell.drawer_open, open, "displacement {delta}");
    }
}

#[test]
fn metro_finder_filters_clears_and_launches_above_native_keyboard() {
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::WindowsPhone;
    shell.set_native_compositor(true);
    let touch = PointerKind::Touch;
    let tap = |ui: &mut Ui, shell: &mut LauncherDemo, label: &str, time: f64| {
        let bounds = ui.semantics().iter().find(|node| node.label.as_ref() == label && node.enabled)
            .unwrap_or_else(|| panic!("missing {label}")).bounds;
        let point = [bounds.x + bounds.width * 0.5, bounds.y + bounds.height * 0.5];
        step(ui, shell, time, Some(point), true, false, touch);
        step(ui, shell, time + 0.05, Some(point), false, true, touch);
    };
    shell.drawer_open = true;
    shell.drawer_anim.snap(1.);
    step(&mut ui, &mut shell, 0., None, false, false, touch);
    tap(&mut ui, &mut shell, "Search apps", 0.1);
    shell.osk_inset = 320.;
    step(&mut ui, &mut shell, 0.5, None, false, false, touch);
    assert!(shell.metro_search.is_some());
    assert!(shell.last_drawer_icon_rects.is_empty());
    assert_eq!(shell.ime_target, Some(ID_DRAWER_SEARCH));
    let field = shell.last_ime_field_rect;
    assert!(field.y > 440. && field.y + field.height <= 526.);
    shell.apply_osk_text("zzz");
    step(&mut ui, &mut shell, 0.6, None, false, false, touch);
    tap(&mut ui, &mut shell, "Clear search", 0.8);
    assert_eq!(shell.drawer_search, "");
    shell.apply_osk_text("Sett");
    step(&mut ui, &mut shell, 1., None, false, false, touch);
    step(&mut ui, &mut shell, 2.5, None, false, false, touch);
    assert_eq!(shell.last_drawer_icon_rects.len(), 1);
    tap(&mut ui, &mut shell, "Settings", 2.6);
    assert!(shell.metro_search.is_none());
    assert!(shell.ime_target.is_none());
    assert!(shell.take_host_commands().iter().any(|c| matches!(c, HostCommand::SetOskVisible(false))));
}

#[test]
fn metro_list_search_returns_to_unfiltered_list() {
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::Windows8;
    shell.drawer_open = true;
    shell.drawer_anim.snap(1.);
    let touch = PointerKind::Touch;
    step(&mut ui, &mut shell, 0., None, false, false, touch);
    let field = ui.semantics().iter().find(|n| n.id == ID_DRAWER_SEARCH).unwrap().bounds;
    let point = Some([field.x + 12., field.y + 20.]);
    step(&mut ui, &mut shell, 0.1, point, true, false, touch);
    step(&mut ui, &mut shell, 0.16, point, false, true, touch);
    step(&mut ui, &mut shell, 0.6, None, false, false, touch);
    assert!(shell.metro_search.is_some());
    shell.apply_osk_text("Clock");
    shell.go_back(0.7);
    step(&mut ui, &mut shell, 1.2, None, false, false, touch);
    assert!(shell.drawer_open && shell.drawer_search.is_empty());
    assert!(shell.ime_target.is_none() && shell.metro_search.is_none());
    assert!(shell.last_drawer_icon_rects.len() > 1);
}

#[test]
fn metro_cortana_menu_follows_finder_motion_and_back_closes_only_the_pane() {
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::WindowsPhone;
    shell.sys.anim_scale_idx = SystemState::ANIMATION_SCALES.iter().position(|&s| s == 1.).unwrap();
    shell.set_native_compositor(true);
    let touch = PointerKind::Touch;
    let bounds = |ui: &Ui, label: &str| ui.semantics().iter()
        .find(|n| n.label.as_ref() == label && n.enabled).map(|n| n.bounds);
    let tap = |ui: &mut Ui, shell: &mut LauncherDemo, label: &str, time: f64| {
        let r = bounds(ui, label).unwrap();
        let point = [r.x + r.width / 2., r.y + r.height / 2.];
        step(ui, shell, time, Some(point), true, false, touch);
        step(ui, shell, time + 0.05, Some(point), false, true, touch);
    };
    step(&mut ui, &mut shell, 0., None, false, false, touch);
    tap(&mut ui, &mut shell, "Search", 0.1);
    step(&mut ui, &mut shell, 0.55, None, false, false, touch);
    assert!(bounds(&ui, "Search menu").is_none());
    step(&mut ui, &mut shell, 0.15 + 0.70, None, false, false, touch);
    let moving = bounds(&ui, "Search menu").unwrap();
    step(&mut ui, &mut shell, 1.35, None, false, false, touch);
    let settled = bounds(&ui, "Search menu").unwrap();
    assert_eq!((settled.width, settled.height), (48., 48.));
    assert!((moving.y - settled.y - 20.8).abs() < 0.1);
    tap(&mut ui, &mut shell, "Search menu", 2.);
    step(&mut ui, &mut shell, 2.7, None, false, false, touch);
    let apps = bounds(&ui, "Apps").unwrap();
    assert!(apps.y >= settled.y + settled.height);
    assert_eq!(apps.width, 256.);
    assert!(bounds(&ui, "Cortana").unwrap().y > apps.y);
    assert!(bounds(&ui, "+ New chat").is_some());
    shell.go_back(2.8);
    step(&mut ui, &mut shell, 3., None, false, false, touch);
    assert!(shell.chat_active() && bounds(&ui, "Apps").is_none());
    tap(&mut ui, &mut shell, "Search menu", 3.1);
    step(&mut ui, &mut shell, 3.8, None, false, false, touch);
    tap(&mut ui, &mut shell, "Dismiss menu", 4.);
    step(&mut ui, &mut shell, 4.3, None, false, false, touch);
    assert!(shell.chat_active() && bounds(&ui, "Apps").is_none());
    tap(&mut ui, &mut shell, "Select model", 4.5);
    step(&mut ui, &mut shell, 5.2, None, false, false, touch);
    assert!(bounds(&ui, "Apps").is_none());
    tap(&mut ui, &mut shell, "OpenCode · Free", 5.4);
    step(&mut ui, &mut shell, 5.8, None, false, false, touch);
    assert!(bounds(&ui, "OpenCode · Free").is_none());
}

#[test]
fn metro_chat_keeps_app_queries_and_drafts_separate() {
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::WindowsPhone;
    shell.set_native_compositor(true);
    let touch = PointerKind::Touch;
    let tap = |ui: &mut Ui, shell: &mut LauncherDemo, label: &str, time: f64| {
        let bounds = ui.semantics().iter().find(|node| node.label.as_ref() == label && node.enabled)
            .unwrap_or_else(|| panic!("missing {label}")).bounds;
        let point = [bounds.x + bounds.width * 0.5, bounds.y + bounds.height * 0.5];
        step(ui, shell, time, Some(point), true, false, touch);
        step(ui, shell, time + 0.05, Some(point), false, true, touch);
        step(ui, shell, time + 0.15, None, false, false, touch);
    };
    step(&mut ui, &mut shell, 0., None, false, false, touch);
    tap(&mut ui, &mut shell, "Search", 0.1);
    assert!(shell.chat_active() && shell.ime_target.is_none());
    assert!(shell.last_drawer_icon_rects.is_empty());
    assert!(!ui.semantics().iter().any(|node| node.label.as_ref() == "Apps"));
    tap(&mut ui, &mut shell, "Message Cortana", 0.35);
    shell.osk_inset = 320.;
    shell.apply_osk_text("hello");
    step(&mut ui, &mut shell, 0.6, None, false, false, touch);
    assert!(!shell.chat_waiting());
    assert!(ui.semantics().iter().any(|n| n.label.as_ref()=="Send" && n.enabled));
    tap(&mut ui, &mut shell, "Search menu", 0.8);
    tap(&mut ui, &mut shell, "Apps", 1.1);
    assert!(!shell.chat_active() && shell.drawer_search.is_empty());
    shell.apply_osk_text("Settings");
    tap(&mut ui, &mut shell, "Search menu", 1.4);
    tap(&mut ui, &mut shell, "Cortana", 1.7);
    assert_eq!(shell.drawer_search,"hello");
    tap(&mut ui, &mut shell, "Search menu", 2.0);
    tap(&mut ui, &mut shell, "Apps", 2.3);
    assert_eq!(shell.drawer_search,"Settings");
    shell.go_back(2.6);
    assert!(shell.metro_search.is_none() && shell.drawer_search.is_empty());
}

#[test]
fn metro_action_center_parks_with_working_controls_and_resumes_from_handle() {
    let mut ui = Ui::default();
    let mut shell = Box::new(LauncherDemo::<NoopEmbeddedApps>::default());
    shell.sys.shell_style = settings::ShellStyle::WindowsPhone;
    shell.qs_tiles.retain(|kind| *kind != QsTileKind::Dnd);
    shell.qs_tiles.insert(0, QsTileKind::Dnd);
    let touch = PointerKind::Touch;
    let drag = |ui: &mut Ui, shell: &mut LauncherDemo, time: f64, start, end| {
        step(ui, shell, time, Some([200., start]), true, false, touch);
        step(ui, shell, time + 0.32, Some([200., end]), false, false, touch);
        step(ui, shell, time + 0.52, Some([200., end]), false, true, touch);
        step(ui, shell, time + 0.95, None, false, false, touch);
    };
    let tap = |ui: &mut Ui, shell: &mut LauncherDemo, time: f64, pt| {
        step(ui, shell, time, Some(pt), true, false, touch);
        step(ui, shell, time + 0.05, Some(pt), false, true, touch);
    };
    step(&mut ui, &mut shell, 0., None, false, false, touch);
    drag(&mut ui, &mut shell, 0.1, 10., 65.);
    assert_eq!(shell.shade_stage, 0);
    drag(&mut ui, &mut shell, 1.2, 10., 330.);
    let stop = shell.shade_anim.value;
    assert!((0.3..0.45).contains(&stop));
    assert_eq!(shell.shade_stage, 1);
    let bottom = 846. * stop;
    assert!(!shell.last_notif_rects.is_empty());
    assert!(shell.last_notif_rects.iter().all(|(_,_,r)| r.y + r.height < bottom));
    let tile = ui.semantics().iter().find(|n| n.enabled && n.label.as_ref()=="Do Not Disturb").unwrap().bounds;
    let before = shell.sys.dnd_enabled;
    tap(&mut ui, &mut shell, 2.3, [tile.x+tile.width/2.,tile.y+tile.height/2.]);
    assert_ne!(shell.sys.dnd_enabled, before);
    assert_eq!(shell.shade_anim.value, stop);
    drag(&mut ui, &mut shell, 2.5, bottom - 8., 730.);
    assert_eq!(shell.shade_anim.value, 1.);
    // A drag on a notification scrolls the list. The handle sits in the
    // bottom strip normally occupied by the phone navigation buttons.
    drag(&mut ui, &mut shell, 3.6, 780., 260.);
    assert_eq!(shell.shade_anim.value, 1.);
    assert!(shell.shade_scroll > 0.);
    drag(&mut ui, &mut shell, 4.7, 838., 300.);
    assert_eq!(shell.shade_anim.value, stop);
    tap(&mut ui, &mut shell, 5.8, [180., 550.]);
    step(&mut ui, &mut shell, 6.3, None, false, false, touch);
    assert!(!shell.notification_shade_visible());
    assert_eq!(shell.mode, ShellMode::Home);
    drag(&mut ui, &mut shell, 6.5, 10., 340.);
    drag(&mut ui, &mut shell, 7.6, bottom - 8., 40.);
    assert!(!shell.notification_shade_visible());
}

#[test]
fn metro_action_center_flick_skips_the_stop_and_short_screens_use_full_height() {
    let phone = Rect { x: 0., y: 0., width: 411., height: 846. };
    assert_eq!(metro_center::release(phone, 0., 0.27, 1100.), 1.);
    assert_eq!(metro_center::release(phone, 1., 0.65, -1100.), 0.);
    assert!(metro_center::peek(Rect { width: 846., height: 411., ..phone }).is_none());
}
