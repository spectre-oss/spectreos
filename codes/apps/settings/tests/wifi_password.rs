use bhoo::{DrawCommand, Input, Key, KeyInput, Rect, Ui};
use spectre_settings::{
    DeviceRuntimeInfo, ID_WIFI_PASSWORD, SettingsAction, SettingsApp, SettingsHostContext,
    SettingsPage, SystemState, state::WifiNetwork,
};

const BOUNDS: Rect = Rect {
    x: 0.,
    y: 0.,
    width: 400.,
    height: 812.,
};

fn run_frame(
    ui: &mut Ui,
    app: &mut SettingsApp,
    sys: &mut SystemState,
    ctx: &SettingsHostContext<'_>,
    now: &mut f64,
    mut input: Input,
) -> (SettingsAction, Option<u64>, Vec<DrawCommand>) {
    *now += 1.;
    input.time = *now;
    let mut action = SettingsAction::None;
    let mut focus = None;
    let cmds = ui.frame(input, BOUNDS, 0., |f| {
        action = app.show(f, BOUNDS, 0x4C04_0000_0000_0000, sys, input.pointer, ctx);
        focus = f.take_text_input_request().map(|(id, _)| id);
    });
    (action, focus, cmds)
}

fn tap(
    label: &str,
    ui: &mut Ui,
    app: &mut SettingsApp,
    sys: &mut SystemState,
    ctx: &SettingsHostContext<'_>,
    now: &mut f64,
) -> (SettingsAction, Option<u64>, Vec<DrawCommand>) {
    run_frame(ui, app, sys, ctx, now, Input::default());
    let r = ui
        .semantics()
        .iter()
        .find(|node| node.label.as_ref() == label)
        .unwrap()
        .bounds;
    let pointer = Some([r.x + r.width / 2., r.y + r.height / 2.]);
    run_frame(
        ui,
        app,
        sys,
        ctx,
        now,
        Input {
            pointer,
            pressed: true,
            ..Input::default()
        },
    );
    run_frame(
        ui,
        app,
        sys,
        ctx,
        now,
        Input {
            pointer,
            released: true,
            ..Input::default()
        },
    )
}

#[test]
fn saved_network_reuses_profile_and_allows_explicit_password_edit() {
    for profile in [None, Some("saved-profile".to_owned())] {
        let mut ui = Ui::default();
        let mut app = SettingsApp::default();
        let mut sys = SystemState::default();
        sys.wifi_available = true;
        sys.wifi_enabled = true;
        sys.wifi_networks = vec![WifiNetwork {
            link: Default::default(),
            ssid: "Test AP".into(),
            signal: 80,
            secured: true,
            connected: false,
            profile,
        }];
        let device = DeviceRuntimeInfo::default();
        let ctx = SettingsHostContext {
            clock: "10:00",
            date: "",
            apps: &[],
            active_notif_count: 0,
            history: &[],
            device: &device,
            paint_app_icon: None,
            foreground: true,
        };
        app.navigate(SettingsPage::Internet, 0.);
        let mut now = 1.;

        let (action, _, _) = tap("Test AP", &mut ui, &mut app, &mut sys, &ctx, &mut now);
        if sys.wifi_networks[0].profile.is_some() {
            let SettingsAction::JoinWifi(network, None) = action else {
                panic!("expected direct activation of the saved profile");
            };
            assert_eq!(network.profile.as_deref(), Some("saved-profile"));
            tap(
                "Edit Wi-Fi password",
                &mut ui,
                &mut app,
                &mut sys,
                &ctx,
                &mut now,
            );
        }
        let (entry_action, _, cmds) = run_frame(
            &mut ui,
            &mut app,
            &mut sys,
            &ctx,
            &mut now,
            Input::default(),
        );
        assert!(matches!(entry_action, SettingsAction::FocusWifiPassword));
        assert!(cmds.iter().any(|cmd| matches!(
            cmd,
            DrawCommand::RoundedRect { bounds, radius, .. }
            if (bounds.height - 56.0).abs() < 0.5 && (*radius - 12.0).abs() < 0.5
        )));
        assert_eq!(
            tap(
                "Wi-Fi password",
                &mut ui,
                &mut app,
                &mut sys,
                &ctx,
                &mut now
            )
            .1,
            Some(ID_WIFI_PASSWORD)
        );
        app.set_edit_text(ID_WIFI_PASSWORD, "sample network key");
        let (action, _, _) = tap("Connect", &mut ui, &mut app, &mut sys, &ctx, &mut now);
        let SettingsAction::JoinWifi(network, Some(password)) = action else {
            panic!("expected a credentialed connection request");
        };
        assert_eq!(network.ssid, "Test AP");
        assert_eq!(password.0, "sample network key");
        assert!(app.edit_text_for(ID_WIFI_PASSWORD).is_empty());
    }
}

