//! Core SpectreOS OS services SDK.
//!
//! Zero-dependency foundation crate under `codes/libs/spectre-sdk/` providing
//! shared Freedesktop and SpectreOS integrations for native apps and shell services:
//! - [`xdg`]: XDG Base Directory paths (`config_home`, `data_home`, `wisp_config_dir`, ...)
//! - [`desktop`]: Freedesktop Desktop Entry v1.5 parser and app discovery
//! - [`notifications`]: `org.freedesktop.Notifications` v1.3 helper
//! - [`osk`]: `org.spectreos.OSK0` on-screen keyboard D-Bus client
//! - [`theme`]: Shared `~/.config/wisp/settings.conf` Material You & style preferences
//! - [`wallpaper`]: SpectreOS Wallpaper Service (`org.spectreos.Wallpaper1`), Live Wallpaper
//!   Engine (`org.spectreos.WallpaperEngine1`), and Freedesktop Portal (`org.freedesktop.portal.Wallpaper`)

pub mod desktop;
pub mod notifications;
pub mod osk;
pub mod theme;
pub mod wallpaper;
pub mod xdg;

pub use desktop::{DesktopEntry, discover_applications, parse_desktop_entry};
pub use notifications::{Notification, Urgency};
pub use osk::OskLayout;
pub use theme::{COLOR_STYLES, SystemPreferences, ThemeMode};
pub use wallpaper::{
    CropHint, EngineRuntimeState, LiveWallpaperInfo, WallpaperClient, WallpaperColorsInfo,
    WallpaperDestination, WallpaperState, WallpaperTarget, discover_live_wallpapers,
    parse_live_wallpaper_desktop,
};
