//! Debug-only WASM interactive simulator for `cargo test-web` (`tools/bhoo-web-debug`).
//!
//! Never compiled into native Linux or ARM64 phone builds (`#[cfg(target_arch = "wasm32")]`).

use crate::model::{
    ChannelId, ChannelManifest, CheckOutcome, DEFAULT_CACHE_URL, GenerationInfo, SystemProbe,
    WorkerEvent,
};

#[derive(Clone, Debug)]
enum PendingTask {
    Check {
        request_id: u64,
        channel: ChannelId,
        ready_at: f64,
    },
    Install {
        request_id: u64,
        manifest: ChannelManifest,
        started_at: f64,
        last_step: u8,
    },
    Rollback {
        request_id: u64,
        generation: u32,
        ready_at: f64,
    },
    Gc {
        request_id: u64,
        keep: Option<usize>,
        ready_at: f64,
    },
}

#[derive(Default)]
pub struct WasmDemoBackend {
    task: Option<PendingTask>,
}

impl WasmDemoBackend {
    pub fn initial_probe() -> SystemProbe {
        SystemProbe {
            loaded: true,
            device_name: "Google Pixel 4a (sunfish)".into(),
            os_version: "SpectreOS 0.2.2 (NixOS 26.05)".into(),
            kernel_release: "7.1.0-rc3-sm7150".into(),
            arch: "aarch64-linux".into(),
            current_toplevel:
                "/nix/store/11111111111111111111111111111111-nixos-system-spectre-p4a-0.2.2".into(),
            current_generation: Some(14),
            generations: vec![
                GenerationInfo {
                    number: 14,
                    date_label: "2026-11-24".into(),
                    label: "SpectreOS 0.2.2 · Wisp shade polish".into(),
                    store_path:
                        "/nix/store/11111111111111111111111111111111-nixos-system-spectre-p4a-0.2.2"
                            .into(),
                    current: true,
                    next_boot: false,
                },
                GenerationInfo {
                    number: 13,
                    date_label: "2026-11-20".into(),
                    label: "SpectreOS 0.2.1 · libbhoo 0.2.0".into(),
                    store_path:
                        "/nix/store/22222222222222222222222222222222-nixos-system-spectre-p4a-0.2.1"
                            .into(),
                    current: false,
                    next_boot: false,
                },
                GenerationInfo {
                    number: 12,
                    date_label: "2026-11-12".into(),
                    label: "SpectreOS 0.2.0 · Initial R2 cache".into(),
                    store_path:
                        "/nix/store/33333333333333333333333333333333-nixos-system-spectre-p4a-0.2.0"
                            .into(),
                    current: false,
                    next_boot: false,
                },
            ],
            apps: crate::model::demo_app_versions(),
            is_nixos: true,
        }
    }

    pub fn start_check(&mut self, request_id: u64, channel: ChannelId, now: f64) {
        self.task = Some(PendingTask::Check {
            request_id,
            channel,
            ready_at: now + 0.35,
        });
    }

    pub fn start_install(&mut self, request_id: u64, manifest: ChannelManifest, now: f64) {
        self.task = Some(PendingTask::Install {
            request_id,
            manifest,
            started_at: now,
            last_step: 0,
        });
    }

    pub fn cancel(&mut self) {
        self.task = None;
    }

    pub fn start_rollback(&mut self, request_id: u64, generation: u32, now: f64) {
        self.task = Some(PendingTask::Rollback {
            request_id,
            generation,
            ready_at: now + 0.25,
        });
    }

    pub fn start_gc(&mut self, request_id: u64, keep: Option<usize>, now: f64) {
        self.task = Some(PendingTask::Gc {
            request_id,
            keep,
            ready_at: now + 0.25,
        });
    }

    pub fn has_pending(&self) -> bool {
        self.task.is_some()
    }

