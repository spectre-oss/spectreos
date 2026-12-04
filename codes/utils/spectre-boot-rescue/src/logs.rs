// SPDX-License-Identifier: GPL-3.0-only
//! Boot-log collector for stage-1, stage-2, kernel ring buffer, pstore, and hardware state.

use std::fs;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::fat32_rescue::{default_cmd_template, default_readme_text, RescueFiles};
use crate::os_ffi;

/// Context describing why the device entered boot rescue.
#[derive(Debug, Clone)]
pub struct RescueContext {
    pub stage: String,
    pub code: String,
    pub title: String,
    pub reason: String,
    pub whole_disk: bool,
}

impl RescueContext {
    /// Enriches unset/generic context fields from `/.error.json` when present.
    pub fn enrich_from_error_json(&mut self) {
        let Ok(raw) = fs::read_to_string("/.error.json") else {
            return;
        };
        if self.code.is_empty() || self.code == "BOOT_FAILED" {
            if let Some(code) = extract_json_string(&raw, "code") {
                self.code = code;
            }
        }
        if self.title.is_empty() || self.title == "SpectreOS Boot Failure" {
            if let Some(title) = extract_json_string(&raw, "title") {
                self.title = title;
            }
        }
        if self.reason.is_empty() || self.reason == "Boot failure triggered rescue mode" {
            if let Some(msg) = extract_json_string(&raw, "message") {
                self.reason = msg;
            }
        }
    }
}

/// All collected boot logs prepared for `SPECTRE_DBG`.
#[derive(Debug, Clone)]
pub struct CollectedLogs {
    pub bootrpt: String,
    pub dmesg: String,
    pub stage1: String,
    pub stage2: String,
    pub pstore: String,
}

impl CollectedLogs {
    pub fn into_rescue_files(self) -> RescueFiles {
        RescueFiles {
            readme: default_readme_text(),
            bootrpt: self.bootrpt,
            dmesg: self.dmesg,
            stage1: self.stage1,
            stage2: self.stage2,
            pstore: self.pstore,
            cmd_txt: default_cmd_template(),
        }
    }
}

/// Collects kernel, stage-1, stage-2, pstore, and hardware/LUN diagnostic logs.
pub fn collect_boot_logs(ctx: &RescueContext, luns_summary: &[String]) -> CollectedLogs {
    let dmesg = collect_dmesg();
    let stage1 = collect_stage1();
    let stage2 = collect_stage2(ctx);
    let pstore = collect_pstore();
    let bootrpt = build_boot_report(ctx, luns_summary);

    CollectedLogs {
        bootrpt,
        dmesg,
        stage1,
        stage2,
        pstore,
    }
}

/// Collects kernel dmesg via `klogctl(SYSLOG_ACTION_READ_ALL)` and `/dev/kmsg` (non-blocking).
pub fn collect_dmesg() -> String {
    let mut out = String::new();
    match os_ffi::read_klog_ring() {
        Ok(ring) if !ring.trim().is_empty() => {
            out.push_str("=== klogctl (SYSLOG_ACTION_READ_ALL) ===\n");
            out.push_str(&ring);
            if !out.ends_with('\n') {
                out.push('\n');
            }
        }
        Ok(_) | Err(_) => {}
    }

    let kmsg = drain_dev_kmsg(Path::new("/dev/kmsg"));
    if !kmsg.is_empty() {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str("=== /dev/kmsg ===\n");
        out.push_str(&kmsg);
    }

    if out.is_empty() {
        out.push_str("(kernel dmesg unavailable: neither klogctl nor /dev/kmsg readable)\n");
    }
    out
}

fn drain_dev_kmsg(path: &Path) -> String {
    let Ok(mut f) = fs::OpenOptions::new()
        .read(true)
        .custom_flags(os_ffi::O_NONBLOCK)
        .open(path)
    else {
        return String::new();
    };
    let mut out = String::new();
    let mut buf = [0u8; 8192];
    let max_bytes = 2 * 1024 * 1024;
    loop {
        if out.len() >= max_bytes {
            out.push_str("...[truncated]\n");
            break;
        }
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => out.push_str(&String::from_utf8_lossy(&buf[..n])),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
            Err(e) if e.raw_os_error() == Some(32) => continue, // EPIPE: ring buffer wrapped
            Err(_) => break,
        }
    }
    out
}

