# Changelog

All notable changes to SpectreOS Wallpaper & Style (`spectre-wallpaper`) and the bundled Live Wallpaper engine (`spectre-live-wallpaper`) are documented in this file.

## [0.2.0](https://github.com/spectre-oss/spectreos/releases/tag/wallpaper-v0.2.0) (2026-12-04)

### Features

* **wallpaper:** add SpectreOS Wallpaper & Style and live wallpaper applications ([b044b9f](https://github.com/spectre-oss/spectreos/commit/b044b9feacadac5921c71053f5791f668432dd39))

## [0.1.0] - 2026-11-26

- Initial standalone Android 13 Wallpaper & Style application (`org.spectreos.Wallpaper`, `spectre-wallpaper`) built on `libbhoo`, `libbhoo-wayland`, `spectre-sdk`, and `spectre-files`.
- Full Material You / AOSP 13 Monet dynamic color picker (`Wallpaper colors` with up to 4 extracted seeds × 4 AOSP styles `[TonalSpot, Spritz, Vibrant, Expressive]`, plus `Basic colors` with 16 Material You seeds) rendered as 4-quadrant circular swatches with live `Theme::mix` morphing.
- Curated 12-item On-device wallpaper collection (matching Wisp presets `0..8` by index plus 4 expressive Android 13 organic/geometric designs), 12-item Solid colors collection, embedded `spectre-files` "My photos" picker, and interactive 2D crop/pinch/zoom/fling preview powered by `bhoo::CropViewportState`.
- Appearance customizers for Dark theme, Themed icons, App grid (`5×5`, `4×5`, `4×4`, `3×3`, `2×2`, `5×6`), Lock screen Shortcuts (`Left`/`Right` slot pickers), Icon style, Font family, and Icon shape synced with `~/.config/wisp/settings.conf`.
- Bundled VSync-locked `zwlr_layer_shell_v1` `Layer::Background` live wallpaper engine (`spectre-live-wallpaper`) with **Material Aurora** (`org.spectreos.live.aurora`) and **Monet Ripples** (`org.spectreos.live.ripples`) reactive presets.
