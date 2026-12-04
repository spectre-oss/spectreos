//! Local fixture for reviewing the authentication UI with the real updater view.
use bhoo::window::{self, FrameAction, WindowOptions};
use spectre_updater::{
    ChannelId, ChannelManifest, UpdatePhase, UpdaterAction, UpdaterApp, WorkerEvent,
};
use std::path::Path;
use std::process::{Child, Command, Stdio};

fn fixture() -> ChannelManifest {
    ChannelManifest {
        channel: ChannelId::P4aStable.slug().into(),
        app: "spectre-p4a".into(),
        version: "0.2.3-demo".into(),
        arch: "aarch64-linux".into(),
        toplevel: "/demo/update".into(),
        root_store_hash: String::new(),
        cache_url: String::new(),
        updated_at: 0,
        updated_at_iso: String::new(),
    }
}

fn available(manifest: ChannelManifest) -> UpdatePhase {
    UpdatePhase::UpdateAvailable {
        manifest,
        checked_at: "Demo".into(),
        delta_hint: "Simulated update · no download".into(),
    }
}

struct PendingPrompt {
    child: Child,
    request_id: u64,
    manifest: ChannelManifest,
}

impl Drop for PendingPrompt {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

pub fn run(executable: &Path, mut open_prompt: bool) -> Result<(), Box<dyn std::error::Error>> {
    let mut app = UpdaterApp::default().with_channel(ChannelId::P4aStable);
    app.system.loaded = true;
    app.system.apps = spectre_updater::model::demo_app_versions();
    app.system.device_name = "SpectreOS preview".into();
    app.system.os_version = "0.2.2-demo".into();
    app.phase = available(fixture());
    let mut pending: Option<PendingPrompt> = None;

    window::run(
        WindowOptions {
            title: "System Update · Authentication preview".into(),
            app_id: Some("org.spectreos.Updater".into()),
            size: [400, 765],
            decorations: false,
            ..WindowOptions::default()
        },
        |frame| {
            let now = frame.time();
            let mut redraw = false;
            if let Some(prompt) = &mut pending {
                match prompt.child.try_wait() {
                    Ok(None) => frame.wake_at(now + 0.08),
                    result => {
                        let approved = result.as_ref().is_ok_and(|status| {
                            status.as_ref().is_some_and(|status| status.success())
                        });
                        let detail = match result {
                            Ok(Some(status)) if status.success() => "Demo update staged",
                            Ok(Some(status)) if status.code() == Some(1) => {
                                "Authentication cancelled"
                            }
                            _ => "Authentication preview failed",
                        };
                        eprintln!("{detail}");
                        let event = WorkerEvent::InstallFinished {
                            request_id: prompt.request_id,
                            result: if approved {
                                Ok((
                                    prompt.manifest.version.clone(),
                                    prompt.manifest.toplevel.clone(),
                                ))
                            } else {
                                Err(detail.into())
                            },
                        };
                        app.apply_event(event, now);
                        if !approved {
                            app.phase = available(fixture());
                            app.show_toast(detail, now);
                        }
                        pending = None;
                        redraw = true;
                    }
                }
            }

            let action = if std::mem::take(&mut open_prompt) {
                app.begin_install(fixture())
            } else {
                app.show(frame, frame.available(), true)
            };
            match action {
                UpdaterAction::InstallUpdate {
                    request_id,
                    manifest,
                    ..
                } if pending.is_none() => {
                    let mut command = Command::new(executable);
                    command
                        .arg("--demo")
                        .stdin(Stdio::null())
                        .env_remove("BHOO_INPUT_SCRIPT");
                    if let Some(script) = std::env::var_os("BHOO_POLKIT_INPUT_SCRIPT") {
                        command.env("BHOO_INPUT_SCRIPT", script);
                    }
                    let child = command.spawn();
                    match child {
                        Ok(child) => {
                            eprintln!("Opened authentication preview");
                            app.apply_event(
                                WorkerEvent::ApplyingPhase {
                                    request_id,
                                    target_version: manifest.version.clone(),
                                    detail: "Waiting for simulated administrator approval…".into(),
                                },
                                now,
                            );
                            pending = Some(PendingPrompt {
                                child,
                                request_id,
                                manifest,
                            });
                            frame.wake_at(now + 0.08);
                        }
                        Err(err) => {
                            app.apply_event(
                                WorkerEvent::InstallFinished {
                                    request_id,
                                    result: Err(format!(
                                        "Could not launch authentication preview: {err}"
                                    )),
                                },
                                now,
                            );
                        }
                    }
                    redraw = true;
                }
                UpdaterAction::CheckForUpdates { request_id, .. } => {
                    app.apply_event(
                        WorkerEvent::CheckFinished {
                            request_id,
                            outcome: spectre_updater::CheckOutcome::UpdateAvailable {
                                manifest: fixture(),
                                checked_at: "Demo".into(),
                                delta_hint: "Simulated update · no download".into(),
                            },
                        },
                        now,
                    );
                    redraw = true;
                }
                UpdaterAction::RebootNow => {
                    app.phase = available(fixture());
                    app.show_toast("Simulated restart complete", now);
                    redraw = true;
                }
                _ => {}
            }
            if redraw {
                FrameAction::Redraw
            } else {
                FrameAction::Wait
            }
        },
    )
}
