//! Background worker thread for `spectre-wallpaper` (`--features wayland`).
//!
//! Handles all blocking I/O off the UI thread:
//! - Initial `WallpaperClient::get_state()`, `SystemPreferences::load()`, and `discover_live_wallpapers()`
//! - Bounded async image decoding (up to `2560px`) + `bhoo::monet::WallpaperColors` extraction
//! - Applying preset, static photo, and live wallpapers via `org.spectreos.Wallpaper1`
//! - Atomic `SystemPreferences::save()` preserving unrelated Wisp/Settings keys
//! - Lightweight mtime polling of `settings.conf` and `wallpaper-state.conf`

use crate::catalog::{merge_live_wallpapers, rasterize_preset_rgba, wallpaper_item};
use crate::model::{
    ActiveTargetSnapshot, CropSpec, DestinationChoice, LivePresetKind, LiveWallpaperEntry,
    StylePrefs, WorkerEvent,
};
use bhoo::monet::WallpaperColors;
use bhoo::{Color, Image};
use image::{DynamicImage, ImageReader, Limits, imageops::FilterType};
use spectre_sdk::{
    CropHint, LiveWallpaperInfo, SystemPreferences, WallpaperClient, WallpaperState,
    WallpaperTarget, discover_live_wallpapers, xdg,
};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::SystemTime;

const MAX_DECODE_EDGE: u32 = 2560;

/// Commands dispatched from the UI thread to the background worker.
#[derive(Debug)]
pub enum WorkerCommand {
    InitialLoad,
    LoadPhoto {
        request_id: u64,
        path: String,
    },
    ApplyPreset {
        request_id: u64,
        index: usize,
        destination: DestinationChoice,
    },
    ApplyPhoto {
        request_id: u64,
        path: String,
        destination: DestinationChoice,
        crop: CropSpec,
        parallax: bool,
    },
    ApplyLive {
        request_id: u64,
        id: String,
        destination: DestinationChoice,
    },
    SavePrefs(StylePrefs),
    PollExternal,
}

/// Handle to the background worker thread owned by `main.rs`.
pub struct WallpaperWorker {
    tx: Sender<WorkerCommand>,
    rx: Receiver<WorkerEvent>,
}

impl WallpaperWorker {
    /// Spawn the background worker thread and enqueue the initial non-blocking system load.
    pub fn spawn() -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCommand>();
        let (ev_tx, ev_rx) = mpsc::channel::<WorkerEvent>();

        thread::Builder::new()
            .name("spectre-wallpaper-worker".into())
            .spawn(move || worker_loop(cmd_rx, ev_tx))
            .expect("spawn spectre-wallpaper worker thread");

        let _ = cmd_tx.send(WorkerCommand::InitialLoad);
        Self {
            tx: cmd_tx,
            rx: ev_rx,
        }
    }

    pub fn send(&self, cmd: WorkerCommand) {
        let _ = self.tx.send(cmd);
    }

    pub fn try_recv(&self) -> Option<WorkerEvent> {
        self.rx.try_recv().ok()
    }
}

fn file_mtime(path: Option<&Path>) -> Option<SystemTime> {
    fs::metadata(path?).ok()?.modified().ok()
}

fn convert_live_info(info: LiveWallpaperInfo) -> LiveWallpaperEntry {
    let preset_kind = if info.id.contains("aurora") {
        LivePresetKind::Aurora
    } else if info.id.contains("ripples") {
        LivePresetKind::Ripples
    } else {
        LivePresetKind::External
    };
    LiveWallpaperEntry {
        id: info.id,
        name: info.name,
        description: info.description,
        author: if info.author.is_empty() {
            "Third-party".into()
        } else {
            info.author
        },
        preset_kind,
        supports_lock: info.supports_lock,
        supports_ambient: info.supports_ambient,
        external_exec: Some(info.exec),
    }
}

