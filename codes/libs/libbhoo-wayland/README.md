# `libbhoo-wayland` (`bhoo_wayland`)

Native SpectreOS Wayland platform runtime for [`libbhoo`](../libbhoo/README.md) — built directly on Smithay's `wayland-client` + `wayland-egl` + direct EGL 1.5 / OpenGL ES 3.0 (no `winit` dependency).

## Features

- **Application windows (`run_window`)**: `xdg_toplevel` windows with `app_id`, title, `wp_fractional_scale_v1` + `wp_viewporter`, touch/pointer/scroll/keyboard input, and `zwp_text_input_v3` IME client support for seamless integration with `spectre-keyboard`.
- **System overlays (`run_layer`, feature `layer-shell`, enabled by default)**: `zwlr_layer_shell_v1` surfaces for status bars, docks, notification popups, volume/brightness OSDs, launchers, and system panels.
- **Reusable EGL 1.5 + GLES 3.0 runtime (`egl`)**: Direct `libEGL` context and `WlEglSurface` management bound directly to `bhoo::GlesRenderer`, plus cross-distro/NixOS font discovery (`resolve_ui_font`).
- **Unified `libbhoo` input queue (`input`)**: Click-edge preserving, motion-coalescing `InputQueue` and Linux evdev keycode mapping to `bhoo::Key`.

## Example: standalone app window

```rust,no_run
use bhoo_wayland::{FrameAction, WindowConfig, run_window};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    run_window(
        WindowConfig {
            title: "My SpectreOS App".into(),
            app_id: "org.spectreos.MyApp".into(),
            size: [480, 760],
            ..WindowConfig::default()
        },
        |frame| {
            frame.label("Hello from libbhoo-wayland!");
            FrameAction::Wait
        },
    )?;
    Ok(())
}
```

## Example: docked layer-shell status bar

```rust,no_run
use bhoo_wayland::{Anchor, FrameAction, KeyboardInteractivity, Layer, LayerConfig, run_layer};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    run_layer(
        LayerConfig {
            namespace: "org.spectreos.statusbar".into(),
            layer: Layer::Top,
            anchor: Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
            size: [0, 32],
            exclusive_zone: 32,
            keyboard_interactivity: KeyboardInteractivity::None,
            ..LayerConfig::default()
        },
        |frame| {
            frame.label("SpectreOS");
            FrameAction::Wait
        },
    )?;
    Ok(())
}
```
