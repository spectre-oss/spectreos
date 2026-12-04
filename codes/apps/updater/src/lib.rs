//! SpectreOS System Updater (`spectre-updater`, `org.spectreos.Updater`).
//!
//! Native `libbhoo` OTA updater and NixOS generation manager consuming signed delta closures
//! published to `https://cache.spectre.foo/channels/<channel>.json`.

pub mod app;
pub mod model;
pub mod theme;
#[cfg(target_arch = "wasm32")]
mod wasm_demo;
#[cfg(not(target_arch = "wasm32"))]
pub mod worker;

pub use app::UpdaterApp;
pub use model::{
    ChannelId, ChannelManifest, CheckOutcome, DEFAULT_CACHE_URL, GenerationInfo, KeepGenerations,
    SystemProbe, TRUSTED_PUBLIC_KEY, UpdatePhase, UpdaterAction, UpdaterPage, UpdaterPrefs,
    WorkerEvent, parse_channel_manifest_json,
};
pub use theme::Palette;
