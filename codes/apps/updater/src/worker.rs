//! Background worker thread for Linux / NixOS OTA checks, signed `nix build` substitutions,
//! profile switches, generation rollbacks, and garbage collection.
//!
//! All slow I/O, subprocesses, and network calls run here so the UI thread stays at 60 Hz.

use crate::model::{
    ChannelId, ChannelManifest, CheckOutcome, GenerationInfo, SystemProbe, TRUSTED_PUBLIC_KEY,
    UpdaterPrefs, WorkerEvent, parse_channel_manifest_json,
};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

#[derive(Debug)]
pub enum WorkerCommand {
    ProbeSystem,
    CheckForUpdates {
        request_id: u64,
        channel: ChannelId,
        cache_url: String,
    },
    InstallUpdate {
        request_id: u64,
        manifest: ChannelManifest,
        cache_url: String,
    },
    RollbackGeneration {
        request_id: u64,
        generation: u32,
    },
    CleanOldGenerations {
        request_id: u64,
        keep: Option<usize>,
    },
    SavePrefs(UpdaterPrefs),
    RebootNow,
}

pub struct UpdaterWorker {
    tx: Sender<WorkerCommand>,
    rx: Receiver<WorkerEvent>,
    cancel: Arc<AtomicBool>,
}

impl UpdaterWorker {
    pub fn spawn() -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCommand>();
        let (ev_tx, ev_rx) = mpsc::channel::<WorkerEvent>();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = Arc::clone(&cancel);

        thread::Builder::new()
            .name("spectre-updater-worker".into())
            .spawn(move || worker_loop(cmd_rx, ev_tx, cancel_worker))
            .expect("spawn spectre-updater worker thread");

        let _ = cmd_tx.send(WorkerCommand::ProbeSystem);
        Self {
            tx: cmd_tx,
            rx: ev_rx,
            cancel,
        }
    }

    pub fn send(&self, cmd: WorkerCommand) {
        if matches!(cmd, WorkerCommand::InstallUpdate { .. }) {
            self.cancel.store(false, Ordering::SeqCst);
        }
        let _ = self.tx.send(cmd);
    }

    pub fn cancel_transfer(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub fn try_recv(&self) -> Option<WorkerEvent> {
        self.rx.try_recv().ok()
    }
}

fn worker_loop(rx: Receiver<WorkerCommand>, tx: Sender<WorkerEvent>, cancel: Arc<AtomicBool>) {
    let mut latest_probe = SystemProbe::default();

    while let Ok(cmd) = rx.recv() {
        match cmd {
            WorkerCommand::ProbeSystem => {
                let probe = probe_linux_system();
                let default_ch = ChannelId::detect_for_hostname(&probe.device_name);
                let prefs = load_prefs_file(default_ch);
                latest_probe = probe.clone();
                let _ = tx.send(WorkerEvent::SystemProbed {
                    probe,
                    loaded_prefs: prefs,
                });
            }
            WorkerCommand::CheckForUpdates {
                request_id,
                channel,
                cache_url,
            } => {
                let outcome = check_channel_manifest(&cache_url, channel, &latest_probe.current_toplevel);
                let _ = tx.send(WorkerEvent::CheckFinished {
                    request_id,
                    outcome,
                });
            }
            WorkerCommand::InstallUpdate {
                request_id,
                manifest,
                cache_url,
            } => {
                install_update(request_id, &manifest, &cache_url, &tx, &cancel);
            }
            WorkerCommand::RollbackGeneration {
                request_id,
                generation,
            } => {
                let result = rollback_generation(generation);
                let _ = tx.send(WorkerEvent::RollbackFinished {
                    request_id,
                    generation,
                    result,
                });
                if tx
                    .send(WorkerEvent::SystemProbed {
                        probe: probe_linux_system(),
                        loaded_prefs: None,
                    })
                    .is_err()
                {
                    break;
                }
            }
            WorkerCommand::CleanOldGenerations { request_id, keep } => {
                let result = clean_old_generations(keep);
                let _ = tx.send(WorkerEvent::GcFinished { request_id, result });
                let _ = tx.send(WorkerEvent::SystemProbed {
                    probe: probe_linux_system(),
                    loaded_prefs: None,
                });
            }
            WorkerCommand::SavePrefs(prefs) => {
                let _ = save_prefs_file(&prefs);
            }
            WorkerCommand::RebootNow => {
                let result = Command::new("systemctl").arg("reboot").stdin(Stdio::null()).output();
                let error = match result {
                    Ok(output) if output.status.success() => continue,
                    Ok(output) => String::from_utf8_lossy(&output.stderr).trim().to_owned(),
                    Err(err) => err.to_string(),
                };
                let _ = tx.send(WorkerEvent::RebootFailed(error));
            }
        }
    }
}