/// Decode a local image file into a bounded RGBA8 `bhoo::Image` (<= 2560px) and extract
/// AOSP 13 Monet `WallpaperColors`.
pub fn decode_image_bounded(path: &Path, max_edge: u32) -> io::Result<(Image, WallpaperColors)> {
    let mut reader = ImageReader::open(path)?.with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(12000);
    limits.max_image_height = Some(12000);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);

    let decoded = reader.decode().map_err(io::Error::other)?;
    let max_edge = max_edge.clamp(64, Image::MAX_DIMENSION);
    let rgba_img = if decoded.width().max(decoded.height()) > max_edge {
        decoded
            .resize(max_edge, max_edge, FilterType::Triangle)
            .into_rgba8()
    } else {
        decoded.into_rgba8()
    };

    let (w, h) = (rgba_img.width(), rgba_img.height());
    let raw = rgba_img.into_raw();
    let colors = WallpaperColors::from_rgba(w, h, &raw);
    let img = Image::rgba(w, h, raw)
        .ok_or_else(|| io::Error::other("Decoded image exceeded bhoo RGBA limits"))?;
    Ok((img, colors))
}

fn target_to_snapshot(target: &WallpaperTarget) -> ActiveTargetSnapshot {
    match target {
        WallpaperTarget::Preset(idx) => ActiveTargetSnapshot::Preset(*idx),
        WallpaperTarget::Live { id } => ActiveTargetSnapshot::Live { id: id.clone() },
        WallpaperTarget::Original => ActiveTargetSnapshot::Original,
        WallpaperTarget::Static {
            path,
            crop,
            parallax,
        } => {
            let p = Path::new(path);
            let name = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(path)
                .to_string();
            let decoded = decode_image_bounded(p, MAX_DECODE_EDGE).ok();
            let (image, colors) = match decoded {
                Some((img, cols)) => (Some(img), Some(cols)),
                None => (None, None),
            };
            ActiveTargetSnapshot::Static {
                path: path.clone(),
                name,
                image,
                colors,
                crop: CropSpec::from_sdk(*crop),
                parallax: *parallax,
            }
        }
    }
}

fn seeds_from_info(info: &spectre_sdk::WallpaperColorsInfo) -> Vec<Color> {
    if !info.seeds.is_empty() {
        return info
            .seeds
            .iter()
            .map(|&[r, g, b]| Color(r, g, b, 255))
            .collect();
    }
    let mut out = vec![Color(info.primary[0], info.primary[1], info.primary[2], 255)];
    if let Some([r, g, b]) = info.secondary {
        out.push(Color(r, g, b, 255));
    }
    if let Some([r, g, b]) = info.tertiary {
        out.push(Color(r, g, b, 255));
    }
    out
}

fn export_curated_preset_png(index: usize) -> io::Result<PathBuf> {
    let dir = xdg::data_home()
        .map(|d| d.join("wisp").join("wallpapers"))
        .unwrap_or_else(|| std::env::temp_dir().join("spectre-wallpapers"));
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("curated-{index}.png"));
    let (w, h) = (1080u32, 2400u32);
    let raw = rasterize_preset_rgba(index, w, h);
    let rgba = image::RgbaImage::from_raw(w, h, raw)
        .ok_or_else(|| io::Error::other("Failed to assemble curated preset RGBA buffer"))?;
    let tmp = dir.join(format!(".curated-{index}.png.tmp"));
    DynamicImage::ImageRgba8(rgba)
        .save_with_format(&tmp, image::ImageFormat::Png)
        .map_err(io::Error::other)?;
    fs::rename(&tmp, &path)?;
    Ok(path)
}

fn fallback_save_runtime_target(target: WallpaperTarget, dest: DestinationChoice) -> io::Result<()> {
    let mut state = WallpaperState::load_runtime().unwrap_or_default();
    state.revision = state.revision.saturating_add(1);
    match dest {
        DestinationChoice::Home => state.home = target,
        DestinationChoice::Lock => state.lock = target,
        DestinationChoice::Both => {
            state.home = target.clone();
            state.lock = target;
        }
    }
    state.save_runtime()
}

