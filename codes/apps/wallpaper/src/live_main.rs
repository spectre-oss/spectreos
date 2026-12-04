//! Bundled SpectreOS Live Wallpaper Engine (`spectre-live-wallpaper`).
//!
//! Runs as a native Wayland `zwlr_layer_shell_v1` `Layer::Background` surface via
//! `bhoo_wayland::run_layer`, paced by Wisp's VSync `wl_surface.frame` callbacks.
//! Monitors `$XDG_RUNTIME_DIR/wisp/wallpaper-engine.conf` (`EngineRuntimeState`) by checking
//! file mtime at ~32ms intervals (zero allocation when unchanged), eases parallax & zoom-out,
//! triggers tap ripples on `tap_seq` increments, and pauses rendering (`FrameAction::Wait`)
//! whenever `visible == false`.

use bhoo::Color;
use bhoo_wayland::{
    Anchor, FrameAction, KeyboardInteractivity, Layer, LayerConfig, Margins, run_layer,
};
use spectre_sdk::EngineRuntimeState;
use spectre_wallpaper::{LiveArtState, paint_live_wallpaper};
use std::fs;
use std::path::Path;
use std::time::SystemTime;

fn file_mtime(path: Option<&Path>) -> Option<SystemTime> {
    fs::metadata(path?).ok()?.modified().ok()
}

fn normalize_preset(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.contains("ripples") {
        "org.spectreos.live.ripples".into()
    } else {
        "org.spectreos.live.aurora".into()
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut preset = std::env::var("SPECTRE_WALLPAPER_ID")
        .ok()
        .map(|v| normalize_preset(&v))
        .unwrap_or_else(|| "org.spectreos.live.aurora".into());

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                println!("spectre-live-wallpaper [--preset aurora|ripples]");
                return Ok(());
            }
            "--preset" => {
                let val = args
                    .next()
                    .ok_or("--preset requires a preset name (aurora or ripples)")?;
                preset = normalize_preset(&val);
            }
            other => return Err(format!("Unexpected argument '{other}'").into()),
        }
    }

    let engine_path = EngineRuntimeState::runtime_state_path();
    let mut last_mtime = file_mtime(engine_path.as_deref());
    let mut last_poll_time = -1.0_f64;
    let mut runtime = EngineRuntimeState::load_runtime();
    let mut art = LiveArtState::default();
    art.apply_runtime(
        runtime.x_offset,
        runtime.zoom_out,
        runtime.tap_seq,
        runtime.tap_pos,
        0.0,
    );

    run_layer(
        LayerConfig {
            namespace: "org.spectreos.wallpaper.live".into(),
            layer: Layer::Background,
            anchor: Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
            size: [0, 0],
            exclusive_zone: -1,
            margins: Margins::default(),
            keyboard_interactivity: KeyboardInteractivity::None,
            padding: 0.0,
            gap: 0.0,
            ..LayerConfig::default()
        },
        move |f| {
            let now = f.time();

            // Zero-allocation mtime check every ~32ms; only parse file when modified.
            if now - last_poll_time >= 0.032 {
                last_poll_time = now;
                let cur_mtime = file_mtime(engine_path.as_deref());
                if cur_mtime != last_mtime {
                    last_mtime = cur_mtime;
                    runtime = EngineRuntimeState::load_runtime();
                    art.apply_runtime(
                        runtime.x_offset,
                        runtime.zoom_out,
                        runtime.tap_seq,
                        runtime.tap_pos,
                        now,
                    );
                }
            }

            art.step(now, f.reduced_motion());
            let accent = Color(
                runtime.accent_rgb[0],
                runtime.accent_rgb[1],
                runtime.accent_rgb[2],
                255,
            );

            paint_live_wallpaper(
                f,
                f.available(),
                &preset,
                now,
                art.x_offset,
                art.zoom_out,
                runtime.dark_mode,
                accent,
                &art.tap_ripples,
            );

            if runtime.visible {
                FrameAction::Redraw
            } else {
                // Wake lightly while hidden so we resume smoothly the instant Wisp sets visible=true.
                f.wake_at(now + 0.25);
                FrameAction::Wait
            }
        },
    )
    .map_err(|e| e.into())
}
