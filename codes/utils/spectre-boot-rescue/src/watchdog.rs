// SPDX-License-Identifier: GPL-3.0-only
//! Stage watchdog and interactive USB + button boot-rescue runner.

use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::{TcpListener, UdpSocket};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::display::{render_rescue_screen, Framebuffer, RescueDisplayState, RESCUE_MENU_ITEMS};
use crate::fat32_rescue::{Fat32RescueDisk, RescueAction};
use crate::gadget::{ExtraLunSpec, RescueGadget};
use crate::input::{ButtonEvent, InputListener};
use crate::logs::{collect_boot_logs, RescueContext};
use crate::os_ffi;
use crate::storage::{
    apply_staged_kernel_to_esp, discover_phone_luns, quiesce_mounted_storage, BlockDeviceLun,
    DiscoveredLuns,
};
use crate::system::{reboot, RebootMode};
use crate::{boot_hook_stage_enter, boot_hook_stage_failed, boot_hook_stage_ok};

/// Configuration for the boot-stage sentinel watchdog.
#[derive(Debug, Clone)]
pub struct WatchdogConfig {
    pub stage: String,
    pub timeout_secs: u64,
    pub sentinel: PathBuf,
    pub log_file: Option<PathBuf>,
}

const RESCUE_ACTIVE_SENTINEL: &str = "/run/spectre-debug/rescue.active";

fn write_kmsg(msg: &str) {
    if let Ok(mut f) = OpenOptions::new().write(true).open("/dev/kmsg") {
        let _ = writeln!(f, "<6>spectre-boot-rescue: {}", msg);
    }
}

/// Polls `sentinel` every `poll_interval` until it exists or `timeout` expires.
pub fn wait_for_sentinel(sentinel: &Path, timeout: Duration, poll_interval: Duration) -> bool {
    wait_for_sentinel_or_abort(sentinel, None, timeout, poll_interval, None)
}

fn wait_for_sentinel_or_abort(
    sentinel: &Path,
    abort_if_exists: Option<&Path>,
    timeout: Duration,
    poll_interval: Duration,
    heartbeat_stage: Option<&str>,
) -> bool {
    let start = Instant::now();
    let mut next_hb_secs: u64 = 5;
    loop {
        if sentinel.exists() {
            return true;
        }
        if abort_if_exists.is_some_and(|p| p.exists()) {
            return true;
        }
        let elapsed = start.elapsed();
        if elapsed >= timeout {
            return false;
        }
        if let Some(stage) = heartbeat_stage {
            if elapsed.as_secs() >= next_hb_secs {
                write_kmsg(&format!(
                    "watchdog[{}] alive t={}s/{}s waiting for {}",
                    stage,
                    elapsed.as_secs(),
                    timeout.as_secs(),
                    sentinel.display()
                ));
                next_hb_secs += 5;
            }
        }
        thread::sleep(poll_interval);
    }
}

/// Runs the stage watchdog; enters rescue mode automatically if the timeout expires.
pub fn run_watchdog(cfg: WatchdogConfig) -> i32 {
    boot_hook_stage_enter(&cfg.stage);
    let armed_msg = format!(
        "watching sentinel {} for stage={} (timeout={}s)",
        cfg.sentinel.display(),
        cfg.stage,
        cfg.timeout_secs
    );
    write_kmsg(&format!("watchdog[{}] armed: {}", cfg.stage, armed_msg));
    log_watchdog(cfg.log_file.as_deref(), &armed_msg);

    let abort_path = Path::new(RESCUE_ACTIVE_SENTINEL);
    let ok = wait_for_sentinel_or_abort(
        &cfg.sentinel,
        Some(abort_path),
        Duration::from_secs(cfg.timeout_secs),
        Duration::from_millis(100),
        Some(&cfg.stage),
    );
    if ok {
        let msg = if abort_path.exists() && !cfg.sentinel.exists() {
            format!(
                "rescue already active ({}); watchdog exiting cleanly",
                abort_path.display()
            )
        } else {
            let m = format!("sentinel {} appeared", cfg.sentinel.display());
            boot_hook_stage_ok(&cfg.stage, &m);
            m
        };
        write_kmsg(&format!("watchdog[{}] disarmed: {}", cfg.stage, msg));
        log_watchdog(cfg.log_file.as_deref(), &msg);
        return 0;
    }

    let reason = format!(
        "Stage timed out after {}s waiting for {}",
        cfg.timeout_secs,
        cfg.sentinel.display()
    );
    write_kmsg(&format!("watchdog[{}] TIMEOUT: {}", cfg.stage, reason));
    boot_hook_stage_failed(&cfg.stage, "STAGE_TIMEOUT", &reason);
    log_watchdog(cfg.log_file.as_deref(), &reason);

    run_rescue(RescueContext {
        stage: cfg.stage,
        code: "STAGE_TIMEOUT".to_string(),
        title: "Boot Stage Timeout".to_string(),
        reason,
        whole_disk: false,
    })
}