pub fn xdg_config_home() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME")
        && !dir.is_empty()
    {
        return Some(PathBuf::from(dir));
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))
}

pub fn read_wisp_dark_theme() -> bool {
    let Some(cfg) = xdg_config_home() else {
        return true;
    };
    let Ok(text) = std::fs::read_to_string(cfg.join("wisp/settings.conf")) else {
        return true;
    };
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=')
            && k.trim() == "dark_theme"
        {
            return v.trim() != "false" && v.trim() != "0";
        }
    }
    true
}

fn prefs_path() -> Option<PathBuf> {
    Some(xdg_config_home()?.join("spectre-updater/config.conf"))
}

fn load_prefs_file(default_channel: ChannelId) -> Option<UpdaterPrefs> {
    let path = prefs_path()?;
    let text = std::fs::read_to_string(path).ok()?;
    Some(UpdaterPrefs::parse_conf(&text, default_channel))
}

fn save_prefs_file(prefs: &UpdaterPrefs) -> std::io::Result<()> {
    let Some(path) = prefs_path() else {
        return Ok(());
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, prefs.serialize_conf())
}

fn probe_linux_system() -> SystemProbe {
    let hostname = std::fs::read_to_string("/etc/hostname")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "spectreos".into());

    let device_name = if hostname.contains("p4a") || hostname.contains("sunfish") {
        "Google Pixel 4a (sunfish)".into()
    } else if hostname.contains("f1") || hostname.contains("beryllium") {
        "Xiaomi Poco F1 (beryllium)".into()
    } else {
        hostname.clone()
    };

    let os_version = read_os_release_pretty().unwrap_or_else(|| "SpectreOS (Linux)".into());
    let kernel_release = std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".into());

    let current_toplevel = std::fs::canonicalize("/run/current-system")
        .ok()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let is_nixos = !current_toplevel.is_empty() || Path::new("/etc/NIXOS").exists();

    let generations = list_nixos_generations(Path::new("/nix/var/nix/profiles"), &current_toplevel);
    let current_generation = generations.iter().find(|g| g.current).map(|g| g.number);

    let apps = std::fs::read_to_string("/etc/spectreos/app-versions")
        .map(|manifest| crate::model::parse_app_versions(&manifest))
        .unwrap_or_default();

    SystemProbe {
        loaded: true,
        device_name,
        os_version,
        kernel_release,
        arch: match std::env::consts::ARCH {
            "aarch64" => "aarch64-linux".into(),
            "x86_64" => "x86_64-linux".into(),
            other => format!("{other}-linux"),
        },
        current_toplevel,
        current_generation,
        generations,
        apps,
        is_nixos,
    }
}

fn read_os_release_pretty() -> Option<String> {
    let text = std::fs::read_to_string("/etc/os-release").ok()?;
    for line in text.lines() {
        if let Some(val) = line.strip_prefix("PRETTY_NAME=") {
            return Some(val.trim_matches('"').to_string());
        }
    }
    None
}

