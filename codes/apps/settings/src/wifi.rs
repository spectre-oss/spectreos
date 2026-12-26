//! Network details for a selected NetworkManager profile. No settings from
//! this panel are written to Wisp's preference file.
use super::*;
use state::{WifiNetwork, WifiOperation, WifiQr};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_SHARE: AtomicU64 = AtomicU64::new(1);

#[derive(Default, PartialEq, Eq)]
enum Panel {
    #[default]
    Details,
    Forget,
    Verify,
    Share,
}

#[derive(Default)]
pub(super) struct WifiPanel {
    selected: Option<String>,
    panel: Panel,
    entry: String,
    keyboard: SoftKeyboardState,
    error: Option<&'static str>,
    request: Option<u64>,
    expires: f64,
    attempts: u8,
    retry_after: f64,
}

fn security(n: &WifiNetwork) -> &str {
    if !n.secured {
        "Open"
    } else if n.link.security.is_empty() || n.link.security == "--" {
        "Secured"
    } else {
        &n.link.security
    }
}

fn paint_wifi(f: &mut Frame<'_>, r: Rect, secured: bool, p: &Palette) {
    f.paint_system_icon(r, SystemIcon::Wifi, p.on_surface_variant);
    let s = r.width * 0.60;
    let badge = Rect {
        x: r.x + r.width - s * 0.70,
        y: r.y + r.height - s * 0.80,
        width: s,
        height: s,
    };
    f.paint_rect(badge.inset(-1.5), s * 0.30, p.settings_bg);
    if secured {
        let handle = badge.inset(s * 0.19);
        f.paint_rect(handle, s * 0.30, p.on_surface_variant);
        f.paint_rect(handle.inset((s * 0.10).max(1.0)), s * 0.25, p.settings_bg);
        f.paint_rect(
            Rect {
                x: badge.x + s * 0.06,
                y: badge.y + s * 0.44,
                width: s * 0.88,
                height: s * 0.56,
            },
            s * 0.10,
            p.on_surface_variant,
        );
    } else {
        f.paint_system_icon(badge, SystemIcon::LockOpen, p.on_surface_variant);
    }
}

pub(super) fn row(
    f: &mut Frame<'_>,
    id: u64,
    r: Rect,
    n: &WifiNetwork,
    state: &str,
    p: &Palette,
) -> bool {
    let signal = if n.link.device.is_empty() && n.signal == 0 {
        String::new()
    } else {
        format!("  ·  {}%", n.signal)
    };
    let caption = if state.is_empty() {
        format!("{}{signal}", security(n))
    } else {
        format!("{state}  ·  {}{signal}", security(n))
    };
    f.preference_row_at(id, r, &n.ssid, Role::ListItem, p.on_surface, |f, _| {
        paint_wifi(
            f,
            Rect {
                x: r.x + 6.,
                y: r.y + 14.,
                width: 26.,
                height: 26.,
            },
            n.secured,
            p,
        );
        let text = Rect {
            x: r.x + 48.,
            y: r.y + 7.,
            width: (r.width - 54.).max(1.),
            height: 24.,
        };
        f.styled_text(text, &n.ssid, p.on_surface, text_style(16., 500, 0));
        f.styled_text(
            Rect {
                y: r.y + 32.,
                height: 20.,
                ..text
            },
            &caption,
            p.on_surface_variant,
            text_style(13., 400, 0),
        );
    })
    .clicked
}

fn show_qr(f: &mut Frame<'_>, area: Rect, qr: &WifiQr) {
    if !(21..=177).contains(&qr.side) || qr.modules.len() != qr.side * qr.side {
        return;
    }
    // Draw runs directly. No credential-bearing bitmap in the icon cache.
    let cell = (area.width.min(area.height) / (qr.side + 8) as f32)
        .floor()
        .max(1.);
    let side = cell * (qr.side + 8) as f32;
    let x = (area.x + (area.width - side) * 0.5).round();
    let y = (area.y + (area.height - side) * 0.5).round();
    f.paint_rect(
        Rect {
            x,
            y,
            width: side,
            height: side,
        },
        0.,
        Color(255, 255, 255, 255),
    );
    for (i, line) in qr.modules.chunks_exact(qr.side).enumerate() {
        let mut j = 0;
        while j < qr.side {
            if line[j] == 0 {
                j += 1;
                continue;
            }
            let left = j;
            while j < qr.side && line[j] != 0 {
                j += 1;
            }
            f.paint_rect(
                Rect {
                    x: x + (4 + left) as f32 * cell,
                    y: y + (4 + i) as f32 * cell,
                    width: (j - left) as f32 * cell,
                    height: cell,
                },
                0.,
                Color(0, 0, 0, 255),
            );
        }
    }
}

