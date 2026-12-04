// SPDX-License-Identifier: GPL-3.0-only
//! SpectreOS clean-room USB Mass Storage boot-rescue, diagnostic collector, and stage watchdog.

#![cfg_attr(not(feature = "debug-hooks"), allow(dead_code))]

pub mod display;
pub mod fat32_rescue;
pub mod gadget;
pub mod input;
pub mod logs;
mod os_ffi;
pub mod storage;
pub mod system;
pub mod ums_protocol;
pub mod watchdog;

/// Compile-time switch controlling whether debug boot hooks and rescue flows are active.
pub const DEBUG_HOOKS_ENABLED: bool = cfg!(feature = "debug-hooks");

/// Records entry into a boot stage when `debug-hooks` is enabled; compiles to a no-op otherwise.
#[cfg(feature = "debug-hooks")]
pub fn boot_hook_stage_enter(stage: &str) {
    record_hook_event(stage, "ENTER", "");
}

/// Records entry into a boot stage (compile-time no-op when `debug-hooks` is disabled).
#[cfg(not(feature = "debug-hooks"))]
#[inline(always)]
pub fn boot_hook_stage_enter(_stage: &str) {}

/// Records successful completion of a boot stage when `debug-hooks` is enabled; compiles to a no-op otherwise.
#[cfg(feature = "debug-hooks")]
pub fn boot_hook_stage_ok(stage: &str, detail: &str) {
    record_hook_event(stage, "OK", detail);
}

/// Records successful completion of a boot stage (compile-time no-op when `debug-hooks` is disabled).
#[cfg(not(feature = "debug-hooks"))]
#[inline(always)]
pub fn boot_hook_stage_ok(_stage: &str, _detail: &str) {}

/// Records a failed boot stage when `debug-hooks` is enabled; compiles to a no-op otherwise.
#[cfg(feature = "debug-hooks")]
pub fn boot_hook_stage_failed(stage: &str, code: &str, reason: &str) {
    let detail = if code.is_empty() {
        reason.to_string()
    } else {
        format!("[{}] {}", code, reason)
    };
    record_hook_event(stage, "FAILED", &detail);
    let _ = std::fs::create_dir_all("/run/spectre-debug");
    let _ = std::fs::write(
        "/run/spectre-debug/last-failure.txt",
        format!("stage={}\ncode={}\nreason={}\n", stage, code, reason),
    );
}

/// Records a failed boot stage (compile-time no-op when `debug-hooks` is disabled).
#[cfg(not(feature = "debug-hooks"))]
#[inline(always)]
pub fn boot_hook_stage_failed(_stage: &str, _code: &str, _reason: &str) {}

#[cfg(feature = "debug-hooks")]
fn record_hook_event(stage: &str, event: &str, detail: &str) {
    use std::io::Write;

    let uptime = std::fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next().map(str::to_owned))
        .unwrap_or_else(|| "0.00".to_string());
    let line = if detail.is_empty() {
        format!("[{}] {} {}\n", uptime, event, stage)
    } else {
        format!("[{}] {} {}: {}\n", uptime, event, stage, detail)
    };

    if std::fs::create_dir_all("/run/spectre-debug").is_ok() {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("/run/spectre-debug/hooks.log")
        {
            let _ = f.write_all(line.as_bytes());
        }
    }
    if let Ok(mut kmsg) = std::fs::OpenOptions::new().write(true).open("/dev/kmsg") {
        let _ = writeln!(kmsg, "spectre-boot-rescue: {}", line.trim_end());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_hooks_feature_flag_matches_cfg() {
        #[cfg(feature = "debug-hooks")]
        assert!(DEBUG_HOOKS_ENABLED);
        #[cfg(not(feature = "debug-hooks"))]
        assert!(!DEBUG_HOOKS_ENABLED);
    }

    #[test]
    fn hook_helpers_link_and_run_safely() {
        boot_hook_stage_enter("test-stage");
        boot_hook_stage_ok("test-stage", "ok");
        boot_hook_stage_failed("test-stage", "ERR", "simulated");
    }
}
