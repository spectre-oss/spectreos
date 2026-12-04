//! Standalone SpectreOS Android 13 Wallpaper & Style Wayland application (`spectre-wallpaper`).
//!
//! Launches natively via `bhoo_wayland::run_window` with `app_id = "org.spectreos.Wallpaper"`,
//! runs all D-Bus calls, photo decoding, Monet extraction, and `settings.conf` persistence on a
//! background worker thread, and keeps the UI loop responsive at 60 Hz.

use bhoo_wayland::{FrameAction, WindowConfig, run_window};
use spectre_wallpaper::worker::{WallpaperWorker, WorkerCommand};
use spectre_wallpaper::{DestinationChoice, WallpaperAction, WallpaperApp};

fn dispatch_action(worker: &WallpaperWorker, action: WallpaperAction) {
    match action {
        WallpaperAction::None => {}
        WallpaperAction::LoadPhoto { request_id, path } => {
            worker.send(WorkerCommand::LoadPhoto { request_id, path });
        }
        WallpaperAction::ApplyPreset {
            request_id,
            index,
            destination,
        } => {
            worker.send(WorkerCommand::ApplyPreset {
                request_id,
                index,
                destination,
            });
        }
        WallpaperAction::ApplyPhoto {
            request_id,
            path,
            destination,
            crop,
            parallax,
        } => {
            worker.send(WorkerCommand::ApplyPhoto {
                request_id,
                path,
                destination,
                crop,
                parallax,
            });
        }
        WallpaperAction::ApplyLive {
            request_id,
            id,
            destination,
        } => {
            worker.send(WorkerCommand::ApplyLive {
                request_id,
                id,
                destination,
            });
        }
        WallpaperAction::SavePrefs(prefs) => {
            worker.send(WorkerCommand::SavePrefs(prefs));
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut cli_preview: Option<String> = None;
    let mut cli_destination: Option<DestinationChoice> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                println!(
                    "spectre-wallpaper [--preview <image-path>] [--destination home|lock|both]"
                );
                return Ok(());
            }
            "--preview" => {
                let path = args
                    .next()
                    .ok_or("--preview requires a path to an image file")?;
                cli_preview = Some(path);
            }
            "--destination" => {
                let val = args
                    .next()
                    .ok_or("--destination requires one of: home, lock, both")?;
                cli_destination = Some(
                    DestinationChoice::parse(&val)
                        .ok_or_else(|| format!("Invalid destination '{val}' (expected home|lock|both)"))?,
                );
            }
            other => return Err(format!("Unexpected argument '{other}'").into()),
        }
    }

    let worker = WallpaperWorker::spawn();
    let mut app = WallpaperApp::new();
    if let Some(path) = cli_preview {
        let act = app.open_cli_preview(path, cli_destination, 0.0);
        dispatch_action(&worker, act);
    }

    let mut last_external_poll = -10.0_f64;

    run_window(
        WindowConfig {
            title: "Wallpaper & style".into(),
            app_id: "org.spectreos.Wallpaper".into(),
            size: [400, 780],
            padding: 0.0,
            gap: 0.0,
            ..WindowConfig::default()
        },
        move |f| {
            let now = f.time();

            // Drain completed background worker events without blocking the UI thread.
            let mut got_event = false;
            while let Some(ev) = worker.try_recv() {
                got_event = true;
                app.apply_event(ev, now);
            }

            // Periodically check settings.conf & wallpaper-state.conf mtime (~500ms) while open.
            if now - last_external_poll >= 0.50 {
                last_external_poll = now;
                worker.send(WorkerCommand::PollExternal);
            }

            // Handle Escape / hardware back navigation cleanly.
            if let Some(k) = f.input().key
                && k.pressed
                && matches!(k.key, bhoo::Key::Escape)
                && app.back(now)
            {
                return FrameAction::Redraw;
            }

            let act = app.show(f, f.available());
            let acted = !matches!(act, WallpaperAction::None);
            dispatch_action(&worker, act);

            if app.is_busy() || !app.loaded_from_system {
                f.wake_at(now + 0.06);
            } else {
                f.wake_at(now + 0.55);
            }

            if got_event || acted {
                FrameAction::Redraw
            } else {
                FrameAction::Wait
            }
        },
    )
    .map_err(|e| e.into())
}
