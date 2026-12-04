# SpectreOS Wallpaper & Style (`spectre-wallpaper`)

Standalone Android 13 **Wallpaper & style** application and bundled **Live Wallpaper** engine for SpectreOS, built in Rust on [`libbhoo`](../../libs/libbhoo/README.md), [`libbhoo-wayland`](../../libs/libbhoo-wayland/README.md), [`spectre-sdk`](../../libs/spectre-sdk/README.md), and [`spectre-files`](../files/README.md).

## Binaries

- **`spectre-wallpaper`** (`org.spectreos.Wallpaper`): Native Wayland `xdg_toplevel` application implementing the AOSP 13 `WallpaperPicker2` + `ThemePicker` + `LivePicker` flow (Hub, Categories, Category Grid, My Photos, Interactive 2D Crop/Live Preview, App Grid, Lock Screen Shortcuts, Icon/Font/Shape pickers).
- **`spectre-live-wallpaper`** (`org.spectreos.wallpaper.live`): Native Wayland `zwlr_layer_shell_v1` (`Layer::Background`) VSync-paced live wallpaper engine rendering **Material Aurora** (`--preset aurora`) and **Monet Ripples** (`--preset ripples`) reacting to parallax offsets, zoom-out, dark mode, Monet accent, and Home tap ripples.

## CLI Usage

```bash
# Open Wallpaper & style Hub
spectre-wallpaper

# Open directly in interactive crop preview for a local image
spectre-wallpaper --preview /path/to/photo.jpg --destination both

# Run the bundled live wallpaper background layer engine
spectre-live-wallpaper --preset aurora
spectre-live-wallpaper --preset ripples
```

## Documentation

- [Architecture & AOSP 13 Parity](docs/README.md)
- [Pinned Open-Source References & Attribution](docs/references.md)
- [Wallpaper Service & Engine Protocol](docs/service-protocol.md)
- [Motion & Animation Specification](docs/motion.md)

## Daily Commands

Run inside `codes/apps/wallpaper/`:

```bash
cargo test --lib                         # Pure WASM-safe UI & motion unit tests
cargo test --features wayland            # Full native + worker test suite
cargo check --bins --features wayland    # Type-check both Wayland binaries
cargo dev                                # Native Wayland dev build
cargo release                            # Production release build
cargo test-web                           # Debug-only WASM browser workbench
nix build                                # Reproducible Nix release package
```
