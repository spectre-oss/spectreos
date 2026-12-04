use bhoo::{Input, Rect, Ui};
use spectre_settings::{
    DeviceRuntimeInfo, ID_WIFI_PASSWORD, SettingsAction, SettingsApp, SettingsHostContext,
    SettingsPage, SystemState, state::WifiNetwork,
};

#[test]
fn secured_network_opens_native_password_field_and_submits_typed_credential() {
    for profile in [None, Some("saved-profile".to_owned())] {
        let mut ui = Ui::default();
        let mut app = SettingsApp::default();
        let mut sys = SystemState::default();
        sys.wifi_available = true;
        sys.wifi_enabled = true;
        sys.wifi_networks = vec![WifiNetwork {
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
        let bounds = Rect {
            x: 0.,
            y: 0.,
            width: 400.,
            height: 812.,
        };
        app.navigate(SettingsPage::Internet, 0.);
        let mut now = 1.;
        let mut frame = |ui: &mut Ui, app: &mut SettingsApp, mut input: Input| {
            now += 1.;
            input.time = now;
            let mut action = SettingsAction::None;
            let mut focus = None;
            ui.frame(input, bounds, 0., |f| {
                action = app.show(
                    f,
                    bounds,
                    0x4C04_0000_0000_0000,
                    &mut sys,
                    input.pointer,
                    &ctx,
                );
                focus = f.take_text_input_request().map(|(id, _)| id);
            });
            (action, focus)
        };
        let mut tap = |label: &str, ui: &mut Ui, app: &mut SettingsApp| {
            frame(ui, app, Input::default());
            let r = ui
                .semantics()
                .iter()
                .find(|node| node.label.as_ref() == label)
                .unwrap()
                .bounds;
            let pointer = Some([r.x + r.width / 2., r.y + r.height / 2.]);
            frame(
                ui,
                app,
                Input {
                    pointer,
                    pressed: true,
                    ..Input::default()
                },
            );
            frame(
                ui,
                app,
                Input {
                    pointer,
                    released: true,
                    ..Input::default()
                },
            )
        };
        tap("Test AP", &mut ui, &mut app);
        assert_eq!(
            tap("Wi-Fi password", &mut ui, &mut app).1,
            Some(ID_WIFI_PASSWORD)
        );
        app.set_edit_text(ID_WIFI_PASSWORD, "sample network key");
        let (action, _) = tap("Connect", &mut ui, &mut app);
        let SettingsAction::JoinWifi(network, Some(password)) = action else {
            panic!("expected a credentialed connection request");
        };
        assert_eq!(network.ssid, "Test AP");
        assert_eq!(password.0, "sample network key");
        assert!(app.edit_text_for(ID_WIFI_PASSWORD).is_empty());
    }
}