/// Runs the full boot-rescue environment (logs, framebuffer UI, USB UMS gadget, button menu).
pub fn run_rescue(mut ctx: RescueContext) -> i32 {
    write_kmsg(&format!(
        "entering rescue stage={} code={} title={}",
        ctx.stage, ctx.code, ctx.title
    ));
    let _ = fs::create_dir_all("/run/spectre-debug");
    let _ = fs::write(RESCUE_ACTIVE_SENTINEL, format!("{}\n", std::process::id()));
    ctx.enrich_from_error_json();
    boot_hook_stage_failed(&ctx.stage, &ctx.code, &ctx.reason);

    let quiesce_notes = quiesce_mounted_storage();
    for line in &quiesce_notes {
        eprintln!("spectre-boot-rescue: {}", line);
    }

    let mut discovered = discover_phone_luns(ctx.whole_disk);
    let (mut extra_specs, mut luns_summary) = open_discovered_luns(&discovered, ctx.whole_disk);

    let collected = collect_boot_logs(&ctx, &luns_summary);
    // Clear persisted kernel oops/panic pstore dumps ONLY after they are safely captured into
    // SPECTRE_DBG/PSTORE.LOG so the next fresh test boot does not re-trigger auto-rescue.
    clear_consumed_pstore_crash_dumps();
    let log_tail = build_on_screen_log_tail(&collected);
    let shared_lun0 = Arc::new(Mutex::new(Fat32RescueDisk::new(
        &collected.into_rescue_files(),
    )));

    let mut fb = Framebuffer::open_fb0().ok();
    write_kmsg(&format!("fb0 open={}", fb.is_some()));
    let mut input = InputListener::open_all();

    let mut selected_idx: usize = 0;
    let mut status_line = String::from("Initializing USB Mass Storage gadget...");
    let mut gadget_label = String::from("Starting...");

    render_rescue_screen(
        fb.as_mut(),
        &RescueDisplayState {
            stage: &ctx.stage,
            code: &ctx.code,
            title: &ctx.title,
            reason: &ctx.reason,
            gadget_mode: &gadget_label,
            luns: &luns_summary,
            log_tail: &log_tail,
            status_line: &status_line,
            selected_idx,
        },
    );

    let mut gadget = match RescueGadget::start(shared_lun0.clone(), extra_specs) {
        Ok(g) => {
            gadget_label = g.mode().label().to_string();
            write_kmsg(&format!("USB UMS gadget started: {}", gadget_label));
            status_line = "USB Mass Storage active. Waiting for host or buttons.".to_string();
            Some(g)
        }
        Err(e) => {
            eprintln!("spectre-boot-rescue: failed starting USB gadget: {}", e);
            write_kmsg(&format!("USB UMS gadget failed: {}", e));
            gadget_label = format!("UNAVAILABLE ({})", e);
            status_line =
                "USB UMS failed to bind; inspect log above or use VOL+/VOL-/POWER to reboot."
                    .to_string();
            None
        }
    };

    render_rescue_screen(
        fb.as_mut(),
        &RescueDisplayState {
            stage: &ctx.stage,
            code: &ctx.code,
            title: &ctx.title,
            reason: &ctx.reason,
            gadget_mode: &gadget_label,
            luns: &luns_summary,
            log_tail: &log_tail,
            status_line: &status_line,
            selected_idx,
        },
    );

    loop {
        if let Some(action) = gadget.as_mut().and_then(|g| g.poll_action()) {
            match action {
                RescueAction::RebootFastboot => {
                    status_line = "Host requested reboot-fastboot...".to_string();
                    render_rescue_screen(
                        fb.as_mut(),
                        &RescueDisplayState {
                            stage: &ctx.stage,
                            code: &ctx.code,
                            title: &ctx.title,
                            reason: &ctx.reason,
                            gadget_mode: &gadget_label,
                            luns: &luns_summary,
                            log_tail: &log_tail,
                            status_line: &status_line,
                            selected_idx,
                        },
                    );
                    if let Some(ref mut g) = gadget {
                        g.stop();
                    }
                    let _ = reboot(RebootMode::Fastboot);
                    return 0;
                }
                RescueAction::RebootNormal => {
                    if let Some(ref mut g) = gadget {
                        g.stop();
                    }
                    let _ = reboot(RebootMode::Normal);
                    return 0;
                }
                RescueAction::RebootRecovery => {
                    if let Some(ref mut g) = gadget {
                        g.stop();
                    }
                    let _ = reboot(RebootMode::Recovery);
                    return 0;
                }
                RescueAction::PowerOff => {
                    if let Some(ref mut g) = gadget {
                        g.stop();
                    }
                    let _ = reboot(RebootMode::PowerOff);
                    return 0;
                }
                RescueAction::SwapKernel => {
                    thread::sleep(Duration::from_millis(500));
                    let staged = {
                        let guard = shared_lun0.lock().unwrap_or_else(|e| e.into_inner());
                        guard.extract_staged_kernel()
                    };
                    status_line = match discovered.userdata.as_ref() {
                        Some(ud) => match apply_staged_kernel_to_esp(&ud.dev_path, &staged) {
                            Ok(msg) => {
                                write_kmsg(&format!("swap-kernel OK: {}", msg));
                                msg
                            }
                            Err(err) => {
                                write_kmsg(&format!("swap-kernel failed: {}", err));
                                format!("swap-kernel failed: {}", err)
                            }
                        },
                        None => "swap-kernel failed: userdata partition not found".to_string(),
                    };
                    render_rescue_screen(
                        fb.as_mut(),
                        &RescueDisplayState {
                            stage: &ctx.stage,
                            code: &ctx.code,
                            title: &ctx.title,
                            reason: &ctx.reason,
                            gadget_mode: &gadget_label,
                            luns: &luns_summary,
                            log_tail: &log_tail,
                            status_line: &status_line,
                            selected_idx,
                        },
                    );
                }
                RescueAction::SwapKernelAndReboot => {
                    status_line = "Applying KERNEL/* to ESP and rebooting...".to_string();
                    render_rescue_screen(
                        fb.as_mut(),
                        &RescueDisplayState {
                            stage: &ctx.stage,
                            code: &ctx.code,
                            title: &ctx.title,
                            reason: &ctx.reason,
                            gadget_mode: &gadget_label,
                            luns: &luns_summary,
                            log_tail: &log_tail,
                            status_line: &status_line,
                            selected_idx,
                        },
                    );
                    thread::sleep(Duration::from_millis(500));
                    let staged = {
                        let guard = shared_lun0.lock().unwrap_or_else(|e| e.into_inner());
                        guard.extract_staged_kernel()
                    };
                    let res = match discovered.userdata.as_ref() {
                        Some(ud) => apply_staged_kernel_to_esp(&ud.dev_path, &staged),
                        None => Err("userdata partition not found".to_string()),
                    };
                    match res {
                        Ok(msg) => {
                            write_kmsg(&format!("swap-and-reboot OK: {}", msg));
                            status_line = format!("{} -- Rebooting...", msg);
                            render_rescue_screen(
                                fb.as_mut(),
                                &RescueDisplayState {
                                    stage: &ctx.stage,
                                    code: &ctx.code,
                                    title: &ctx.title,
                                    reason: &ctx.reason,
                                    gadget_mode: &gadget_label,
                                    luns: &luns_summary,
                                    log_tail: &log_tail,
                                    status_line: &status_line,
                                    selected_idx,
                                },
                            );
                            if let Some(ref mut g) = gadget {
                                g.stop();
                            }
                            let _ = reboot(RebootMode::Normal);
                            return 0;
                        }
                        Err(err) => {
                            write_kmsg(&format!("swap-and-reboot FAILED: {}", err));
                            status_line = format!("swap-and-reboot failed: {}", err);
                            render_rescue_screen(
                                fb.as_mut(),
                                &RescueDisplayState {
                                    stage: &ctx.stage,
                                    code: &ctx.code,
                                    title: &ctx.title,
                                    reason: &ctx.reason,
                                    gadget_mode: &gadget_label,
                                    luns: &luns_summary,
                                    log_tail: &log_tail,
                                    status_line: &status_line,
                                    selected_idx,
                                },
                            );
                        }
                    }
                }
                RescueAction::ExposeRawUfs => {
                    if let Some(ref mut g) = gadget {
                        g.stop();
                    }
                    ctx.whole_disk = true;
                    discovered = discover_phone_luns(true);
                    (extra_specs, luns_summary) = open_discovered_luns(&discovered, true);
                    match RescueGadget::start(shared_lun0.clone(), extra_specs) {
                        Ok(g) => {
                            gadget_label = g.mode().label().to_string();
                            gadget = Some(g);
                            status_line = "Switched LUN 1 to raw whole UFS disk".to_string();
                        }
                        Err(e) => {
                            eprintln!("spectre-boot-rescue: failed restarting gadget: {}", e);
                            gadget_label = format!("UNAVAILABLE ({})", e);
                            gadget = None;
                            status_line = format!("Failed restarting UMS for raw UFS: {}", e);
                        }
                    }
                    render_rescue_screen(
                        fb.as_mut(),
                        &RescueDisplayState {
                            stage: &ctx.stage,
                            code: &ctx.code,
                            title: &ctx.title,
                            reason: &ctx.reason,
                            gadget_mode: &gadget_label,
                            luns: &luns_summary,
                            log_tail: &log_tail,
                            status_line: &status_line,
                            selected_idx,
                        },
                    );
                }
            }
        }

        let mut redraw = false;
        for ev in input.poll_events() {
            match ev {
                ButtonEvent::VolumeDown => {
                    selected_idx = (selected_idx + 1) % RESCUE_MENU_ITEMS.len();
                    redraw = true;
                }
                ButtonEvent::VolumeUp => {
                    selected_idx = if selected_idx == 0 {
                        RESCUE_MENU_ITEMS.len() - 1
                    } else {
                        selected_idx - 1
                    };
                    redraw = true;
                }
                ButtonEvent::Power => {
                    let mode = match selected_idx {
                        0 => RebootMode::Fastboot,
                        1 => RebootMode::Normal,
                        2 => RebootMode::Recovery,
                        _ => RebootMode::PowerOff,
                    };
                    status_line = format!("Executing {}...", RESCUE_MENU_ITEMS[selected_idx]);
                    render_rescue_screen(
                        fb.as_mut(),
                        &RescueDisplayState {
                            stage: &ctx.stage,
                            code: &ctx.code,
                            title: &ctx.title,
                            reason: &ctx.reason,
                            gadget_mode: &gadget_label,
                            luns: &luns_summary,
                            log_tail: &log_tail,
                            status_line: &status_line,
                            selected_idx,
                        },
                    );
                    if let Some(ref mut g) = gadget {
                        g.stop();
                    }
                    let _ = reboot(mode);
                    return 0;
                }
            }
        }

        if redraw {
            render_rescue_screen(
                fb.as_mut(),
                &RescueDisplayState {
                    stage: &ctx.stage,
                    code: &ctx.code,
                    title: &ctx.title,
                    reason: &ctx.reason,
                    gadget_mode: &gadget_label,
                    luns: &luns_summary,
                    log_tail: &log_tail,
                    status_line: &status_line,
                    selected_idx,
                },
            );
        }

        thread::sleep(Duration::from_millis(250));
    }
}

