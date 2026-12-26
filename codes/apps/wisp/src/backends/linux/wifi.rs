//! NetworkManager Wi-Fi operations run on a worker so association cannot block the compositor.

use super::{find_in_path, run_cmd_capture};
use crate::services::wifi::{WifiBackend, WifiStatus};
use spectre_settings::state::{WifiLink, WifiNetwork, WifiOperation, WifiPassword, WifiQr};
use std::{
    collections::BTreeMap,
    io::Write,
    path::Path,
    process::{Command, Stdio},
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};
use zeroize::Zeroizing;

enum WifiCmd {
    SetEnabled(bool),
    SetAirplane(bool),
    Join(WifiNetwork, Option<WifiPassword>),
    Manage(WifiNetwork, WifiOperation),
}

pub struct NmcliWifiBackend {
    tx: Option<mpsc::Sender<WifiCmd>>,
    updates: Arc<Mutex<WifiUpdates>>,
}

#[derive(Default)]
struct WifiUpdates {
    latest: Option<WifiStatus>,
    qr: Option<WifiQr>,
    pending: Option<String>,
}

impl WifiUpdates {
    fn publish(&mut self, mut status: WifiStatus, finished: Option<String>) {
        // A scan started before a tap can finish after it. Don't let that
        // stale result re-enable Connect while the command is still queued.
        if self.pending == finished {
            self.pending = None;
        }
        if self.pending.is_some() {
            status.connecting.clone_from(&self.pending);
        }
        self.latest = Some(status);
    }
}