impl WifiPanel {
    pub fn select(&mut self, network: &WifiNetwork) {
        self.cancel();
        self.selected.clone_from(&network.profile);
    }
    pub fn private(&self) -> bool {
        matches!(self.panel, Panel::Verify | Panel::Share)
    }
    pub fn cancel(&mut self) -> bool {
        let was_open = self.panel != Panel::Details;
        self.panel = Panel::Details;
        self.entry.clear();
        self.error = None;
        self.request = None;
        was_open
    }
    pub fn clear_private(&mut self, sys: &mut SystemState) {
        if self.private() {
            self.cancel();
        }
        sys.wifi_qr = None;
        sys.wifi_share_request = None;
    }
    pub fn poll(&mut self, sys: &mut SystemState, foreground: bool, now: f64) {
        if !foreground || !self.private() || now >= self.expires {
            self.clear_private(sys);
        }
    }
    fn selected<'a>(&self, sys: &'a SystemState, ssid: &str) -> Option<&'a WifiNetwork> {
        sys.wifi_networks
            .iter()
            .chain(&sys.wifi_saved_profiles)
            .find(|n| {
                n.ssid == ssid
                    && self
                        .selected
                        .as_ref()
                        .is_none_or(|uuid| n.profile.as_ref() == Some(uuid))
            })
    }
    fn authorize(
        &mut self,
        network: &WifiNetwork,
        sys: &mut SystemState,
        now: f64,
    ) -> SettingsAction {
        self.panel = Panel::Share;
        self.entry.clear();
        self.error = None;
        self.attempts = 0;
        let request = NEXT_SHARE.fetch_add(1, Ordering::Relaxed);
        self.request = Some(request);
        sys.wifi_qr = None;
        sys.wifi_share_request = Some(request);
        self.expires = now + 30.0;
        SettingsAction::ManageWifi(network.clone(), WifiOperation::Share(request))
    }

    fn authenticate(
        &mut self,
        f: &mut Frame<'_>,
        r: Rect,
        p: &Palette,
        sys: &SystemState,
        now: f64,
    ) -> bool {
        let pin = sys.lock_method == LockMethod::Pin;
        let label = if now < self.retry_after {
            "Please wait before trying again"
        } else {
            self.error.unwrap_or(if pin {
                "Confirm PIN to share Wi-Fi"
            } else {
                "Confirm password to share Wi-Fi"
            })
        };
        f.styled_text(
            Rect { height: 36., ..r },
            label,
            p.on_surface,
            text_style(16., 500, 1),
        );
        let field = Rect {
            x: r.x + 22.,
            y: r.y + 44.,
            width: r.width - 44.,
            height: 48.,
        };
        f.paint_rect(field, 14., p.surface_container);
        f.styled_text(
            field,
            &"•".repeat(self.entry.chars().count()),
            p.on_surface,
            text_style(20., 500, 1),
        );
        let input = f.input();
        let event = if pin {
            match paint_pin_keypad(
                f,
                Rect {
                    x: r.x + 14.,
                    y: r.y + 104.,
                    width: r.width - 28.,
                    height: 300.,
                },
                input,
                p.primary,
                p.surface_container,
                p.on_surface,
            ) {
                KeyPadEvent::Digit(ch) => KeyboardEvent::Char(ch),
                KeyPadEvent::Backspace => KeyboardEvent::Backspace,
                KeyPadEvent::Submit => KeyboardEvent::Submit,
                _ => return false,
            }
        } else {
            paint_qwerty_keyboard(
                f,
                Rect {
                    y: r.y + 104.,
                    height: 226.,
                    ..r
                },
                input,
                &mut self.keyboard,
                p.primary,
            )
        };
        if now < self.retry_after {
            return false;
        }
        match event {
            KeyboardEvent::Char(ch) if self.entry.len() < if pin { 12 } else { 32 } => {
                self.entry.push(ch);
                self.error = None;
            }
            KeyboardEvent::Backspace => {
                self.entry.pop();
                self.error = None;
            }
            KeyboardEvent::Submit => {
                let ok = !sys.lock_secret.is_empty() && self.entry == sys.lock_secret;
                self.entry.clear();
                if ok {
                    return true;
                }
                self.error = Some("Could not verify. Try again.");
                self.attempts += 1;
                if self.attempts >= 5 {
                    self.retry_after = now + 30.;
                    self.attempts = 0;
                }
            }
            _ => {}
        }
        false
    }

    pub fn height(&self, sys: &SystemState, ssid: &str) -> f32 {
        if self.panel != Panel::Details {
            return 574.;
        }
        self.selected(sys, ssid)
            .map_or(146., |network| 244. + 66. * details(network).len() as f32)
    }

    pub fn show(
        &mut self,
        f: &mut Frame<'_>,
        r: Rect,
        id: u64,
        sys: &mut SystemState,
        ssid: &str,
        p: &Palette,
        now: f64,
        leave: &mut bool,
    ) -> SettingsAction {
        let x = r.x;
        let y = r.y;
        let w = r.width;
        let Some(network) = self.selected(sys, ssid).cloned() else {
            self.clear_private(sys);
            f.styled_text(
                Rect { height: 64., ..r },
                "This network is no longer available.",
                p.on_surface_variant,
                text_style(15., 400, 1),
            );
            return SettingsAction::None;
        };
        let connected = network.connected && sys.wifi_enabled;
        let saved = network.profile.is_some();
        let center = x + w * 0.5;
        paint_wifi(
            f,
            Rect {
                x: center - 18.,
                y: y + 5.,
                width: 36.,
                height: 36.,
            },
            network.secured,
            p,
        );
        f.styled_text(
            Rect {
                x,
                y: y + 51.,
                width: w,
                height: 32.,
            },
            ssid,
            p.on_surface,
            text_style(20., 500, 1),
        );
        let status = if connected {
            "Connected"
        } else if saved {
            "Saved"
        } else {
            "Not connected"
        };
        f.styled_text(
            Rect {
                x,
                y: y + 82.,
                width: w,
                height: 24.,
            },
            status,
            p.on_surface_variant,
            text_style(14., 400, 1),
        );
        let area = Rect {
            x,
            y: y + 118.,
            width: w,
            height: 412.,
        };
        if self.panel == Panel::Verify {
            if self.authenticate(f, area, p, sys, now) {
                return self.authorize(&network, sys, now);
            }
            return SettingsAction::None;
        }
        if self.panel == Panel::Share {
            if let Some(qr) = &sys.wifi_qr
                && Some(qr.request) == self.request
            {
                show_qr(
                    f,
                    Rect {
                        height: 310.,
                        ..area
                    },
                    qr,
                );
                f.styled_text(
                    Rect {
                        y: y + 438.,
                        height: 44.,
                        ..area
                    },
                    "Scan to join. This code expires in 30 seconds.",
                    p.on_surface_variant,
                    text_style(14., 400, 1),
                );
            } else {
                f.styled_text(
                    Rect {
                        height: 70.,
                        ..area
                    },
                    sys.wifi_error.as_deref().unwrap_or("Preparing QR code…"),
                    p.on_surface_variant,
                    text_style(14., 400, 1),
                );
            }
            if button(
                f,
                id + 4408,
                Rect {
                    y: y + 490.,
                    height: 48.,
                    ..area
                },
                "Done",
                p,
            ) {
                self.clear_private(sys);
            }
            return SettingsAction::None;
        }
        if self.panel == Panel::Forget {
            let message = if connected {
                "Forget this network and disconnect?"
            } else {
                "Forget this saved network?"
            };
            f.styled_text(
                Rect {
                    height: 48.,
                    ..area
                },
                message,
                p.on_surface,
                text_style(16., 500, 1),
            );
            let cancel = Rect {
                x,
                y: y + 189.,
                width: (w - 12.) * 0.5,
                height: 50.,
            };
            if button(f, id + 4406, cancel, "Cancel", p) {
                self.cancel();
            }
            if button(
                f,
                id + 4407,
                Rect {
                    x: x + cancel.width + 12.,
                    ..cancel
                },
                "Forget",
                p,
            ) {
                self.cancel();
                if sys.wifi_simulated {
                    simulate(sys, &network, true);
                    *leave = true;
                } else if saved {
                    *leave = true;
                    return SettingsAction::ManageWifi(network, WifiOperation::Forget);
                }
            }
            return SettingsAction::None;
        }
        let group = Rect {
            x,
            y: y + 122.,
            width: w,
            height: 76.,
        };
        f.paint_rect(group, 24., p.surface_container);
        let section = w / 3.;
        let simulated = sys.wifi_simulated;
        for (i, label, icon, enabled) in [
            (
                0,
                "Forget",
                SystemIcon::Trash,
                saved || (simulated && connected),
            ),
            (
                1,
                "Disconnect",
                SystemIcon::Close,
                connected && (saved || simulated),
            ),
            (2, "Share", SystemIcon::QrCode, saved && !simulated),
        ] {
            let cell = Rect {
                x: x + i as f32 * section,
                width: section,
                ..group
            };
            let response = f.target(id + 4400 + i, cell, label, enabled, Role::Button);
            f.state_layer(response, 0., p.on_surface);
            let tint = if enabled {
                p.on_surface
            } else {
                p.on_surface_variant.opacity(0.45)
            };
            f.paint_system_icon(
                Rect {
                    x: cell.x + (section - 22.) * 0.5,
                    y: cell.y + 13.,
                    width: 22.,
                    height: 22.,
                },
                icon,
                tint,
            );
            f.styled_text(
                Rect {
                    y: cell.y + 40.,
                    height: 24.,
                    ..cell
                },
                label,
                tint,
                text_style(13., 500, 1),
            );
            if i > 0 {
                f.paint_line(
                    [cell.x, cell.y + 8.],
                    [cell.x, cell.y + cell.height - 8.],
                    1.,
                    p.outline.opacity(0.3),
                );
            }
            if enabled && response.clicked {
                self.select(&network);
                match i {
                    0 => self.panel = Panel::Forget,
                    1 if simulated => {
                        simulate(sys, &network, false);
                        *leave = true;
                    }
                    1 => {
                        *leave = true;
                        return SettingsAction::ManageWifi(network, WifiOperation::Disconnect);
                    }
                    _ if !network.secured => return self.authorize(&network, sys, now),
                    _ if sys.lock_method == LockMethod::Swipe || sys.lock_secret.is_empty() => {
                        return SettingsAction::ShowToast(
                            "Set a screen lock to share secured Wi-Fi".into(),
                        );
                    }
                    _ => {
                        self.panel = Panel::Verify;
                        self.expires = now + 60.;
                    }
                }
            }
        }
        let mut top = y + 214.;
        for (icon, name, value) in details(&network) {
            f.paint_system_icon(
                Rect {
                    x: x + 5.,
                    y: top + 18.,
                    width: 24.,
                    height: 24.,
                },
                icon,
                p.on_surface_variant,
            );
            f.styled_text(
                Rect {
                    x: x + 48.,
                    y: top + 4.,
                    width: w - 48.,
                    height: 25.,
                },
                name,
                p.on_surface,
                text_style(16., 500, 0),
            );
            f.styled_text(
                Rect {
                    x: x + 48.,
                    y: top + 31.,
                    width: w - 48.,
                    height: 24.,
                },
                &value,
                p.on_surface_variant,
                text_style(13., 400, 0),
            );
            top += 66.;
        }
        SettingsAction::None
    }
}