fn list_nixos_generations(profile_dir: &Path, current_toplevel: &str) -> Vec<GenerationInfo> {
    let Ok(entries) = std::fs::read_dir(profile_dir) else {
        return Vec::new();
    };
    let active_link = std::fs::read_link(profile_dir.join("system"))
        .ok()
        .and_then(|p| p.file_name().map(|name| name.to_string_lossy().into_owned()))
        .unwrap_or_default();

    let mut out = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(rest) = name.strip_prefix("system-") else {
            continue;
        };
        let Some(num_str) = rest.strip_suffix("-link") else {
            continue;
        };
        let Ok(number) = num_str.parse::<u32>() else {
            continue;
        };
        let path = entry.path();
        let store_path = std::fs::canonicalize(&path)
            .ok()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        // The system profile may already point at the next boot. It is a
        // fallback only on systems without a running generation symlink.
        let current = if current_toplevel.is_empty() {
            active_link == name
        } else {
            store_path == current_toplevel
        };
        let date_label = std::fs::symlink_metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| format_unix_date(d.as_secs() as i64))
            .unwrap_or_else(|| "Installed".into());
        let label = std::fs::read_to_string(Path::new(&store_path).join("nixos-version"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Generation #{number}"));

        out.push(GenerationInfo {
            number,
            date_label,
            label,
            store_path,
            current,
            next_boot: !current && active_link == name,
        });
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.number));
    out
}