impl NmcliWifiBackend {
    pub fn start() -> Self {
        let updates = Arc::new(Mutex::new(WifiUpdates::default()));
        let Some(nmcli) = find_in_path("nmcli") else {
            return Self { tx: None, updates };
        };
        let (tx, rx) = mpsc::channel();
        let status = Arc::clone(&updates);
        std::thread::spawn(move || {
            let mut error = None;
            let mut finished = None;
            let mut failed_join = None;
            let mut rescan = "no";
            loop {
                // Publish NetworkManager's cache first, including after a join.
                // A fresh scan can block for several seconds.
                let mut snapshot = query_nmcli(&nmcli, rescan);
                rescan = "no";
                let active = snapshot.ssid.clone();
                if finished.is_some() {
                    failed_join = error.as_ref().and(finished.clone());
                }
                // Autoconnect can succeed after nmcli's own wait expires.
                if snapshot.connected
                    && failed_join.is_some()
                    && failed_join.as_ref() == active.as_ref()
                {
                    failed_join = None;
                    error = None;
                }
                snapshot.error.clone_from(&error);
                status.lock().unwrap().publish(snapshot, finished.take());
                let (args, message): (Vec<String>, _) = match rx
                    .recv_timeout(Duration::from_secs(4))
                {
                    Ok(WifiCmd::SetEnabled(on)) => (
                        vec![
                            "radio".into(),
                            "wifi".into(),
                            if on { "on" } else { "off" }.into(),
                        ],
                        "Could not change Wi-Fi",
                    ),
                    Ok(WifiCmd::SetAirplane(airplane)) => (
                        vec![
                            "radio".into(),
                            "wwan".into(),
                            if airplane { "off" } else { "on" }.into(),
                        ],
                        "Could not change cellular radio",
                    ),
                    Ok(WifiCmd::Manage(network, op)) => {
                        failed_join = None;
                        error = None;
                        match manage_profile(&nmcli, &network, op) {
                            Ok(qr) => status.lock().unwrap().qr = qr,
                            Err(reason) => error = Some(reason.to_owned()),
                        }
                        continue;
                    }
                    Ok(WifiCmd::Join(network, Some(password))) => {
                        finished = Some(network.ssid.clone());
                        error = join_with_password(&nmcli, &network, password)
                            .err()
                            .map(|_| {
                                "Could not connect. Check the signal and network settings."
                                    .to_owned()
                            });
                        continue;
                    }
                    Ok(WifiCmd::Join(network, None)) => {
                        finished = Some(network.ssid.clone());
                        // Re-activating an already active profile disconnects
                        // the radio. NM may have autoconnected since the tap.
                        if network.profile.as_deref().map_or_else(
                            || active.as_ref() == Some(&network.ssid),
                            |id| profile_in_use(&nmcli, id),
                        ) {
                            error = None;
                            continue;
                        }
                        let mut args = vec!["--wait".into(), "30".into()];
                        let mut join = match network.profile {
                            Some(uuid) => {
                                vec!["connection".into(), "up".into(), "uuid".into(), uuid]
                            }
                            None => vec![
                                "device".into(),
                                "wifi".into(),
                                "connect".into(),
                                network.ssid,
                            ],
                        };
                        args.append(&mut join);
                        (args, "Could not connect to this network")
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        rescan = "auto";
                        continue;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                };
                let args: Vec<_> = args.iter().map(String::as_str).collect();
                error = run_cmd_capture(&nmcli, &args)
                    .is_none()
                    .then(|| message.to_owned());
            }
        });
        Self {
            tx: Some(tx),
            updates,
        }
    }

    fn send(&self, command: WifiCmd) {
        let Some(tx) = &self.tx else { return };
        let mut updates = self.updates.lock().unwrap();
        if let WifiCmd::Join(network, _) = &command {
            if network.connected || updates.pending.as_ref() == Some(&network.ssid) {
                return;
            }
            updates.pending = Some(network.ssid.clone());
        }
        if matches!(command, WifiCmd::Manage(..)) {
            updates.qr = None;
        }
        updates.latest = None;
        if tx.send(command).is_err() {
            updates.pending = None;
        }
    }
}

fn profile_in_use(nmcli: &Path, uuid: &str) -> bool {
    run_cmd_capture(
        nmcli,
        &["-t", "-f", "UUID,STATE", "connection", "show", "--active"],
    )
    .is_some_and(|rows| {
        rows.lines().any(|row| {
            matches!(row.split_once(':'), Some((id, "activated" | "activating")) if id == uuid)
        })
    })
}

// nmcli reads the secret from a private pipe. Keep its interactive output out of the journal.
fn join_with_password(
    nmcli: &Path,
    network: &WifiNetwork,
    password: WifiPassword,
) -> std::io::Result<()> {
    let mut command = Command::new(nmcli);
    command.args(["--wait", "30"]);
    let prefix = if let Some(uuid) = &network.profile {
        command.args([
            "connection",
            "up",
            "uuid",
            uuid,
            "passwd-file",
            "/dev/stdin",
        ]);
        "802-11-wireless-security.psk:"
    } else {
        command.args(["--ask", "device", "wifi", "connect", &network.ssid]);
        ""
    };
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let written = writeln!(
        child.stdin.take().expect("piped stdin"),
        "{prefix}{}",
        password.0
    );
    let status = child.wait()?;
    if status.success() {
        Ok(())
    } else {
        written?;
        Err(std::io::Error::other("Wi-Fi association failed"))
    }
}

// nmcli terse output escapes both literal colons and backslashes.
fn fields(line: &str) -> Vec<String> {
    let mut result = vec![String::new()];
    let mut escaped = false;
    for ch in line.chars() {
        if !escaped && ch == ':' {
            result.push(String::new());
        } else if !escaped && ch == '\\' {
            escaped = true;
        } else {
            result.last_mut().unwrap().push(ch);
            escaped = false;
        }
    }
    result
}

// A profile's display name is editable. Match the actual SSID and security
// class, using the active or preferred profile when an SSID has duplicates.
type Profiles = BTreeMap<(String, bool), String>;

fn saved_profiles(nmcli: &Path) -> (Profiles, Option<String>) {
    let rows = run_cmd_capture(
        nmcli,
        &[
            "-t",
            "-f",
            "UUID,TYPE,STATE,AUTOCONNECT,AUTOCONNECT-PRIORITY,TIMESTAMP",
            "connection",
            "show",
        ],
    )
    .unwrap_or_default();
    let mut ranked: Vec<_> = rows
        .lines()
        .filter_map(|line| {
            let [uuid, kind, state, auto, priority, last_used]: [&str; 6] =
                line.split(':').collect::<Vec<_>>().try_into().ok()?;
            if !matches!(kind, "802-11-wireless" | "wifi") {
                return None;
            }
            let rank = (
                matches!(state, "activated" | "activating"),
                auto == "yes",
                priority.parse::<i32>().unwrap_or(0),
                last_used.parse::<u64>().unwrap_or(0),
            );
            Some((rank, uuid, state))
        })
        .collect();
    if ranked.is_empty() {
        return (Profiles::new(), None);
    }
    // One batched query, restricted to non-secret settings. Insert the most
    // preferred UUID last, independent of the order of the detail records.
    ranked.sort_unstable();
    let mut args = vec![
        "-t",
        "-m",
        "multiline",
        "-f",
        "connection.uuid,802-11-wireless.ssid,802-11-wireless.mode,802-11-wireless-security.key-mgmt",
        "connection",
        "show",
    ];
    for &(_, uuid, _) in &ranked {
        args.extend(["uuid", uuid]);
    }
    let details = run_cmd_capture(nmcli, &args).unwrap_or_default();
    let mut by_uuid = BTreeMap::new();
    for block in details.split("\n\n") {
        let mut uuid = String::new();
        let mut ssid = String::new();
        let mut secured = false;
        let mut mode = String::new();
        for line in block.lines() {
            let Ok([key, value]) = <[String; 2]>::try_from(fields(line)) else {
                continue;
            };
            match key.as_str() {
                "connection.uuid" => uuid = value,
                "802-11-wireless.ssid" => ssid = value,
                "802-11-wireless.mode" => mode = value,
                "802-11-wireless-security.key-mgmt" => secured = !value.is_empty(),
                _ => {}
            }
        }
        if !ssid.is_empty() && matches!(mode.as_str(), "" | "infrastructure") {
            by_uuid.insert(uuid, (ssid, secured));
        }
    }
    let connecting = ranked.iter().find_map(|&(_, uuid, state)| {
        if state != "activating" {
            return None;
        }
        by_uuid.get(uuid).map(|(ssid, _)| ssid.clone())
    });
    let profiles = ranked
        .into_iter()
        .filter_map(|(_, uuid, _)| by_uuid.remove(uuid).map(|key| (key, uuid.to_owned())))
        .collect();
    (profiles, connecting)
}

// Escape delimiters for the Wi-Fi QR format, including literal backslashes.
// The encoded text is transient and is never placed on the command line.
fn wifi_qr(
    request: u64,
    ssid: &str,
    password: Option<&str>,
    kind: &str,
) -> Result<WifiQr, &'static str> {
    fn escaped(out: &mut String, text: &str) {
        for ch in text.chars() {
            if matches!(ch, '\\' | ';' | ',' | ':' | '"') {
                out.push('\\');
            }
            out.push(ch);
        }
    }
    let mut payload = Zeroizing::new(String::with_capacity(256));
    payload.push_str("WIFI:T:");
    payload.push_str(kind);
    payload.push_str(";S:");
    escaped(&mut payload, ssid);
    if let Some(value) = password {
        if value.is_empty() || value.len() > 64 || value.chars().any(char::is_control) {
            return Err("No shareable password for this network");
        }
        payload.push_str(";P:");
        escaped(&mut payload, value);
    }
    payload.push_str(";;");
    let qr = qrcodegen::QrCode::encode_text(&payload, qrcodegen::QrCodeEcc::Medium)
        .map_err(|_| "Could not create the Wi-Fi QR code")?;
    let side = qr.size() as usize;
    let modules = (0..side * side)
        .map(|i| u8::from(qr.get_module((i % side) as i32, (i / side) as i32)))
        .collect();
    Ok(WifiQr {
        request,
        side,
        modules,
    })
}

