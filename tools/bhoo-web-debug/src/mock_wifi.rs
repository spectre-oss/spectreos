use wisp::settings::{SystemState, state::WifiNetwork};

#[derive(Default)]
pub struct MockWifi {
    enabled: bool,
    initialized: bool,
    last_connected: Option<String>,
    scan_deadline: Option<f64>,
    connection: Option<(String, f64)>,
}

impl MockWifi {
    pub fn advance(&mut self, sys: &mut SystemState, now: f64) {
        sys.wifi_available = true;
        if !self.initialized {
            self.initialized = true;
            sys.wifi_simulated = true;
            sys.wifi_saved_networks.push("Guest Network".into());
        }
        if self.enabled != sys.wifi_enabled {
            self.enabled = sys.wifi_enabled;
            self.connection = None;
            self.scan_deadline = self.enabled.then_some(now + 0.85);
            sys.wifi_scanning = self.enabled;
            sys.wifi_connecting = None;
            sys.wifi_networks.clear();
            sys.wifi_connected = false;
            sys.wifi_signal = 0;
            sys.wifi_name = "Wi-Fi".into();
            sys.wifi_error = None;
        }
        if self.scan_deadline.is_some_and(|deadline| now >= deadline) {
            self.scan_deadline = None;
            sys.wifi_scanning = false;
            sys.wifi_networks = [
                ("Spectre Lab", 92, true),
                ("Guest Network", 73, true),
                ("Offline Lab", 52, false),
            ]
            .map(|(ssid, signal, secured)| WifiNetwork {
                ssid: ssid.into(),
                signal,
                secured,
                connected: false,
                profile: sys.wifi_saved_networks.iter().find(|saved| saved.as_str() == ssid).cloned(),
            })
            .into();
            if sys.wifi_auto_reconnect
                && let Some(ssid) = self.last_connected.clone()
            {
                self.join(sys, ssid, now);
            }
        }
        if self
            .connection
            .as_ref()
            .is_some_and(|(_, deadline)| now >= *deadline)
        {
            let (ssid, _) = self.connection.take().unwrap();
            sys.wifi_connecting = None;
            if ssid == "Offline Lab" {
                sys.wifi_error = Some("Couldn't connect to Offline Lab. Tap to try again.".into());
            } else {
                for network in &mut sys.wifi_networks {
                    network.connected = network.ssid == ssid;
                    if network.connected {
                        network.profile = Some(ssid.clone());
                        sys.wifi_signal = network.signal;
                    }
                }
                sys.wifi_connected = true;
                self.last_connected = Some(ssid.clone());
                if !sys.wifi_saved_networks.contains(&ssid) {
                    sys.wifi_saved_networks.push(ssid.clone());
                }
                sys.wifi_name = ssid;
            }
        }
    }

    pub fn join(&mut self, sys: &mut SystemState, ssid: String, now: f64) {
        sys.wifi_error = None;
        sys.wifi_connecting = Some(ssid.clone());
        self.connection = Some((ssid, now + 1.35));
    }

    pub fn deadline(&self) -> Option<f64> {
        self.scan_deadline
            .or_else(|| self.connection.as_ref().map(|(_, deadline)| *deadline))
    }

    pub fn phase(&self, sys: &SystemState) -> &'static str {
        if !sys.wifi_enabled {
            "off"
        } else if sys.wifi_scanning {
            "scanning"
        } else if sys.wifi_connecting.is_some() {
            "connecting"
        } else if sys.wifi_error.is_some() {
            "failed"
        } else if sys.wifi_connected {
            "connected"
        } else {
            "ready"
        }
    }
}