fn worker_loop(rx: Receiver<WorkerCommand>, tx: Sender<WorkerEvent>) {
    let settings_path = SystemPreferences::default_path();
    let state_path = WallpaperState::runtime_state_path();
    let mut last_settings_mtime = file_mtime(settings_path.as_deref());
    let mut last_state_mtime = file_mtime(state_path.as_deref());

    while let Ok(cmd) = rx.recv() {
        match cmd {
            WorkerCommand::InitialLoad => {
                let state = WallpaperClient::get_state();
                let sys_prefs = SystemPreferences::load();
                let prefs = StylePrefs::from_system_prefs(&sys_prefs);
                let discovered: Vec<LiveWallpaperEntry> = discover_live_wallpapers()
                    .into_iter()
                    .map(convert_live_info)
                    .collect();
                let live_wallpapers = merge_live_wallpapers(discovered);

                let home = target_to_snapshot(&state.home);
                let lock = target_to_snapshot(&state.lock);
                let home_seeds = seeds_from_info(&state.home_colors);
                let lock_seeds = seeds_from_info(&state.lock_colors);
                let dims = if state.dimensions[0] > 0 && state.dimensions[1] > 0 {
                    state.dimensions
                } else {
                    [1080, 2400]
                };

                last_settings_mtime = file_mtime(settings_path.as_deref());
                last_state_mtime = file_mtime(state_path.as_deref());

                let _ = tx.send(WorkerEvent::InitialStateLoaded {
                    home,
                    lock,
                    home_seeds,
                    lock_seeds,
                    prefs,
                    live_wallpapers,
                    dimensions: dims,
                });
            }
            WorkerCommand::LoadPhoto { request_id, path } => {
                let p = Path::new(&path);
                let name = p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&path)
                    .to_string();
                match decode_image_bounded(p, MAX_DECODE_EDGE) {
                    Ok((image, colors)) => {
                        let _ = tx.send(WorkerEvent::PhotoLoaded {
                            request_id,
                            path,
                            name,
                            image,
                            colors,
                        });
                    }
                    Err(err) => {
                        let _ = tx.send(WorkerEvent::PhotoLoadFailed {
                            request_id,
                            path,
                            error: err.to_string(),
                        });
                    }
                }
            }
            WorkerCommand::ApplyPreset {
                request_id,
                index,
                destination,
            } => {
                let sdk_dest = destination.to_sdk();
                let res = if index < 8 {
                    WallpaperClient::set_preset_wallpaper(index, sdk_dest).or_else(|_| {
                        fallback_save_runtime_target(WallpaperTarget::Preset(index), destination)
                    })
                } else {
                    match export_curated_preset_png(index) {
                        Ok(png_path) => WallpaperClient::set_static_wallpaper(
                            &png_path,
                            sdk_dest,
                            CropHint::FULL,
                            false,
                        )
                        .or_else(|_| {
                            fallback_save_runtime_target(
                                WallpaperTarget::Static {
                                    path: png_path.to_string_lossy().into_owned(),
                                    crop: CropHint::FULL,
                                    parallax: false,
                                },
                                destination,
                            )
                        }),
                        Err(_) => WallpaperClient::set_preset_wallpaper(index % 8, sdk_dest),
                    }
                };

                last_state_mtime = file_mtime(state_path.as_deref());
                match res {
                    Ok(()) => {
                        let title = wallpaper_item(index).title;
                        let _ = tx.send(WorkerEvent::ApplySucceeded {
                            request_id,
                            destination,
                            summary: format!("{title} set on {}", destination.label()),
                        });
                    }
                    Err(err) => {
                        let _ = tx.send(WorkerEvent::ApplyFailed {
                            request_id,
                            error: err.to_string(),
                        });
                    }
                }
            }
            WorkerCommand::ApplyPhoto {
                request_id,
                path,
                destination,
                crop,
                parallax,
            } => {
                let sdk_dest = destination.to_sdk();
                let sdk_crop = crop.to_sdk();
                let res = WallpaperClient::set_static_wallpaper(
                    Path::new(&path),
                    sdk_dest,
                    sdk_crop,
                    parallax,
                )
                .or_else(|_| {
                    fallback_save_runtime_target(
                        WallpaperTarget::Static {
                            path: path.clone(),
                            crop: sdk_crop,
                            parallax,
                        },
                        destination,
                    )
                });

                last_state_mtime = file_mtime(state_path.as_deref());
                match res {
                    Ok(()) => {
                        let _ = tx.send(WorkerEvent::ApplySucceeded {
                            request_id,
                            destination,
                            summary: format!("Wallpaper set on {}", destination.label()),
                        });
                    }
                    Err(err) => {
                        let _ = tx.send(WorkerEvent::ApplyFailed {
                            request_id,
                            error: err.to_string(),
                        });
                    }
                }
            }
            WorkerCommand::ApplyLive {
                request_id,
                id,
                destination,
            } => {
                let sdk_dest = destination.to_sdk();
                let res = WallpaperClient::set_live_wallpaper(&id, sdk_dest).or_else(|_| {
                    fallback_save_runtime_target(
                        WallpaperTarget::Live { id: id.clone() },
                        destination,
                    )
                });
                last_state_mtime = file_mtime(state_path.as_deref());
                match res {
                    Ok(()) => {
                        let _ = tx.send(WorkerEvent::ApplySucceeded {
                            request_id,
                            destination,
                            summary: format!("Live wallpaper set on {}", destination.label()),
                        });
                    }
                    Err(err) => {
                        let _ = tx.send(WorkerEvent::ApplyFailed {
                            request_id,
                            error: err.to_string(),
                        });
                    }
                }
            }
            WorkerCommand::SavePrefs(prefs) => {
                // Reload latest file first so unrelated Wisp/Settings keys in `extra` are preserved!
                let mut sys = SystemPreferences::load();
                prefs.apply_to_system_prefs(&mut sys);
                let _ = sys.save();
                last_settings_mtime = file_mtime(settings_path.as_deref());
            }
            WorkerCommand::PollExternal => {
                let cur_settings_mtime = file_mtime(settings_path.as_deref());
                if cur_settings_mtime != last_settings_mtime {
                    last_settings_mtime = cur_settings_mtime;
                    let prefs = StylePrefs::from_system_prefs(&SystemPreferences::load());
                    let _ = tx.send(WorkerEvent::PrefsExternalUpdated(prefs));
                }
                let cur_state_mtime = file_mtime(state_path.as_deref());
                if cur_state_mtime != last_state_mtime {
                    last_state_mtime = cur_state_mtime;
                    if let Some(state) = WallpaperState::load_runtime() {
                        let _ = tx.send(WorkerEvent::StateExternalUpdated {
                            home: target_to_snapshot(&state.home),
                            lock: target_to_snapshot(&state.lock),
                            home_seeds: seeds_from_info(&state.home_colors),
                            lock_seeds: seeds_from_info(&state.lock_colors),
                        });
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_image_bounded_resizes_and_extracts_monet_seeds() {
        let dir = std::env::temp_dir().join(format!(
            "spectre-wallpaper-worker-test-{}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sample.png");
        let mut img = image::RgbaImage::new(400, 300);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = if x < 200 && y < 150 {
                image::Rgba([220, 50, 50, 255])
            } else if x >= 200 && y < 150 {
                image::Rgba([40, 180, 75, 255])
            } else {
                image::Rgba([45, 95, 235, 255])
            };
        }
        img.save(&path).unwrap();

        let (decoded, colors) = decode_image_bounded(&path, 200).unwrap();
        assert_eq!(decoded.width(), 200);
        assert_eq!(decoded.height(), 150);
        assert!(colors.seeds.len() >= 3);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn live_desktop_entries_parse_with_spectre_sdk() {
        let aurora_txt = include_str!("../assets/live/org.spectreos.live.aurora.desktop");
        let ripples_txt = include_str!("../assets/live/org.spectreos.live.ripples.desktop");
        let aurora = spectre_sdk::parse_live_wallpaper_desktop(
            "org.spectreos.live.aurora",
            "/usr/share/spectreos/wallpapers/live/org.spectreos.live.aurora.desktop",
            aurora_txt,
        )
        .expect("aurora live descriptor must parse");
        let ripples = spectre_sdk::parse_live_wallpaper_desktop(
            "org.spectreos.live.ripples",
            "/usr/share/spectreos/wallpapers/live/org.spectreos.live.ripples.desktop",
            ripples_txt,
        )
        .expect("ripples live descriptor must parse");
        assert_eq!(aurora.name, "Material Aurora");
        assert!(aurora.supports_lock && aurora.supports_ambient);
        assert_eq!(
            aurora.exec_argv(),
            vec!["spectre-live-wallpaper", "--preset", "aurora"]
        );
        assert_eq!(ripples.name, "Monet Ripples");
        assert!(ripples.supports_lock && ripples.supports_ambient);
        assert_eq!(
            ripples.exec_argv(),
            vec!["spectre-live-wallpaper", "--preset", "ripples"]
        );
    }
}