fn share_profile(
    nmcli: &Path,
    uuid: &str,
    network: &WifiNetwork,
    request: u64,
) -> Result<WifiQr, &'static str> {
    if !network.secured {
        return wifi_qr(request, &network.ssid, None, "nopass");
    }
    let security = run_cmd_capture(
        nmcli,
        &[
            "-g",
            "802-11-wireless-security.key-mgmt",
            "connection",
            "show",
            "uuid",
            uuid,
        ],
    )
    .ok_or("Could not check the saved Wi-Fi security")?;
    let kind = match security.trim() {
        "wpa-psk" => "WPA",
        "sae" => "SAE",
        _ => return Err("Sharing is available for personal Wi-Fi networks"),
    };
    // Only the explicit, locally authorized Share operation gets here.
    // Ask for one field of the selected UUID. Never log the subprocess.
    let output = Command::new(nmcli)
        .env_remove("LD_LIBRARY_PATH")
        .env("LC_ALL", "C")
        .args([
            "--escape",
            "no",
            "--show-secrets",
            "--get-values",
            "802-11-wireless-security.psk",
            "connection",
            "show",
            "uuid",
            uuid,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| "Could not access the saved connection")?;
    let bytes = Zeroizing::new(output.stdout);
    if !output.status.success() {
        return Err("This connection cannot be shared");
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| "The password cannot be encoded")?;
    let secret = text.strip_suffix('\n').unwrap_or(text);
    if matches!(secret, "" | "--" | "<hidden>") {
        return Err("No shareable password for this network");
    }
    wifi_qr(request, &network.ssid, Some(secret), kind)
}