fn check_channel_manifest(
    cache_url: &str,
    channel: ChannelId,
    current_toplevel: &str,
) -> CheckOutcome {
    let base = cache_url.trim_end_matches('/');
    let url = format!("{base}/channels/{}.json", channel.slug());
    let checked_at = current_utc_clock_label();

    let output = Command::new("curl")
        .stdin(Stdio::null())
        .args([
            "-sS",
            "--connect-timeout",
            "8",
            "--max-time",
            "15",
            "-w",
            "\n__HTTP_CODE__:%{http_code}",
            &url,
        ])
        .output();

    let output = match output {
        Ok(o) => o,
        Err(err) => {
            return CheckOutcome::Failed {
                message: "Could not reach update server".into(),
                detail: Some(format!("curl failed to launch: {err}")),
            };
        }
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    let (body, status_code) = match stdout.rsplit_once("\n__HTTP_CODE__:") {
        Some((b, c)) => (b.trim(), c.trim().parse::<u16>().unwrap_or(0)),
        None => (stdout.trim(), 0),
    };

    if status_code == 404 {
        return CheckOutcome::UpToDate {
            checked_at,
            note: Some(format!("No release published on {} yet", channel.slug())),
        };
    }
    if !output.status.success() || !(200..300).contains(&status_code) {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return CheckOutcome::Failed {
            message: if status_code > 0 {
                format!("Update server returned HTTP {status_code}")
            } else {
                "Unable to connect to cache.spectre.foo".into()
            },
            detail: if stderr.is_empty() {
                Some(url)
            } else {
                Some(stderr)
            },
        };
    }

    match parse_channel_manifest_json(body) {
        Ok(manifest) if manifest.channel != channel.slug() => CheckOutcome::Failed {
            message: "Update server returned a different channel".into(),
            detail: Some(manifest.channel),
        },
        Ok(manifest) => {
            // Read both links for every check, including a recheck after an
            // external install or a live activation while this app was open.
            let running = std::fs::canonicalize("/run/current-system")
                .unwrap_or_else(|_| PathBuf::from(current_toplevel));
            let selected = std::fs::canonicalize("/nix/var/nix/profiles/system").ok();
            classify_update(manifest, checked_at, &running, selected.as_deref())
        }
        Err(err) => CheckOutcome::Failed {
            message: "Invalid channel manifest received".into(),
            detail: Some(err),
        },
    }
}

fn classify_update(
    manifest: ChannelManifest,
    checked_at: String,
    running: &Path,
    selected: Option<&Path>,
) -> CheckOutcome {
    let target = Path::new(&manifest.toplevel);
    if running == target {
        CheckOutcome::UpToDate {
            checked_at,
            note: Some(format!("Running latest {}", manifest.version)),
        }
    } else if selected == Some(target) {
        CheckOutcome::AlreadyStaged {
            version: manifest.version,
            toplevel: manifest.toplevel,
        }
    } else {
        CheckOutcome::UpdateAvailable {
            delta_hint: format!(
                "Signed Nix delta ({}) via cache.spectre.foo",
                manifest.short_hash()
            ),
            manifest,
            checked_at,
        }
    }
}

fn install_update(
    request_id: u64,
    manifest: &ChannelManifest,
    cache_url: &str,
    tx: &Sender<WorkerEvent>,
    cancel: &Arc<AtomicBool>,
) {
    let base = cache_url.trim_end_matches('/');
    let _ = tx.send(WorkerEvent::DownloadProgress {
        request_id,
        target_version: manifest.version.clone(),
        progress: 0.08,
        stage_label: "1/3 · Resolving signed Nix delta layers".into(),
        detail: format!("Connecting to {base}…"),
    });

    // Use `nix build --no-link --max-jobs 0` (NOT `nix copy --from`) so Nix substitutes
    // seamlessly across BOTH `cache.spectre.foo` (SpectreOS delta layers) and upstream
    // `cache.nixos.org` (upstream-skipped nixpkgs layers) without ever building locally.
    let nix_bin = resolve_nix_bin("nix");
    let use_system_conf = system_nix_conf_trusts_cache(base);
    let mut nix_args: Vec<&str> = vec![
        "--extra-experimental-features",
        "nix-command",
        "build",
        "--no-link",
        "--max-jobs",
        "0",
    ];
    if !use_system_conf {
        nix_args.extend_from_slice(&[
            "--option",
            "extra-substituters",
            base,
            "--option",
            "extra-trusted-public-keys",
            TRUSTED_PUBLIC_KEY,
        ]);
    }
    nix_args.push("--");
    nix_args.push(&manifest.toplevel);

    let (ok, err_detail) = run_nix_download(request_id, manifest, &nix_bin, &nix_args, tx, cancel);

    if !ok {
        let _ = tx.send(WorkerEvent::InstallFinished {
            request_id,
            result: Err(err_detail),
        });
        return;
    }

    if cancel.load(Ordering::SeqCst) {
        let _ = tx.send(WorkerEvent::InstallFinished {
            request_id,
            result: Err("Update cancelled before activation".into()),
        });
        return;
    }

    let _ = tx.send(WorkerEvent::ApplyingPhase {
        request_id,
        target_version: manifest.version.clone(),
        detail: "2/3 · Setting NixOS system profile & boot entry…".into(),
    });

    if let Err(err) = update_operation(&["install", &manifest.channel, &manifest.toplevel]) {
        let _ = tx.send(WorkerEvent::InstallFinished {
            request_id,
            result: Err(err),
        });
        return;
    }

    let _ = tx.send(WorkerEvent::InstallFinished {
        request_id,
        result: Ok((manifest.version.clone(), manifest.toplevel.clone())),
    });
    let _ = tx.send(WorkerEvent::SystemProbed {
        probe: probe_linux_system(),
        loaded_prefs: None,
    });
}

fn run_nix_download(
    request_id: u64,
    manifest: &ChannelManifest,
    prog: &str,
    args: &[&str],
    tx: &Sender<WorkerEvent>,
    cancel: &Arc<AtomicBool>,
) -> (bool, String) {
    let mut child = match Command::new(prog)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(err) => return (false, format!("Could not launch `{prog}`: {err}")),
    };

    let (line_tx, line_rx) = mpsc::channel::<String>();
    let reader_handle = child.stderr.take().map(|stderr| {
        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                if line_tx.send(line).is_err() {
                    break;
                }
            }
        })
    });

    let mut total_paths: u32 = 0;
    let mut copied_paths: u32 = 0;
    let mut last_err_line = String::new();
    let mut explicit_err_line = String::new();

    loop {
        if cancel.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            if let Some(h) = reader_handle {
                let _ = h.join();
            }
            return (false, "Update cancelled by user".into());
        }

        match line_rx.recv_timeout(Duration::from_millis(120)) {
            Ok(line) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if trimmed.starts_with("error:") || trimmed.starts_with("Error ") {
                    explicit_err_line = trimmed.to_string();
                } else if !trimmed.starts_with("warning:") {
                    last_err_line = trimmed.to_string();
                }

                if let Some((count, summary)) = parse_fetch_plan_line(trimmed) {
                    total_paths = count;
                    let stage_label = if count == 1 {
                        "1/3 · Downloading 1 delta layer".into()
                    } else {
                        format!("1/3 · Downloading {count} delta layers")
                    };
                    let detail = if summary.is_empty() {
                        "Starting download…".into()
                    } else {
                        summary
                    };
                    let _ = tx.send(WorkerEvent::DownloadProgress {
                        request_id,
                        target_version: manifest.version.clone(),
                        progress: 0.12,
                        stage_label,
                        detail,
                    });
                } else if let Some(pkg_name) = parse_copying_path_line(trimmed) {
                    copied_paths = copied_paths.saturating_add(1);
                    let progress = if total_paths > 0 {
                        0.12 + 0.78 * (copied_paths as f32 / total_paths as f32).min(1.0)
                    } else {
                        (0.16 + copied_paths as f32 * 0.02).min(0.86)
                    };
                    let detail = if total_paths > 0 {
                        format!("({copied_paths}/{total_paths}) {pkg_name}")
                    } else {
                        format!("({copied_paths}) {pkg_name}")
                    };
                    let _ = tx.send(WorkerEvent::DownloadProgress {
                        request_id,
                        target_version: manifest.version.clone(),
                        progress,
                        stage_label: "1/3 · Downloading & verifying signatures".into(),
                        detail: detail.chars().take(72).collect(),
                    });
                } else if line.starts_with("  /nix/store/") || trimmed.starts_with("warning:") {
                    // Skip the initial indented store-path list and non-fatal warnings so the
                    // progress bar reflects real layer downloads.
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }

    if let Some(h) = reader_handle {
        let _ = h.join();
    }

    let status = match child.wait() {
        Ok(s) => s,
        Err(err) => return (false, format!("nix build wait error: {err}")),
    };
    if status.success() {
        (true, String::new())
    } else if !explicit_err_line.is_empty() {
        (false, explicit_err_line)
    } else if !last_err_line.is_empty() {
        (false, last_err_line)
    } else {
        (false, format!("{prog} exited with status {status}"))
    }
}

