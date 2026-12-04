//! SpectreOS Android 13 Wallpaper & Style application (`spectre-wallpaper`)
//! and shared Live Wallpaper renderer (`spectre-live-wallpaper`).
//!
//! The default library target (`default = []`) is strictly WASM-safe so `bhoo-web-debug`
//! compiles cleanly to `wasm32-unknown-unknown`. Enable `--features wayland` for native
//! Linux Wayland windowing, `zwlr_layer_shell_v1` live wallpaper rendering, `spectre-sdk`
//! D-Bus/settings sync, and background image decoding.

pub mod app;
pub mod catalog;
pub mod live_art;
pub mod model;
#[cfg(feature = "wayland")]
pub mod worker;

pub use app::WallpaperApp;
pub use catalog::{
    EXTRA_SOLID_WALLPAPERS, ON_DEVICE_WALLPAPERS, SOLID_COLOR_INDICES, WallpaperItem,
    builtin_live_wallpapers, merge_live_wallpapers, paint_preset_wallpaper,
    wallpaper_colors_for_live, wallpaper_colors_for_preset, wallpaper_item,
};
pub use live_art::{LiveArtState, TAP_RIPPLE_DURATION, TapRipple, paint_live_wallpaper};
pub use model::{
    AOSP_PICKER_STYLES, ActiveTargetSnapshot, CategoryId, ColorTab, CropSpec, DestinationChoice,
    FONT_STYLES, GRIDS, ICON_SHAPES, ICON_STYLES, LivePresetKind, LiveWallpaperEntry, SHORTCUTS,
    StyleKind, StylePrefs, WallpaperAction, WallpaperPage, WallpaperSource, WorkerEvent,
    customize_font, monet_style_label, monet_style_slug, parse_monet_style, shortcut_system_icon,
};
