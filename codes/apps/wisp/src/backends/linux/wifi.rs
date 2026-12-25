//! NetworkManager Wi-Fi operations run on a worker so association cannot block the compositor.

use super::{find_in_path, run_cmd_capture};
use crate::services::wifi::{WifiBackend, WifiStatus};
use spectre_settings::state::{WifiNetwork, WifiPassword};
use std::{
    collections::BTreeMap,
    io::Write,
    path::Path,
    process::{Command, Stdio},
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

enum WifiCmd {
    SetEnabled(bool),
    SetAirplane(bool),
    Join(WifiNetwork, Option<WifiPassword>),
}

pub struct NmcliWifiBackend {
    tx: Option<mpsc::Sender<WifiCmd>>,
    updates: Arc<Mutex<WifiUpdates>>,
}

#[derive(Default)]
struct WifiUpdates {
    latest: Option<WifiStatus>,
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
                if snapshot.connected && failed_join.as_ref() == active.as_ref() {
                    failed_join = None;
                    error = None;
                }
                snapshot.error.clone_from(&error);
                status.lock().unwrap().publish(snapshot, finished.take());
                let (args, message): (Vec<String>, _) =
                    match rx.recv_timeout(Duration::from_secs(4)) {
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
                        Ok(WifiCmd::Join(network, Some(password))) => {
                            finished = Some(network.ssid.clone());
                            error = join_with_password(&nmcli, &network, password)
                                .err()
                                .map(|_| "Could not connect. Check the signal and network settings.".to_owned());
                            continue;
                        }
                        Ok(WifiCmd::Join(network, None)) => {
                            finished = Some(network.ssid.clone());
                            // Re-activating an already active profile disconnects
                            // the radio. NM may have autoconnected since the tap.
                            if network.profile.as_deref().map_or_else(
                                || active.as_ref() == Some(&network.ssid),
                                |id| profile_in_use(&nmcli, id),
                            )
                            {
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
fn join_with_password(nmcli: &Path, network: &WifiNetwork, password: WifiPassword) -> std::io::Result<()> {
    let mut command = Command::new(nmcli);
    command.args(["--wait", "30"]);
    let prefix = if let Some(uuid) = &network.profile {
        command.args(["connection", "up", "uuid", uuid, "passwd-file", "/dev/stdin"]);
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
    let written = writeln!(child.stdin.take().expect("piped stdin"), "{prefix}{}", password.0);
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

fn networks(scan: &str, profiles: &Profiles) -> Vec<WifiNetwork> {
    let mut discovered: BTreeMap<String, WifiNetwork> = BTreeMap::new();
    for line in scan.lines() {
        let Ok([active, ssid, signal, security]) = <[String; 4]>::try_from(fields(line)) else {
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
            "IN-USE,SSID,SIGNAL,SECURITY",
            "device",
            "wifi",
            "list",
            "--rescan",
            rescan,
        ],
    )
    .unwrap_or_default();
    let (profiles, connecting) = saved_profiles(nmcli);
    let networks = networks(&scan, &profiles);
    let active = networks.iter().find(|network| network.connected);
    WifiStatus {
        available,
        enabled,
        connected: active.is_some(),
        connecting,
        ssid: active.map(|network| network.ssid.clone()),
        signal: active.map_or(0, |network| network.signal),
        networks,
        error: None,
    }
}

impl WifiBackend for NmcliWifiBackend {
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
        fs::write(&nmcli, r#"#!/bin/sh
set -eu
IFS= read -r line
case "$*" in
    "--wait 30 --ask device wifi connect Test AP") test "$line" = 'example passphrase' ;;
    "--wait 30 connection up uuid sample-uuid passwd-file /dev/stdin")
        test "$line" = '802-11-wireless-security.psk:example passphrase' ;;
    *) exit 1 ;;
esac
"#).unwrap();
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