fn parse_fetch_plan_line(trimmed: &str) -> Option<(u32, String)> {
    // Matches Nix output:
    //   "these 42 paths will be fetched (18.4 MiB download, 64.1 MiB unpacked):"
    //   "this path will be fetched (0.01 MiB download, 0.04 MiB unpacked):"
    let count = if let Some(rest) = trimmed.strip_prefix("these ") {
        let num_str = rest.split_whitespace().next()?;
        if !rest.contains("will be fetched") {
            return None;
        }
        num_str.parse::<u32>().ok()?
    } else if trimmed.starts_with("this path will be fetched") {
        1
    } else {
        return None;
    };
    let summary = trimmed
        .split_once('(')
        .and_then(|(_, after)| after.rsplit_once(')'))
        .map(|(inside, _)| inside.trim().to_string())
        .unwrap_or_default();
    Some((count, summary))
}

fn parse_copying_path_line(trimmed: &str) -> Option<String> {
    // Matches: "copying path '/nix/store/<32-char-hash>-<name>' from 'https://...'..."
    let rest = trimmed.strip_prefix("copying path '")?;
    let store_path = rest.split('\'').next()?;
    let base = store_path.rsplit('/').next()?;
    let name = match base.split_once('-') {
        Some((hash, label)) if hash.len() == 32 && !label.is_empty() => label,
        _ => base,
    };
    Some(name.to_string())
}

fn resolve_nix_bin(name: &str) -> String {
    let sw_path = format!("/run/current-system/sw/bin/{name}");
    if Path::new(&sw_path).is_file() {
        sw_path
    } else {
        name.to_string()
    }
}

fn rollback_generation(generation: u32) -> Result<(), String> {
    update_operation(&["rollback", &generation.to_string()])
}

