# SpectreOS Wallpaper & Style — Architecture & Parity

`spectre-wallpaper` is SpectreOS's standalone Android 13 **Wallpaper & style** application and bundled **Live Wallpaper** engine, implemented in Rust on top of `libbhoo`, `libbhoo-wayland`, `spectre-sdk`, and `spectre-files`.

## Architecture Overview

```text
codes/apps/wallpaper/
├── src/
│   ├── lib.rs        # WASM-safe public exports & debug hooks
│   ├── model.rs      # Pages, style preferences, wallpaper sources, worker actions/events
│   ├── catalog.rs    # 12 On-device wallpapers (0..8 matching Wisp + 8..12 AOSP 13 designs),
│   │                 # 12 Solid colors, and built-in + discovered Live Wallpapers
│   ├── live_art.rs   # Shared VSync-driven procedural live wallpaper renderer
│   │                 # ("Material Aurora" & "Monet Ripples") used in Hub, Preview, and engine
│   ├── app.rs        # Full Android 13 WallpaperPicker2 + ThemePicker + LivePicker UI & motion
│   ├── worker.rs     # Native background worker thread (D-Bus, image decoding, Monet extraction,
│   │                 # settings.conf & wallpaper-state.conf mtime polling)
│   ├── main.rs       # Standalone Wayland xdg_toplevel window (`org.spectreos.Wallpaper`)
│   └── live_main.rs  # Standalone Wayland zwlr_layer_shell_v1 Layer::Background live engine
├── assets/
│   ├── org.spectreos.Wallpaper.desktop
│   ├── org.spectreos.Wallpaper.svg
│   └── live/
│       ├── org.spectreos.live.aurora.desktop
│       └── org.spectreos.live.ripples.desktop
├── docs/             # Architecture, references, protocol, and motion specifications
└── test/web-tests.json
```

### Separation of UI and Platform I/O

- The library crate (`default = []`) is strictly WASM-safe with zero OS threads, D-Bus calls, or blocking filesystem I/O inside `WallpaperApp::show`.
- On native Linux (`--features wayland`), `src/worker.rs` owns a single background worker thread communicating over `std::sync::mpsc`. The UI thread renders immediately on Frame 1 from in-memory defaults, drains `worker.try_recv()` without blocking, and drops stale async replies via monotonic `request_id`s.
- Both `spectre-wallpaper` (`Preview` & `Hub` cards) and `spectre-live-wallpaper` (`Layer::Background`) share the exact same `src/live_art.rs` renderer so previews are pixel-faithful to the live background layer.

## UI Screen State Machine

```mermaid
flowchart TD
    Hub["Hub (Wallpaper & style)"]
    Categories["Categories (Wallpaper)"]
    Grid["CategoryGrid (On-device / Solid / Live)"]
    Photos["MyPhotos (spectre-files Image Picker)"]
    Preview["Preview (2D Crop / Live Interactive)"]
    AppGrid["AppGrid (5x5 .. 5x6)"]
    Shortcuts["Shortcuts (Left / Right Lock Slot)"]
    Style["StyleChoice (Icon / Font / Shape)"]

    Hub -- "Tap Lock or Home card (Container Transform)" --> Preview
    Hub -- "Change wallpaper (Shared Axis X)" --> Categories
    Hub -- "App grid row" --> AppGrid
    Hub -- "Shortcuts row" --> Shortcuts
    Hub -- "Icon / Font / Shape row" --> Style

    Categories -- "My photos hero pill" --> Photos
    Categories -- "On-device / Solid / Live tile" --> Grid
    Grid -- "Tap wallpaper tile (Container Transform)" --> Preview
    Photos -- "Select image (async decode)" --> Preview

    Preview -- "Info button" --> InfoSheet["Info Bottom Sheet (spring modal)"]
    Preview -- "Set wallpaper check" --> ApplyDialog["Set Wallpaper Dialog (Home / Lock / Both)"]
```

## AOSP 13 Feature Parity Matrix

| Feature Area | AOSP 13 Reference | SpectreOS Implementation | Status |
| --- | --- | --- | --- |
| **Hub Layout & Collapsing Header** | `CustomizationPickerFragment` (`07/08-wallpaper-style-*.png`) | `136dp → 56dp` collapsing top bar with GPU-scaled title, `EdgeStretch` overscroll, side-by-side Lock & Home preview card | Implemented |
| **Monet Dynamic Palettes** | `ColorProvider.kt` (`WallpaperPicker2` / `ThemePicker`) | Up to 4 extracted Monet seeds × 4 AOSP styles (`TonalSpot`, `Spritz`, `Vibrant`, `Expressive`), 4-quadrant swatches (`preview_quadrants()`), 16 `BASIC_COLOR_SEEDS`, live `Theme::mix` 220ms morph | Implemented |
| **Dark Theme & Themed Icons** | `DarkModeSectionController`, `ThemedIconSectionController` | Material 3 switches with live preview crossfade & `settings.conf` persistence | Implemented |
| **Wallpaper Categories** | `CategoryFragment` (`10-wallpaper-change-wallpaper.png`) | Stadium "My photos" hero card + On-device wallpapers, Solid colors, and animated Live wallpapers tiles | Implemented |
| **On-device & Solid Grids** | `IndividualPickerFragment2` (`11-wallpaper-on-device-list.png`) | 3-column rounded square grid with active bottom-right checkmark badge & Container Transform zoom into Preview | Implemented |
| **Local Photo Browser** | Android Photo Picker / DocumentsUI | Embedded `spectre_files::Browser` (`Filter::Images`) with non-blocking worker decode (`<= 2560px`) & Monet extraction | Implemented |
| **Interactive 2D Crop Preview** | `ImagePreviewFragment` (`SubsamplingScaleImageView`) | `bhoo::CropViewportState` (2D pan, focal pinch-to-zoom, Ctrl+wheel zoom, rubber-band bounce-back, 2D fling, double-tap `1.0× ↔ 2.0×`, Home/Lock tabs, Home parallax toggle) | Implemented |
| **Live Wallpaper Preview & Engine** | `LivePreviewFragment` + `LivePicker` | Live 60 Hz interactive preview (parallax drag + tap ripples) + standalone `zwlr_layer_shell_v1` `Layer::Background` VSync-paced binary (`spectre-live-wallpaper`) | Implemented |
| **Info Sheet & Apply Dialog** | `WallpaperInfoContent`, `SetWallpaperDialogFragment` | Spring-driven modal bottom sheet (`OverlayKind::BottomSheet`) + animated destination dialog (`Home screen`, `Lock screen`, `Home and lock screens`) + toast | Implemented |
| **App Grid Customizer** | `GridFragment` (`09-wallpaper-app-grid.png`) | Live Home preview with animated icon reflow across `5×5`, `4×5`, `4×4`, `3×3`, `2×2`, `5×6` | Implemented |
| **Lock Screen Shortcuts** | `KeyguardQuickAffordancePickerFragment` (`12-wallpaper-shortcuts.png`) | Live Lock preview + Left/Right segmented pills + 7 shortcut icons (`None` through `Device controls`) | Implemented |
| **Icon / Font / Shape Style** | Lineage `ThemePicker` / SpectreOS style options | Live preview + choice tiles for `ICON_STYLES`, `FONT_STYLES`, `ICON_SHAPES` synced to Wisp | Implemented |
| **External CLI Preview Launch** | `ACTION_ATTACH_DATA` / `SET_WALLPAPER` intent | `spectre-wallpaper --preview <path> --destination home\|lock\|both` | Implemented |