/// Collects stage-1 logs, debug hook logs, and `/.error.json`.
pub fn collect_stage1() -> String {
    let paths = [
        "/run/log/stage-1.log",
        "/run/spectre-debug/stage1.log",
        "/run/spectre-debug/hooks.log",
        "/run/spectre-debug/last-failure.txt",
        "/.error.json",
    ];
    let mut out = String::new();
    for p in paths {
        if let Ok(content) = fs::read_to_string(p) {
            out.push_str(&format!("=== {} ===\n{}\n", p, content.trim_end()));
        }
    }
    if out.is_empty() {
        out.push_str("(no stage-1 log files found)\n");
    }
    out
}

/// Collects stage-2 journal, failed systemd units, and wisp logs with bounded timeouts.
pub fn collect_stage2(ctx: &RescueContext) -> String {
    let in_stage2 = ctx.stage == "stage2" || Path::new("/run/systemd/system").exists();
    let mut out = String::new();

    for p in ["/run/spectre-debug/stage2.log", "/var/log/wisp.log"] {
        if let Ok(content) = fs::read_to_string(p) {
            out.push_str(&format!("=== {} ===\n{}\n", p, content.trim_end()));
        }
    }

    if !in_stage2 {
        if out.is_empty() {
            out.push_str("(stage-2 not active; skipped journalctl/systemctl collection)\n");
        }
        return out;
    }

    let commands: [(&str, &[&str]); 3] = [
        ("systemctl --failed", &["--failed", "--no-pager"]),
        (
            "systemctl status wisp.service",
            &["status", "wisp.service", "--no-pager"],
        ),
        (
            "journalctl -b 0 -n 1000",
            &["-b", "0", "--no-pager", "-n", "1000"],
        ),
    ];

    for (idx, (label, args)) in commands.iter().enumerate() {
        let bin = if idx < 2 {
            "systemctl"
        } else {
            "journalctl"
        };
        if let Some(res) = run_command_with_timeout(bin, args, Duration::from_secs(3)) {
            out.push_str(&format!("=== {} ===\n{}\n", label, res.trim_end()));
        }
    }

    if out.is_empty() {
        out.push_str("(stage-2 logs unavailable)\n");
    }
    out
}

/// Collects persistent crash/ramoops logs from `/sys/fs/pstore`, `/var/lib/systemd/pstore`,
/// and early stage-1 snapshot `/run/spectre-debug/pstore-early.log`.
pub fn collect_pstore() -> String {
    let mut out = String::new();
    let _ = fs::create_dir_all("/sys/fs/pstore");
    let _ = os_ffi::linux_mount(Some("pstore"), "/sys/fs/pstore", Some("pstore"), 0);
    for dir in ["/sys/fs/pstore", "/var/lib/systemd/pstore"] {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        let mut paths: Vec<_> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .collect();
        paths.sort();
        for p in paths {
            if let Ok(bytes) = fs::read(&p) {
                let capped = &bytes[..bytes.len().min(512 * 1024)];
                out.push_str(&format!(
                    "=== {} ===\n{}\n",
                    p.display(),
                    String::from_utf8_lossy(capped).trim_end()
                ));
            }
        }
    }
    if out.is_empty() {
        if let Ok(early) = fs::read_to_string("/run/spectre-debug/pstore-early.log") {
            if !early.trim().is_empty() {
                out.push_str(&early);
                if !out.ends_with('\n') {
                    out.push('\n');
                }
            }
        }
    }
    if out.is_empty() {
        out.push_str("(no pstore / ramoops records found)\n");
    }
    out
}