fn clean_old_generations(keep: Option<usize>) -> Result<String, String> {
    let retention = keep.map(|n| n.to_string()).unwrap_or_else(|| "all".into());
    update_operation(&["clean", &retention])?;
    Ok(match keep {
        Some(n) => format!("Kept last {n} generations and reclaimed unused store paths"),
        None => "Reclaimed unused Nix store paths".into(),
    })
}

fn update_operation(args: &[&str]) -> Result<(), String> {
    let helper = std::fs::canonicalize("/run/current-system/sw/bin/spectre-update")
        .map_err(|err| format!("OS update helper unavailable: {err}"))?;
    let output = Command::new("/run/wrappers/bin/pkexec")
        .arg("--disable-internal-agent")
        .arg(helper)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| format!("Could not request authorization: {err}"))?;
    let detail = String::from_utf8_lossy(&output.stderr);
    match output.status.code() {
        Some(0) => Ok(()),
        Some(126) => Err("Authentication cancelled".into()),
        Some(127) if detail.to_ascii_lowercase().contains("no authentication agent") => {
            Err("No graphical authentication agent is available in this session".into())
        }
        Some(127) if detail.to_ascii_lowercase().contains("timed out") => {
            Err("Authentication timed out".into())
        }
        Some(127) => Err(format!("Authorization unavailable or denied: {}", detail.trim())),
        _ => Err(format!("Update operation failed ({}): {}", output.status, detail.trim())),
    }
}

fn nix_conf_trusts_cache(conf: &str, cache_url: &str, key: &str) -> bool {
    let normalized_url = cache_url.trim_end_matches('/');
    let mut has_key = false;
    let mut has_url = false;
    for line in conf.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((lhs, rhs)) = trimmed.split_once('=') else {
            continue;
        };
        let setting = lhs.trim();
        let val = rhs.trim();
        if matches!(setting, "trusted-public-keys" | "extra-trusted-public-keys")
            && val.split_whitespace().any(|tok| tok == key)
        {
            has_key = true;
        }
        if matches!(
            setting,
            "substituters" | "extra-substituters" | "trusted-substituters"
        ) && val
            .split_whitespace()
            .any(|tok| tok.trim_end_matches('/') == normalized_url)
        {
            has_url = true;
        }
    }
    has_key && has_url
}

fn system_nix_conf_trusts_cache(cache_url: &str) -> bool {
    std::fs::read_to_string("/etc/nix/nix.conf")
        .map(|text| nix_conf_trusts_cache(&text, cache_url, TRUSTED_PUBLIC_KEY))
        .unwrap_or(false)
}

fn current_utc_clock_label() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let mins = (secs / 60) % 60;
    let hours = (secs / 3600) % 24;
    format!("{hours:02}:{mins:02} UTC")
}