fn manage_profile(
    nmcli: &Path,
    network: &WifiNetwork,
    op: WifiOperation,
) -> Result<Option<WifiQr>, &'static str> {
    let uuid = network
        .profile
        .as_deref()
        .ok_or("Network is no longer saved")?;
    // The scan may have changed while a confirmation was visible. Never
    // switch to another profile with the same display name, or a new AP.
    let (profiles, _) = saved_profiles(nmcli);
    if profiles
        .get(&(network.ssid.clone(), network.secured))
        .map(String::as_str)
        != Some(uuid)
    {
        return Err("Saved network changed. Open network details again.");
    }
    match op {
        WifiOperation::Share(request) => {
            return share_profile(nmcli, uuid, network, request).map(Some);
        }
        WifiOperation::Forget => {
            run_cmd_capture(
                nmcli,
                &["--wait", "10", "connection", "delete", "uuid", uuid],
            )
            .ok_or("Could not forget the selected network")?;
        }
        WifiOperation::Disconnect => {
            if !network.connected || !profile_in_use(nmcli, uuid) {
                return Err("This network is no longer connected");
            }
            run_cmd_capture(nmcli, &["--wait", "10", "connection", "down", "uuid", uuid])
                .ok_or("Could not disconnect the selected network")?;
        }
    };
    Ok(None)
}

fn apply_device_details(network: &mut WifiNetwork, rows: &str) {
    if !network.connected {
        return;
    }
    let link = Arc::make_mut(&mut network.link);
    for block in rows.split("\n\n") {
        let mut device = String::new();
        let mut uuid = String::new();
        let mut link_fields = WifiLink::default();
        for row in block.lines() {
            let Ok([key, value]) = <[String; 2]>::try_from(fields(row)) else {
                continue;
            };
            if value.is_empty() || value == "--" {
                continue;
            }
            let key = key.split('[').next().unwrap_or("");
            match key {
                "GENERAL.DEVICE" => device = value,
                "GENERAL.CON-UUID" => uuid = value,
                "IP4.ADDRESS" => link_fields.ipv4.push(value),
                "IP6.ADDRESS" => link_fields.ipv6.push(value),
                "IP4.GATEWAY" | "IP6.GATEWAY" => link_fields.gateway.push(value),
                "IP4.DNS" | "IP6.DNS" => link_fields.dns.push(value),
                _ => {}
            }
        }
        if device.is_empty()
            || device != link.device
            || uuid.is_empty()
            || network.profile.as_ref().is_some_and(|id| *id != uuid)
        {
            continue;
        }
        link.ipv4 = link_fields.ipv4;
        link.ipv6 = link_fields.ipv6;
        link.gateway = link_fields.gateway;
        link.dns = link_fields.dns;
        return;
    }
}

fn networks(scan: &str, profiles: &Profiles) -> Vec<WifiNetwork> {
    let mut discovered: BTreeMap<String, WifiNetwork> = BTreeMap::new();
    for line in scan.lines() {
        let mut parts = fields(line);
        if parts.len() == 4 {
            parts.resize(8, String::new());
        }
        let Ok(
            [
                active,
                ssid,
                signal,
                security,
                frequency,
                channel,
                rate,
                device,
            ],
        ) = <[String; 8]>::try_from(parts)
        else {
            continue;
        };
        if ssid.is_empty() {
            continue;
        }
        let secured = !matches!(security.trim(), "" | "--");
        let network = WifiNetwork {
            profile: profiles.get(&(ssid.clone(), secured)).cloned(),
            ssid: ssid.clone(),
            signal: signal.parse::<u8>().unwrap_or(0).min(100),
            secured,
            connected: active == "*",
            link: Arc::new(WifiLink {
                security,
                frequency,
                channel,
                rate,
                device,
                ..Default::default()
            }),
        };
        let best = discovered.entry(ssid).or_insert_with(|| network.clone());
        let rank = |ap: &WifiNetwork| (ap.connected, ap.profile.is_some(), ap.signal);
        if rank(&network) > rank(best) {
            *best = network;
        }
    }
    let mut result: Vec<_> = discovered.into_values().collect();
    result.sort_by_key(|network| {
        (
            std::cmp::Reverse(network.connected),
            std::cmp::Reverse(network.profile.is_some()),
            std::cmp::Reverse(network.signal),
        )
    });
    result.truncate(40);
    result
}