/// Builds a structured `BOOTRPT.TXT` summary of failure context, kernel/mounts, block devices, and LUNs.
pub fn build_boot_report(ctx: &RescueContext, luns_summary: &[String]) -> String {
    let uptime = fs::read_to_string("/proc/uptime")
        .unwrap_or_else(|_| "unavailable".to_string());
    let kernel = fs::read_to_string("/proc/version")
        .unwrap_or_else(|_| "unavailable".to_string());
    let cmdline = fs::read_to_string("/proc/cmdline")
        .unwrap_or_else(|_| "unavailable".to_string());
    let mounts = fs::read_to_string("/proc/mounts")
        .unwrap_or_else(|_| "unavailable".to_string());

    let mut block_info = String::new();
    if let Ok(entries) = fs::read_dir("/sys/class/block") {
        let mut names: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        names.sort();
        for dir in names {
            let uevent_path = dir.join("uevent");
            if let Ok(uev) = fs::read_to_string(&uevent_path) {
                let devname = dir.file_name().and_then(|n| n.to_str()).unwrap_or("?");
                let compacted = uev
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                block_info.push_str(&format!("  {}: {}\n", devname, compacted));
            }
        }
    }
    if block_info.is_empty() {
        block_info.push_str("  (none discovered)\n");
    }

    let mut luns_text = String::new();
    for line in luns_summary {
        luns_text.push_str("  ");
        luns_text.push_str(line);
        luns_text.push('\n');
    }
    if luns_text.is_empty() {
        luns_text.push_str("  LUN 0: SPECTRE_DBG (virtual FAT32)\n");
    }

    format!(
        "SpectreOS Boot Rescue Report\n\
         ============================\n\
         Stage:      {}\n\
         Code:       {}\n\
         Title:      {}\n\
         Reason:     {}\n\
         WholeDisk:  {}\n\
         Uptime:     {}\n\
         Kernel:     {}\n\
         Cmdline:    {}\n\n\
         Exported USB LUNs:\n{}\n\
         Mounts (/proc/mounts):\n{}\n\
         Block Devices (/sys/class/block/*/uevent):\n{}\n",
        ctx.stage,
        ctx.code,
        ctx.title,
        ctx.reason,
        ctx.whole_disk,
        uptime.trim(),
        kernel.trim(),
        cmdline.trim(),
        luns_text.trim_end(),
        mounts.trim(),
        block_info.trim_end()
    )
}

fn run_command_with_timeout(program: &str, args: &[&str], timeout: Duration) -> Option<String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                let out = child.wait_with_output().ok()?;
                let mut combined = String::from_utf8_lossy(&out.stdout).into_owned();
                let err = String::from_utf8_lossy(&out.stderr);
                if !err.trim().is_empty() {
                    if !combined.is_empty() && !combined.ends_with('\n') {
                        combined.push('\n');
                    }
                    combined.push_str(&err);
                }
                return Some(combined);
            }
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Some(format!("({program} timed out after {}s)\n", timeout.as_secs()));
                }
                thread::sleep(Duration::from_millis(25));
            }
            Err(_) => return None,
        }
    }
}

fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let pos = json.find(&needle)?;
    let rest = &json[pos + needle.len()..];
    let colon = rest.find(':')?;
    let after_colon = rest[colon + 1..].trim_start();
    if !after_colon.starts_with('"') {
        return None;
    }
    let mut out = String::new();
    let mut escaped = false;
    for ch in after_colon[1..].chars() {
        if escaped {
            match ch {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '\\' => out.push('\\'),
                '"' => out.push('"'),
                other => out.push(other),
            }
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(out);
        } else {
            out.push(ch);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_helper_and_boot_report_work() {
        let raw = r#"{"code":"INIT_FAILED","title":"Mount Failed","message":"Line1\nLine2"}"#;
        assert_eq!(extract_json_string(raw, "code").as_deref(), Some("INIT_FAILED"));
        assert_eq!(
            extract_json_string(raw, "message").as_deref(),
            Some("Line1\nLine2")
        );

        let ctx = RescueContext {
            stage: "stage1".into(),
            code: "TEST_CODE".into(),
            title: "Test Title".into(),
            reason: "Test Reason".into(),
            whole_disk: false,
        };
        let rpt = build_boot_report(&ctx, &["LUN 0: SPECTRE_DBG".into()]);
        assert!(rpt.contains("TEST_CODE"));
        assert!(rpt.contains("LUN 0: SPECTRE_DBG"));
    }
}