fn format_unix_date(secs: i64) -> String {
    // Civil date from Unix days (Howard Hinnant algorithm, zero external crates).
    let z = secs.div_euclid(86_400) + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn profiles_distinguish_running_and_next_boot_offline() {
        use std::fs;
        use std::os::unix::fs::symlink;

        let profiles = std::env::temp_dir().join(format!(
            "updater-profiles-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&profiles).unwrap();
        for (number, target) in [(1, "older"), (2, "latest")] {
            fs::create_dir(profiles.join(target)).unwrap();
            symlink(target, profiles.join(format!("system-{number}-link"))).unwrap();
        }
        symlink("system-2-link", profiles.join("system")).unwrap();
        let generations = |running: &str| {
            let path = fs::canonicalize(profiles.join(running)).unwrap();
            list_nixos_generations(&profiles, path.to_str().unwrap())
                .into_iter()
                .map(|g| (g.number, g.current, g.next_boot))
                .collect::<Vec<_>>()
        };
        assert_eq!(generations("older"), [(2, false, true), (1, true, false)]);
        assert_eq!(generations("latest"), [(2, true, false), (1, false, false)]);
        fs::remove_dir_all(&profiles).unwrap();
    }

    #[test]
    fn a_selected_generation_is_not_another_download() {
        let target = "/nix/store/00000000000000000000000000000001-nixos-system-f1";
        let previous = Path::new("/nix/store/00000000000000000000000000000000-nixos-system-f1");
        let check = |running: &Path, selected: Option<&Path>| {
            let manifest = ChannelManifest {
                channel: "f1-stable".into(),
                app: "spectre-f1".into(),
                version: "1.2.3".into(),
                arch: "aarch64-linux".into(),
                toplevel: target.into(),
                root_store_hash: "00000000000000000000000000000001".into(),
                cache_url: crate::model::DEFAULT_CACHE_URL.into(),
                updated_at: 1,
                updated_at_iso: String::new(),
            };
            classify_update(manifest, "now".into(), running, selected)
        };
        let latest = Path::new(target);
        assert!(matches!(check(previous, None), CheckOutcome::UpdateAvailable { .. }));
        assert!(matches!(check(previous, Some(previous)), CheckOutcome::UpdateAvailable { .. }));
        assert!(matches!(
            check(previous, Some(latest)),
            CheckOutcome::AlreadyStaged { version, toplevel } if version == "1.2.3" && toplevel == target
        ));
        assert!(matches!(check(latest, Some(latest)), CheckOutcome::UpToDate { .. }));
        assert!(matches!(check(latest, None), CheckOutcome::UpToDate { .. }));
    }

    #[test]
    fn detects_trusted_cache_key_and_url_in_nix_conf() {
        let untrusted = "substituters = https://cache.nixos.org/\ntrusted-public-keys = cache.nixos.org-1:6NCHdD59X431o0gWypbMrAURkbJ16ZPMQFGspcDShjY=\n";
        assert!(!nix_conf_trusts_cache(untrusted, "https://cache.spectre.foo", TRUSTED_PUBLIC_KEY));

        let key_only = format!(
            "substituters = https://cache.nixos.org/\nextra-trusted-public-keys = {TRUSTED_PUBLIC_KEY}\n"
        );
        assert!(!nix_conf_trusts_cache(&key_only, "https://cache.spectre.foo", TRUSTED_PUBLIC_KEY));

        let commented = format!(
            "# extra-substituters = https://cache.spectre.foo\n# trusted-public-keys = {TRUSTED_PUBLIC_KEY}\n"
        );
        assert!(!nix_conf_trusts_cache(&commented, "https://cache.spectre.foo", TRUSTED_PUBLIC_KEY));

        let trusted = format!(
            "substituters = https://cache.nixos.org/\nextra-substituters = https://cache.spectre.foo/\nextra-trusted-public-keys = {TRUSTED_PUBLIC_KEY}\n"
        );
        assert!(nix_conf_trusts_cache(&trusted, "https://cache.spectre.foo", TRUSTED_PUBLIC_KEY));
        assert!(!nix_conf_trusts_cache(&trusted, "https://mirror.example.com", TRUSTED_PUBLIC_KEY));
    }

    #[test]
    fn parses_nix_build_progress_lines() {
        assert_eq!(
            parse_fetch_plan_line("these 21 paths will be fetched (55.5 MiB download, 201.9 MiB unpacked):"),
            Some((21, "55.5 MiB download, 201.9 MiB unpacked".into()))
        );
        assert_eq!(
            parse_fetch_plan_line("this path will be fetched (0.01 MiB download, 0.04 MiB unpacked):"),
            Some((1, "0.01 MiB download, 0.04 MiB unpacked".into()))
        );
        assert_eq!(parse_fetch_plan_line("  /nix/store/00000000000000000000000000000000-foo"), None);

        assert_eq!(
            parse_copying_path_line(
                "copying path '/nix/store/lrbsfhmc6c618ya7vp2iz4c03w3i8ksr-nixos-system-specrte-nix-f1' from 'https://cache.spectre.foo'..."
            ),
            Some("nixos-system-specrte-nix-f1".into())
        );
        assert_eq!(parse_copying_path_line("warning: ignoring untrusted substituter"), None);
    }
}