fn push_log_tail<'a>(lines: &mut Vec<&'a str>, src: &'a str, max_take: usize) {
    let non_empty: Vec<&'a str> = src
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty())
        .collect();
    let start = non_empty.len().saturating_sub(max_take);
    lines.extend_from_slice(&non_empty[start..]);
}

fn build_on_screen_log_tail(collected: &crate::logs::CollectedLogs) -> String {
    let mut lines: Vec<&str> = Vec::new();
    if !collected.stage2.starts_with("(stage-2 not active") {
        push_log_tail(&mut lines, &collected.stage2, 10);
    }
    push_log_tail(&mut lines, &collected.stage1, 10);
    push_log_tail(&mut lines, &collected.dmesg, 12);
    let start = lines.len().saturating_sub(24);
    lines[start..].join("\n")
}

fn open_discovered_luns(
    discovered: &DiscoveredLuns,
    whole_disk: bool,
) -> (Vec<ExtraLunSpec>, Vec<String>) {
    let mut specs = Vec::new();
    let mut summary = vec!["LUN 0: SPECTRE_DBG (64 MiB FAT32 R/W)".to_string()];

    if whole_disk {
        if let Some(ref raw) = discovered.raw_ufs {
            match BlockDeviceLun::open(&raw.dev_path, false, "RAW UFS DISK") {
                Ok(lun) => {
                    summary.push(format!("LUN 1: {} (raw UFS R/W)", raw.dev_path.display()));
                    specs.push(ExtraLunSpec {
                        path: raw.dev_path.clone(),
                        read_only: false,
                        backend: Box::new(lun),
                    });
                    return (specs, summary);
                }
                Err(e) => {
                    summary.push(format!(
                        "LUN 1: failed opening raw UFS {}: {}",
                        raw.dev_path.display(),
                        e
                    ));
                }
            }
        }
    }

    if let Some(ref ud) = discovered.userdata {
        match BlockDeviceLun::open_with_default_block_size(&ud.dev_path, false, 4096, "USERDATA") {
            Ok(lun) => {
                summary.push(format!(
                    "LUN 1: {} (userdata R/W)",
                    ud.dev_path.display()
                ));
                specs.push(ExtraLunSpec {
                    path: ud.dev_path.clone(),
                    read_only: false,
                    backend: Box::new(lun),
                });
            }
            Err(e) => {
                summary.push(format!(
                    "LUN 1: failed opening {}: {}",
                    ud.dev_path.display(),
                    e
                ));
            }
        }
    }

    if let Some(ref boot) = discovered.active_boot {
        match BlockDeviceLun::open(&boot.dev_path, false, &boot.part_name.to_ascii_uppercase()) {
            Ok(lun) => {
                let idx = specs.len() + 1;
                summary.push(format!(
                    "LUN {}: {} ({} R/W)",
                    idx,
                    boot.dev_path.display(),
                    boot.part_name
                ));
                specs.push(ExtraLunSpec {
                    path: boot.dev_path.clone(),
                    read_only: false,
                    backend: Box::new(lun),
                });
            }
            Err(e) => {
                summary.push(format!(
                    "LUN {}: failed opening {}: {}",
                    specs.len() + 1,
                    boot.dev_path.display(),
                    e
                ));
            }
        }
    }

    (specs, summary)
}

