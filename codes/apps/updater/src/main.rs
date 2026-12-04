//! Standalone SpectreOS System Updater Wayland application (`spectre-updater`).
//!
//! Launches natively inside Wisp (or any Wayland compositor) with `app_id = "org.spectreos.Updater"`,
//! runs all Nix / network / generation operations on a background worker thread, syncs dark/light
//! theme with `~/.config/wisp/settings.conf`, and emits Freedesktop notifications when updates
//! are discovered or ready to restart.

mod auth_demo;

use bhoo::window::{self, FrameAction, WindowOptions};
use spectre_updater::worker::{UpdaterWorker, WorkerCommand, read_wisp_dark_theme};
use spectre_updater::{ChannelId, UpdaterAction, UpdaterApp};
use std::process::{Command, Stdio};

fn send_freedesktop_notification(title: &str, body: &str) {
    let _ = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.freedesktop.Notifications",
            "--object-path",
            "/org/freedesktop/Notifications",
            "--method",
            "org.freedesktop.Notifications.Notify",
            "System Update",
            "0",
            "org.spectreos.Updater",
            title,
            body,
            "['default', 'Open Updater']",
            "{'urgency': <byte 1>, 'desktop-entry': <'org.spectreos.Updater'>}",
            "8000",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn dispatch_action(worker: &UpdaterWorker, action: UpdaterAction) {
    match action {
        UpdaterAction::None => {}
        UpdaterAction::CheckForUpdates {
            request_id,
            channel,
            cache_url,
        } => worker.send(WorkerCommand::CheckForUpdates {
            request_id,
            channel,
            cache_url,
        }),
        UpdaterAction::InstallUpdate {
            request_id,
            manifest,
            cache_url,
        } => worker.send(WorkerCommand::InstallUpdate {
            request_id,
            manifest,
            cache_url,
        }),
        UpdaterAction::CancelTransfer => worker.cancel_transfer(),
        UpdaterAction::RebootNow => worker.send(WorkerCommand::RebootNow),
        UpdaterAction::RollbackGeneration {
            request_id,
            generation,
        } => worker.send(WorkerCommand::RollbackGeneration {
            request_id,
            generation,
        }),
        UpdaterAction::CleanOldGenerations { request_id, keep } => {
            worker.send(WorkerCommand::CleanOldGenerations { request_id, keep });
        }
        UpdaterAction::RefreshGenerations { .. } => worker.send(WorkerCommand::ProbeSystem),
        UpdaterAction::SavePrefs(prefs) => worker.send(WorkerCommand::SavePrefs(prefs)),
        UpdaterAction::Notify { title, body } => send_freedesktop_notification(&title, &body),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut cli_channel: Option<ChannelId> = None;
    let mut auth_preview = None;
    let mut open_prompt = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                println!("spectre-updater [--channel p4a-stable|p4a-nightly|f1-stable|f1-nightly]\n                 spectre-updater --demo-auth <path-to-spectre-polkit> [--open-prompt]");
                return Ok(());
            }
            "--demo-auth" => {
                let executable = args.next().ok_or("--demo-auth requires the prompt executable")?;
                auth_preview = Some(std::fs::canonicalize(executable)?);
            }
            "--open-prompt" => open_prompt = true,
            "--channel" => {
                let val = args.next().ok_or("--channel requires a channel name")?;
                cli_channel = Some(
                    ChannelId::from_slug(&val)
                        .ok_or_else(|| format!("Unknown channel '{val}'"))?,
                );
            }
            other => return Err(format!("Unexpected argument '{other}'").into()),
        }
    }

    if let Some(executable) = auth_preview {
        return auth_demo::run(&executable, open_prompt);
    }
    if open_prompt {
        return Err("--open-prompt requires --demo-auth".into());
    }

    let worker = UpdaterWorker::spawn();
    let mut app = UpdaterApp::default();
    if let Some(ch) = cli_channel {
        app = app.with_channel(ch);
    }

    let mut dark = read_wisp_dark_theme();
    let mut last_theme_poll = -10.0_f64;

    window::run(
        WindowOptions {
            title: "System Update".into(),
            app_id: Some("org.spectreos.Updater".into()),
            size: [400, 765],
            decorations: false,
            capture: std::env::var_os("BHOO_CAPTURE").map(Into::into),
            ..WindowOptions::default()
        },
        move |f| {
            let now = f.time();
            if now - last_theme_poll >= 1.5 {
                last_theme_poll = now;
                dark = read_wisp_dark_theme();
            }

            // Drain completed background worker events without blocking the UI thread.
            let mut got_event = false;
            while let Some(ev) = worker.try_recv() {
                got_event = true;
                let follow_up = app.apply_event(ev, now);
                dispatch_action(&worker, follow_up);
            }

            if let Some(k) = f.input().key
                && k.pressed
                && matches!(k.key, bhoo::Key::Escape)
                && app.back(now)
            {
                return FrameAction::Redraw;
            }

            let act = app.show(f, f.available(), dark);
            let acted = !matches!(act, UpdaterAction::None);
            dispatch_action(&worker, act);

            // Poll periodically only while an async worker task is active or initial probe is pending.
            if app.is_busy() || !app.system.loaded {
                f.wake_at(now + 0.08);
            }

            if got_event || acted {
                FrameAction::Redraw
            } else {
                FrameAction::Wait
            }
        },
    )
}