fn details(network: &WifiNetwork) -> Vec<(SystemIcon, &'static str, String)> {
    let mut result = Vec::new();
    let link = &network.link;
    if network.connected || network.signal > 0 {
        let strength = match network.signal {
            80..=100 => "Excellent",
            60..=79 => "Good",
            40..=59 => "Fair",
            _ => "Weak",
        };
        result.push((
            SystemIcon::Wifi,
            "Signal strength",
            format!("{strength}  ·  {}%", network.signal),
        ));
    }
    result.push((
        SystemIcon::Security,
        "Security",
        security(network).to_owned(),
    ));
    for (name, values) in [
        ("IPv4 address", &link.ipv4),
        ("Gateway", &link.gateway),
        ("DNS server", &link.dns),
        ("IPv6 address", &link.ipv6),
    ] {
        for v in values.iter().take(6) {
            result.push((SystemIcon::Language, name, v.clone()));
        }
    }
    for (name, value) in [
        ("Frequency", &link.frequency),
        ("Channel", &link.channel),
        ("Advertised rate", &link.rate),
        ("Interface", &link.device),
    ] {
        if !value.is_empty() && value != "--" {
            result.push((SystemIcon::Hotspot, name, value.clone()));
        }
    }
    result
}

fn button(f: &mut Frame<'_>, id: u64, r: Rect, label: &str, p: &Palette) -> bool {
    f.paint_rect(r, 24., p.surface_container);
    let response = f.target(id, r, label, true, Role::Button);
    f.state_layer(response, 24., p.primary);
    f.styled_text(r, label, p.primary, text_style(15., 600, 1));
    response.clicked
}

fn simulate(sys: &mut SystemState, network: &WifiNetwork, forget: bool) {
    if forget {
        sys.wifi_saved_networks.retain(|name| name != &network.ssid);
    }
    for n in &mut sys.wifi_networks {
        if n.ssid == network.ssid {
            n.connected = false;
            if forget {
                n.profile = None;
            }
        }
    }
    if network.connected {
        sys.wifi_connected = false;
        sys.wifi_name = "Wi-Fi".into();
        sys.wifi_signal = 0;
    }
}
