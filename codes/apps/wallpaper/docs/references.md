# References, Pinned Revisions, and Attribution

This document inventories every authoritative local capture, upstream AOSP / LineageOS source repository, Freedesktop specification, and platform library referenced by `spectre-wallpaper` and `spectre-live-wallpaper`.

## Captured Android 13 Visual & XML Hierarchy References

Local repository captures under `context/system-ui-flow/launcher/`:

| Screen | Screenshot | XML Hierarchy | Mapped Page |
| --- | --- | --- | --- |
| Hub (top) | [07-wallpaper-style-top.png](../../../../context/system-ui-flow/launcher/07-wallpaper-style-top.png) | [07-wallpaper-style-top.xml](../../../../context/system-ui-flow/launcher/xml/07-wallpaper-style-top.xml) | `WallpaperPage::Hub` |
| Hub (scrolled) | [08-wallpaper-style-bottom.png](../../../../context/system-ui-flow/launcher/08-wallpaper-style-bottom.png) | [08-wallpaper-style-bottom.xml](../../../../context/system-ui-flow/launcher/xml/08-wallpaper-style-bottom.xml) | `WallpaperPage::Hub` |
| App grid | [09-wallpaper-app-grid.png](../../../../context/system-ui-flow/launcher/09-wallpaper-app-grid.png) | [09-wallpaper-app-grid.xml](../../../../context/system-ui-flow/launcher/xml/09-wallpaper-app-grid.xml) | `WallpaperPage::AppGrid` |
| Change wallpaper | [10-wallpaper-change-wallpaper.png](../../../../context/system-ui-flow/launcher/10-wallpaper-change-wallpaper.png) | [10-wallpaper-change-wallpaper.xml](../../../../context/system-ui-flow/launcher/xml/10-wallpaper-change-wallpaper.xml) | `WallpaperPage::Categories` |
| On-device list | [11-wallpaper-on-device-list.png](../../../../context/system-ui-flow/launcher/11-wallpaper-on-device-list.png) | [11-wallpaper-on-device-list.xml](../../../../context/system-ui-flow/launcher/xml/11-wallpaper-on-device-list.xml) | `WallpaperPage::CategoryGrid(OnDevice)` |
| Shortcuts | [12-wallpaper-shortcuts.png](../../../../context/system-ui-flow/launcher/12-wallpaper-shortcuts.png) | [12-wallpaper-shortcuts.xml](../../../../context/system-ui-flow/launcher/xml/12-wallpaper-shortcuts.xml) | `WallpaperPage::Shortcuts` |

## Pinned Upstream Open-Source Repositories

| Repository | Upstream URL | Local Checkout | Pinned Commit SHA | License | Referenced Components |
| --- | --- | --- | --- | --- | --- |
| AOSP `WallpaperPicker2` | `https://android.googlesource.com/platform/packages/apps/WallpaperPicker2` | `context/reference-repos/aosp-wallpaper-picker2/` | `306a702c4dc75643cccdced324d54b5f2ad10155` | Apache-2.0 | `ImagePreviewFragment`, `LivePreviewFragment`, `SetWallpaperDialogFragment`, `CategoryFragment`, `IndividualPickerFragment2` |
| AOSP `ThemePicker` | `https://android.googlesource.com/platform/packages/apps/ThemePicker` | `context/reference-repos/aosp-theme-picker/` | `01c2f9e3a536c0f6a0f5ec4ba4a491e44a4e5d76` | Apache-2.0 | `ColorProvider.kt` (4-quadrant swatch preview & `[TonalSpot, Spritz, Vibrant, Expressive]` style list), `ColorSectionController`, `GridFragment` |
| AOSP `LivePicker` | `https://android.googlesource.com/platform/packages/wallpapers/LivePicker` | `context/reference-repos/aosp-live-picker/` | `b5747a5e33afa4739e79842f86519f9893b98aef` | Apache-2.0 | Live wallpaper discovery, preview surface lifecycle, interactive tap/offset forwarding |
| LineageOS `ThemePicker` | `https://github.com/LineageOS/android_packages_apps_ThemePicker` | `context/reference-repos/lineage-theme-picker/` | `b55b970ea09cfa0266e469b5026d48b6f998dcac` | Apache-2.0 | Extended icon pack, shape, font, and lock-screen shortcut customization flows |

## Freedesktop & Wayland Specifications

- **Desktop Entry Specification v1.5**: `assets/org.spectreos.Wallpaper.desktop` and live wallpaper `.desktop` descriptors under `share/spectreos/wallpapers/live/`.
- **XDG Base Directory Specification**: `~/.config/wisp/settings.conf`, `$XDG_RUNTIME_DIR/wisp/wallpaper-state.conf`, `$XDG_RUNTIME_DIR/wisp/wallpaper-engine.conf`, `$XDG_DATA_HOME/spectreos/wallpapers/live/`.
- **XDG Desktop Portal — Wallpaper (`org.freedesktop.portal.Wallpaper`)**: `SetWallpaperURI` / `SetWallpaperFile` compatibility via `spectre-sdk`.
- **Freedesktop Notifications v1.3 (`org.freedesktop.Notifications`)**: Optional confirmation notification integration via `spectre_sdk::notifications`.
- **Wayland `xdg_shell` & `zwlr_layer_shell_v1`**: Windowed app (`run_window`) and `Layer::Background` live wallpaper surface (`run_layer`) via `libbhoo-wayland`.

## SpectreOS Platform Libraries & Attribution

- **`libbhoo`** (`codes/libs/libbhoo`, GPL-3.0-only; includes Apache-2.0 adapted Monet/HCT color science, Android `EdgeEffect` stretch physics, Material 3 motion curves/springs, and Google Material Symbols Outlined MSDF icons).
- **`libbhoo-wayland`** (`codes/libs/libbhoo-wayland`, GPL-3.0-only): Direct EGL 1.5 / GLES 3.0 Wayland runtime with multi-touch pinch and `wl_surface.frame` VSync pacing.
- **`spectre-sdk`** (`codes/libs/spectre-sdk`, GPL-3.0-only): Zero-dependency XDG, theme sync, live wallpaper discovery, and wallpaper D-Bus client SDK.
- **`spectre-files`** (`codes/apps/files`, GPL-3.0-only): Reusable in-app image file chooser (`Browser` with `Filter::Images`).

All code in `codes/apps/wallpaper/` is independently written in Rust for SpectreOS under `GPL-3.0-only`.