fn query_nmcli(nmcli: &Path, rescan: &str) -> WifiStatus {
    let Some(radios) = run_cmd_capture(nmcli, &["-t", "-f", "WIFI-HW,WIFI", "radio"]) else {
        return WifiStatus::default();
    };
    let Some((hardware, radio)) = radios.trim().split_once(':') else {
        return WifiStatus::default();
    };
    let available = hardware == "enabled";
    let enabled = available && radio == "enabled";
    if !enabled {
        return WifiStatus {
            available,
            ..WifiStatus::default()
        };
    }
    let scan = run_cmd_capture(
        nmcli,
        &[
            "-t",
            "-f",
            "IN-USE,SSID,SIGNAL,SECURITY,FREQ,CHAN,RATE,DEVICE",
            "device",
            "wifi",
            "list",
            "--rescan",
            rescan,
        ],
    )
    .unwrap_or_default();
    let (profiles, connecting) = saved_profiles(nmcli);
    let mut networks = networks(&scan, &profiles);
    let active = networks.iter_mut().find(|network| network.connected);
    if let Some(network) = active
        && let Some(details) = run_cmd_capture(
            nmcli,
            &[
                "-t",
                "-m",
                "multiline",
                "-f",
                "GENERAL.DEVICE,GENERAL.CON-UUID,IP4.ADDRESS,IP4.GATEWAY,IP4.DNS,IP6.ADDRESS,IP6.GATEWAY,IP6.DNS",
                "device",
                "show",
                network.link.device.as_str(),
            ],
        )
    {
        apply_device_details(network, &details);
    }
    let saved = profiles
        .into_iter()
        .map(|((ssid, secured), uuid)| {
            networks
                .iter()
                .find(|ap| ap.profile.as_ref() == Some(&uuid))
                .cloned()
                .unwrap_or_else(|| WifiNetwork {
                    ssid,
                    secured,
                    profile: Some(uuid),
                    signal: 0,
                    connected: false,
                    link: Default::default(),
                })
        })
        .collect();
    let active = networks.iter().find(|network| network.connected);
    WifiStatus {
        available,
        enabled,
        connected: active.is_some(),
        connecting,
        ssid: active.map(|network| network.ssid.clone()),
        signal: active.map_or(0, |network| network.signal),
        networks,
        saved,
        error: None,
    }
}