#[test]
fn wifi_password_accepts_hardware_keyboard_and_enter() {
    let mut ui = Ui::default();
    let mut app = SettingsApp::default();
    let mut sys = SystemState::default();
    sys.wifi_available = true;
    sys.wifi_enabled = true;
    sys.wifi_networks = vec![WifiNetwork {
        link: Default::default(),
        ssid: "Office".into(),
        signal: 75,
        secured: true,
        connected: false,
        profile: None,
    }];
    let device = DeviceRuntimeInfo::default();
    let ctx = SettingsHostContext {
        clock: "10:00",
        date: "",
        apps: &[],
        active_notif_count: 0,
        history: &[],
        device: &device,
        paint_app_icon: None,
        foreground: true,
    };
    app.navigate(SettingsPage::Internet, 0.);
    let mut now = 1.;

    tap("Office", &mut ui, &mut app, &mut sys, &ctx, &mut now);
    // First frame on WifiPassword auto-focuses the input field
    let (entry_action, _, _) = run_frame(
        &mut ui,
        &mut app,
        &mut sys,
        &ctx,
        &mut now,
        Input::default(),
    );
    assert!(matches!(entry_action, SettingsAction::FocusWifiPassword));
    for key in [
        Key::Character('a'),
        Key::Character('b'),
        Key::Character('\u{8}'),
        Key::Character('c'),
        Key::Space,
        Key::Character('1'),
    ] {
        run_frame(
            &mut ui,
            &mut app,
            &mut sys,
            &ctx,
            &mut now,
            Input {
                key: Some(KeyInput {
                    key,
                    pressed: true,
                    repeat: false,
                    shift: false,
                }),
                ..Input::default()
            },
        );
    }
    assert_eq!(app.edit_text_for(ID_WIFI_PASSWORD), "ac 1");
    let (action, _, _) = run_frame(
        &mut ui,
        &mut app,
        &mut sys,
        &ctx,
        &mut now,
        Input {
            key: Some(KeyInput {
                key: Key::Enter,
                pressed: true,
                repeat: false,
                shift: false,
            }),
            ..Input::default()
        },
    );
    let SettingsAction::JoinWifi(network, Some(password)) = action else {
        panic!("expected JoinWifi on Enter");
    };
    assert_eq!(network.ssid, "Office");
    assert_eq!(password.0, "ac 1");
}

#[test]
fn wifi_details_issue_scoped_requests_and_confirm_forgetting() {
    use spectre_settings::state::{WifiOperation, WifiQr};
    let mut ui = Ui::default();
    let mut app = SettingsApp::default();
    let mut sys = SystemState::default();
    sys.wifi_available = true;
    sys.wifi_enabled = true;
    sys.wifi_connected = true;
    let network = WifiNetwork {
        signal: 65,
        secured: false,
        connected: true,
        profile: Some("one".into()),
        ssid: "Lab".into(),
        link: Default::default(),
    };
    sys.wifi_networks = vec![network.clone()];
    let device = DeviceRuntimeInfo::default();
    let ctx = SettingsHostContext {
        clock: "10:00",
        date: "",
        apps: &[],
        active_notif_count: 0,
        history: &[],
        device: &device,
        paint_app_icon: None,
        foreground: true,
    };
    let mut now = 1.;
    app.navigate(SettingsPage::Internet, 0.);
    let mut press = |label: &str, app: &mut SettingsApp, sys: &mut SystemState| {
        tap(label, &mut ui, app, sys, &ctx, &mut now).0
    };
    press("Network details", &mut app, &mut sys);
    let result = press("Share", &mut app, &mut sys);
    let SettingsAction::ManageWifi(ap, WifiOperation::Share(request)) = result else {
        panic!("missing Share action")
    };
    assert_eq!(ap.profile, network.profile);
    sys.wifi_qr = Some(std::sync::Arc::new(WifiQr {
        request,
        side: 21,
        modules: vec![0; 441],
    }));
    assert!(app.private_wifi_visible());
    assert!(app.expire_wifi_share(&mut sys, 90.));
    assert!(
        !app.private_wifi_visible() && sys.wifi_qr.is_none() && sys.wifi_share_request.is_none()
    );
    let action = press("Disconnect", &mut app, &mut sys);
    assert!(matches!(
        action,
        SettingsAction::ManageWifi(_, WifiOperation::Disconnect)
    ));
    assert!(sys.wifi_connected, "wait for NetworkManager");
    press("Network details", &mut app, &mut sys);
    assert!(matches!(
        press("Forget", &mut app, &mut sys),
        SettingsAction::None
    ));
    assert!(matches!(
        press("Cancel", &mut app, &mut sys),
        SettingsAction::None
    ));
    assert!(matches!(
        press("Forget", &mut app, &mut sys),
        SettingsAction::None
    ));
    assert!(matches!(
        press("Forget", &mut app, &mut sys),
        SettingsAction::ManageWifi(_, WifiOperation::Forget)
    ));
    sys.wifi_networks[0].secured = true;
    sys.lock_method = spectre_settings::LockMethod::Pin;
    sys.lock_secret = "example".into();
    press("Network details", &mut app, &mut sys);
    assert!(matches!(
        press("Share", &mut app, &mut sys),
        SettingsAction::None
    ));
    assert!(app.private_wifi_visible() && sys.wifi_share_request.is_none());
    app.clear_wifi_share(&mut sys);
    assert!(!app.private_wifi_visible());
}