    pub fn poll(&mut self, now: f64) -> Vec<WorkerEvent> {
        let mut events = Vec::new();
        let Some(task) = self.task.clone() else {
            return events;
        };
        match task {
            PendingTask::Check {
                request_id,
                channel,
                ready_at,
            } => {
                if now >= ready_at {
                    self.task = None;
                    let outcome = match channel {
                        ChannelId::P4aStable => CheckOutcome::UpdateAvailable {
                            manifest: ChannelManifest {
                                channel: "p4a-stable".into(),
                                app: "spectre-p4a".into(),
                                version: "0.2.3".into(),
                                arch: "aarch64-linux".into(),
                                toplevel: "/nix/store/99999999999999999999999999999999-nixos-system-spectre-p4a-0.2.3".into(),
                                root_store_hash: "99999999999999999999999999999999".into(),
                                cache_url: DEFAULT_CACHE_URL.into(),
                                updated_at: 1_795_641_200,
                                updated_at_iso: "2026-11-25T21:15:00Z".into(),
                            },
                            checked_at: "Just now".into(),
                            delta_hint: "18.4 MB signed Nix delta (4 new layers)".into(),
                        },
                        ChannelId::P4aNightly => CheckOutcome::UpdateAvailable {
                            manifest: ChannelManifest {
                                channel: "p4a-nightly".into(),
                                app: "spectre-p4a".into(),
                                version: "0.2.4-nightly.20261125".into(),
                                arch: "aarch64-linux".into(),
                                toplevel: "/nix/store/88888888888888888888888888888888-nixos-system-spectre-p4a-nightly".into(),
                                root_store_hash: "88888888888888888888888888888888".into(),
                                cache_url: DEFAULT_CACHE_URL.into(),
                                updated_at: 1_795_641_800,
                                updated_at_iso: "2026-11-25T22:00:00Z".into(),
                            },
                            checked_at: "Just now".into(),
                            delta_hint: "6.2 MB signed Nix delta (2 new layers)".into(),
                        },
                        ChannelId::F1Stable => CheckOutcome::UpToDate {
                            checked_at: "Just now".into(),
                            note: Some("All signed closures match f1-stable".into()),
                        },
                        ChannelId::F1Nightly => CheckOutcome::UpdateAvailable {
                            manifest: ChannelManifest {
                                channel: "f1-nightly".into(),
                                app: "spectre-f1".into(),
                                version: "0.2.4-f1.20261125".into(),
                                arch: "aarch64-linux".into(),
                                toplevel: "/nix/store/77777777777777777777777777777777-nixos-system-spectre-f1-nightly".into(),
                                root_store_hash: "77777777777777777777777777777777".into(),
                                cache_url: DEFAULT_CACHE_URL.into(),
                                updated_at: 1_795_641_800,
                                updated_at_iso: "2026-11-25T22:00:00Z".into(),
                            },
                            checked_at: "Just now".into(),
                            delta_hint: "11.8 MB signed Nix delta (3 new layers)".into(),
                        },
                    };
                    events.push(WorkerEvent::CheckFinished {
                        request_id,
                        outcome,
                    });
                }
            }
            PendingTask::Install {
                request_id,
                manifest,
                started_at,
                last_step,
            } => {
                let elapsed = (now - started_at).max(0.0);
                if elapsed >= 1.5 {
                    self.task = None;
                    events.push(WorkerEvent::InstallFinished {
                        request_id,
                        result: Ok((manifest.version, manifest.toplevel)),
                    });
                } else if elapsed >= 1.1 && last_step < 3 {
                    self.task = Some(PendingTask::Install {
                        request_id,
                        manifest: manifest.clone(),
                        started_at,
                        last_step: 3,
                    });
                    events.push(WorkerEvent::ApplyingPhase {
                        request_id,
                        target_version: manifest.version,
                        detail: "2/3 · Activating NixOS boot profile…".into(),
                    });
                } else {
                    let frac = (elapsed / 1.1).clamp(0.05, 0.96) as f32;
                    let stage = if frac < 0.55 {
                        "1/3 · Downloading signed delta layers"
                    } else {
                        "1/3 · Verifying Ed25519 signatures"
                    };
                    let detail = if frac < 0.35 {
                        "copying wisp-0.2.3.nar.zst (cache.spectre.foo)"
                    } else if frac < 0.70 {
                        "copying spectre-keyboard-0.2.3.nar.zst"
                    } else {
                        "verifying cache.spectre.foo-1 Ed25519 sig"
                    };
                    events.push(WorkerEvent::DownloadProgress {
                        request_id,
                        target_version: manifest.version,
                        progress: frac,
                        stage_label: stage.into(),
                        detail: detail.into(),
                    });
                }
            }
            PendingTask::Rollback {
                request_id,
                generation,
                ready_at,
            } => {
                if now >= ready_at {
                    self.task = None;
                    events.push(WorkerEvent::RollbackFinished {
                        request_id,
                        generation,
                        result: Ok(()),
                    });
                }
            }
            PendingTask::Gc {
                request_id,
                keep,
                ready_at,
            } => {
                if now >= ready_at {
                    self.task = None;
                    let msg = match keep {
                        Some(n) => format!("Kept last {n} generations · freed 312 MB (demo)"),
                        None => "Cleaned orphaned store paths · freed 128 MB (demo)".into(),
                    };
                    events.push(WorkerEvent::GcFinished {
                        request_id,
                        result: Ok(msg),
                    });
                }
            }
        }
        events
    }
}