fn clear_consumed_pstore_crash_dumps() {
    let Ok(entries) = fs::read_dir("/sys/fs/pstore") else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with("dmesg-ramoops-") {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Streams `/dev/kmsg` live over UDP and TCP for real-time USB NCM boot debugging.
pub fn run_logstream(bind_addr: &str, udp_targets: &[String], stop_paths: &[PathBuf]) -> i32 {
    let udp = UdpSocket::bind("0.0.0.0:0").ok();
    if let Some(ref sock) = udp {
        let _ = sock.set_broadcast(true);
    }
    let listener = TcpListener::bind(bind_addr).ok();
    if let Some(ref l) = listener {
        let _ = l.set_nonblocking(true);
    }

    let mut kmsg = fs::OpenOptions::new()
        .read(true)
        .custom_flags(os_ffi::O_NONBLOCK)
        .open("/dev/kmsg")
        .ok();

    let mut history: Vec<u8> = Vec::with_capacity(256 * 1024);
    let mut clients: Vec<std::net::TcpStream> = Vec::new();
    let mut buf = [0u8; 8192];

    write_kmsg(&format!(
        "logstream active (tcp={} udp={})",
        bind_addr,
        udp_targets.join(",")
    ));

    loop {
        if stop_paths.iter().any(|p| p.exists()) {
            return 0;
        }

        if let Some(ref l) = listener {
            while let Ok((mut stream, _)) = l.accept() {
                let _ = stream.set_write_timeout(Some(Duration::from_millis(200)));
                let _ = stream.write_all(&history);
                let _ = stream.set_nonblocking(true);
                clients.push(stream);
            }
        }

        let mut got_data = false;
        if let Some(ref mut f) = kmsg {
            loop {
                match f.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        got_data = true;
                        let chunk = &buf[..n];
                        if history.len() + n <= 512 * 1024 {
                            history.extend_from_slice(chunk);
                        }
                        if let Some(ref sock) = udp {
                            for target in udp_targets {
                                let _ = sock.send_to(chunk, target);
                            }
                        }
                        clients.retain_mut(|c| c.write_all(chunk).is_ok());
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(e) if e.raw_os_error() == Some(32) => continue, // EPIPE: ring buffer wrapped
                    Err(_) => break,
                }
            }
        }

        if !got_data {
            thread::sleep(Duration::from_millis(25));
        }
    }
}

fn log_watchdog(path: Option<&Path>, msg: &str) {
    let line = format!("spectre-boot-rescue[watchdog]: {}\n", msg);
    eprint!("{}", line);
    if let Some(p) = path {
        if let Some(parent) = p.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(p) {
            let _ = f.write_all(line.as_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watchdog_succeeds_when_sentinel_exists_and_times_out_when_missing() {
        let sentinel = std::env::temp_dir().join(format!(
            "spectre-watchdog-sentinel-{}",
            std::process::id()
        ));
        let _ = fs::remove_file(&sentinel);
        assert!(!wait_for_sentinel(
            &sentinel,
            Duration::from_millis(60),
            Duration::from_millis(20)
        ));

        fs::write(&sentinel, b"ok").unwrap();
        assert!(wait_for_sentinel(
            &sentinel,
            Duration::from_millis(60),
            Duration::from_millis(20)
        ));

        let log_file = std::env::temp_dir().join(format!(
            "spectre-watchdog-log-{}.log",
            std::process::id()
        ));
        let _ = fs::remove_file(&log_file);
        let rc = run_watchdog(WatchdogConfig {
            stage: "stage2".into(),
            timeout_secs: 2,
            sentinel: sentinel.clone(),
            log_file: Some(log_file.clone()),
        });
        assert_eq!(rc, 0);
        let log_text = fs::read_to_string(&log_file).unwrap();
        assert!(log_text.contains("appeared"));
        let _ = fs::remove_file(&log_file);
        let _ = fs::remove_file(&sentinel);
    }
}