impl WifiBackend for NmcliWifiBackend {
    fn manage(&mut self, network: WifiNetwork, op: WifiOperation) {
        self.send(WifiCmd::Manage(network, op));
    }
    fn take_qr(&mut self) -> Option<WifiQr> {
        self.updates.lock().ok()?.qr.take()
    }
    fn poll(&mut self) -> Option<WifiStatus> {
        self.updates.lock().ok()?.latest.take()
    }
    fn set_enabled(&mut self, on: bool) {
        self.send(WifiCmd::SetEnabled(on));
    }
    fn set_airplane(&mut self, airplane: bool) {
        self.send(WifiCmd::SetAirplane(airplane));
    }
    fn join(&mut self, network: WifiNetwork, password: Option<WifiPassword>) {
        self.send(WifiCmd::Join(network, password));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_details_are_scoped_to_the_active_device_and_profile() {
        let saved = Profiles::from([(("Lab AP".into(), true), "active".into())]);
        let mut ap =
            networks("*:Lab AP:72:WPA2 WPA3:5220 MHz:44:300 Mbit/s:wlan0", &saved).remove(0);
        assert!(ap.secured);
        assert_eq!(ap.link.channel, "44");
        let sample = "GENERAL.DEVICE:wlan0\nGENERAL.CON-UUID:active\nIP4.ADDRESS[1]:192.0.2.17/24\nIP4.GATEWAY:192.0.2.1\nIP4.DNS[1]:192.0.2.2\nIP4.DNS[2]:192.0.2.3\nIP6.ADDRESS[1]:2001\\:db8\\:\\:20/64\nIP6.GATEWAY:--\n";
        apply_device_details(&mut ap, &sample.replace("wlan0", "wlan1"));
        apply_device_details(&mut ap, &sample.replace("active", "other"));
        assert!(ap.link.ipv4.is_empty());
        apply_device_details(&mut ap, sample);
        assert_eq!(ap.link.ipv4, ["192.0.2.17/24"]);
        assert_eq!(ap.link.ipv6, ["2001:db8::20/64"]);
        assert_eq!(ap.link.dns, ["192.0.2.2", "192.0.2.3"]);
        assert_eq!(ap.link.gateway, ["192.0.2.1"]);
    }

    #[test]
    fn share_qr_escapes_wifi_delimiters_and_does_not_log_credentials() {
        let actual = wifi_qr(17, "Guest;A", Some("test:a,b\\c"), "WPA").unwrap();
        let wanted = qrcodegen::QrCode::encode_text(
            "WIFI:T:WPA;S:Guest\\;A;P:test\\:a\\,b\\\\c;;",
            qrcodegen::QrCodeEcc::Medium,
        )
        .unwrap();
        assert_eq!(actual.side, wanted.size() as usize);
        assert_eq!(format!("{actual:?}"), "[private Wi-Fi QR]");
        for (i, &v) in actual.modules.iter().enumerate() {
            assert_eq!(
                v != 0,
                wanted.get_module((i % actual.side) as i32, (i / actual.side) as i32)
            );
        }
        assert!(wifi_qr(18, "Guest", None, "nopass").is_ok());
        assert!(wifi_qr(18, "Guest", Some(""), "WPA").is_err());
    }

    #[test]
    #[ignore = "read-only integration test requiring a connected NetworkManager Wi-Fi device"]
    fn connected_phone_network_details() {
        let tool = find_in_path("nmcli").expect("nmcli");
        let snapshot = query_nmcli(&tool, "no");
        let active = snapshot
            .networks
            .iter()
            .find(|ap| ap.connected)
            .expect("no connected AP");
        assert!(
            active.profile.is_some(),
            "active connection missing from saved profiles"
        );
        assert!(!active.link.device.is_empty());
        assert!(!active.link.frequency.is_empty());
        assert!(
            !active.link.ipv4.is_empty() || !active.link.ipv6.is_empty(),
            "address missing"
        );
        assert!(!active.link.dns.is_empty(), "DNS missing");
        assert!(!active.link.gateway.is_empty(), "gateway missing");
        assert!(snapshot.saved.iter().any(|ap| ap.profile == active.profile));
    }

    #[test]
    fn repeated_join_does_not_restart_an_association() {
        let (tx, rx) = mpsc::channel();
        let updates = Arc::new(Mutex::new(WifiUpdates::default()));
        let mut backend = NmcliWifiBackend {
            tx: Some(tx),
            updates: Arc::clone(&updates),
        };
        let mut network = networks(" :Test AP:50:WPA2", &Profiles::new()).remove(0);
        backend.join(network.clone(), None);
        updates.lock().unwrap().publish(WifiStatus::default(), None);
        assert_eq!(
            backend.poll().unwrap().connecting.as_deref(),
            Some("Test AP")
        );
        backend.join(network.clone(), None);
        assert_eq!(rx.try_iter().count(), 1);
        // A failed attempt can be retried after the worker finishes.
        updates
            .lock()
            .unwrap()
            .publish(WifiStatus::default(), Some(network.ssid.clone()));
        assert!(backend.poll().unwrap().connecting.is_none());
        backend.join(network.clone(), None);
        assert_eq!(rx.try_iter().count(), 1);
        updates
            .lock()
            .unwrap()
            .publish(WifiStatus::default(), Some(network.ssid.clone()));
        network.connected = true;
        backend.join(network, None);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    #[ignore = "requires an active NetworkManager Wi-Fi connection"]
    fn cached_scan_recognizes_active_profile() {
        let nmcli = find_in_path("nmcli").expect("nmcli");
        let status = query_nmcli(&nmcli, "no");
        let active = run_cmd_capture(
            &nmcli,
            &["-t", "-f", "UUID", "connection", "show", "--active"],
        )
        .expect("active connections");
        // Do not include private network identifiers in failure messages.
        assert!(status.networks.iter().any(|network| {
            network.connected
                && network
                    .profile
                    .as_deref()
                    .is_some_and(|uuid| active.lines().any(|line| line == uuid))
        }));
    }

    #[test]
    fn password_is_piped_for_new_and_saved_connections() {
        use std::{fs, os::unix::fs::PermissionsExt};

        let dir = std::env::temp_dir().join(format!("wisp-wifi-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let nmcli = dir.join("nmcli");
        fs::write(
            &nmcli,
            r#"#!/bin/sh
set -eu
IFS= read -r line
case "$*" in
    "--wait 30 --ask device wifi connect Test AP") test "$line" = 'example passphrase' ;;
    "--wait 30 connection up uuid sample-uuid passwd-file /dev/stdin")
        test "$line" = '802-11-wireless-security.psk:example passphrase' ;;
    *) exit 1 ;;
esac
"#,
        )
        .unwrap();
        fs::set_permissions(&nmcli, fs::Permissions::from_mode(0o700)).unwrap();
        let mut network = networks(" :Test AP:50:WPA2", &Profiles::new()).remove(0);
        for profile in [None, Some("sample-uuid".to_string())] {
            network.profile = profile;
            let password = WifiPassword("example passphrase".into());
            assert_eq!(format!("{password:?}"), "[redacted]");
            join_with_password(&nmcli, &network, password).unwrap();
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saved_profiles_match_ssid_and_prefer_working_networks() {
        use std::{fs, os::unix::fs::PermissionsExt};

        let dir = std::env::temp_dir().join(format!("wisp-profiles-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let nmcli = dir.join("nmcli");
        fs::write(&nmcli, r#"#!/bin/sh
set -eu
case "$*" in
    *"UUID,TYPE,STATE,AUTOCONNECT,AUTOCONNECT-PRIORITY,TIMESTAMP connection show")
        printf '%s\n' 'active:wifi:activating:yes:10:500' 'stale:wifi::no:20:0' 'other:ethernet::yes:0:0' ;;
    *"UUID,STATE connection show --active")
        printf '%s\n' 'active:activating' 'working:activated' 'old:deactivating' ;;
    *"connection show uuid stale uuid active")
        for id in active stale; do
            printf '%s\n' "connection.uuid:$id" '802-11-wireless.ssid:Lab\:East' \
                '802-11-wireless.mode:infrastructure' '802-11-wireless-security.key-mgmt:wpa-psk' ''
        done ;;
    *) exit 1 ;;
esac
"#).unwrap();
        fs::set_permissions(&nmcli, fs::Permissions::from_mode(0o700)).unwrap();
        let (profiles, connecting) = saved_profiles(&nmcli);
        assert_eq!(connecting.as_deref(), Some("Lab:East"));
        assert!(profile_in_use(&nmcli, "active"));
        assert!(profile_in_use(&nmcli, "working"));
        assert!(!profile_in_use(&nmcli, "old"));
        assert!(!profile_in_use(&nmcli, "stale"));
        fs::remove_dir_all(dir).unwrap();
        let scan = " :Lab\\:East:70:WPA2\n :Lab\\:East:98:--\n :Cafe:90:--";
        let entries = networks(scan, &profiles);
        assert_eq!(entries[0].profile.as_deref(), Some("active"));
        assert!(entries[0].secured);
        assert_eq!(entries[0].signal, 70);
        assert!(
            networks(" :Lab\\:East:98:--", &profiles)[0]
                .profile
                .is_none()
        );
    }

    #[test]
    fn active_access_point_wins_and_profiles_match_escaped_names() {
        let scan = "*:Lab\\:East:40:WPA2\n :Lab\\:East:99:WPA2\n :Cafe:50:--";
        let profiles = Profiles::from([(("Lab:East".into(), true), "saved-uuid".into())]);
        let entries = networks(scan, &profiles);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].profile.as_deref(), Some("saved-uuid"));
        assert_eq!(entries[0].signal, 40);
        assert!(entries[0].connected && !entries[1].secured);
    }
}
