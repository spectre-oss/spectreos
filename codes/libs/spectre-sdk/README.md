# `spectre-sdk` (`spectre_sdk`)

Zero-dependency core OS services library for SpectreOS apps and shell components (`codes/libs/spectre-sdk/`).

## Modules

- **`xdg`**: XDG Base Directory paths (`config_home`, `data_home`, `cache_home`, `state_home`, `runtime_dir`, `data_dirs`, `wisp_config_dir`).
- **`desktop`**: Freedesktop Desktop Entry v1.5 parser (`parse_desktop_entry`) and installed-app discovery (`discover_applications`).
- **`notifications`**: Freedesktop `org.freedesktop.Notifications` v1.3 notification builder and sender (`Notification`, `Urgency`, `send`).
- **`osk`**: SpectreOS On-Screen Keyboard (`org.spectreos.OSK0`) D-Bus visibility and layout client (`set_visible`, `set_layout`, `OskLayout`).
- **`theme`**: Live `~/.config/wisp/settings.conf` reader/writer (`SystemPreferences`, `ThemeMode`, `COLOR_STYLES`) with atomic `.conf.tmp` saves and full Wisp/Settings Material You & style preference compatibility (`accent_idx`, `accent_rgb`, `wallpaper_color_slot`, `color_style`, `themed_icons`, `grid_idx`, `lock_shortcuts`, `icon_style`, `icon_shape`, `font_style`, `anim_scale_idx`, `anim_scale()`).
- **`wallpaper`**: Android 13-inspired SpectreOS Wallpaper Service (`org.spectreos.Wallpaper1`), Live Wallpaper Engine (`org.spectreos.WallpaperEngine1`), and Freedesktop Wallpaper Portal (`org.freedesktop.portal.Wallpaper`) integration:
  - `WallpaperClient` for querying and applying static, preset, and live wallpapers, parallax offsets, zoom-out, live color reporting, and portal URI notifications.
  - `WallpaperState`, `WallpaperTarget`, `CropHint`, `WallpaperDestination`, and `WallpaperColorsInfo` with lossless `$XDG_RUNTIME_DIR/wisp/wallpaper-state.conf` serialization and legacy `$XDG_DATA_HOME/wisp/wallpapers/active` compatibility.
  - `LiveWallpaperInfo`, `discover_live_wallpapers()`, and `parse_live_wallpaper_desktop()` for `$XDG_DATA_HOME`/`$XDG_DATA_DIRS/spectreos/wallpapers/live/*.desktop` plugins.
  - `EngineRuntimeState` for `$XDG_RUNTIME_DIR/wisp/wallpaper-engine.conf` live engine synchronization.
