# Writing SpectreOS apps

Native SpectreOS apps must be written in **Rust** and use **libbhoo** for their user interface. The Cargo package is named `libbhoo` and its Rust API is imported as `bhoo`. [libbhoo documentation](../../codes/libs/libbhoo/README.md)

## Platform libraries (`codes/libs/`)

SpectreOS splits its shared libraries into three focused layers so apps stay lean and independent:

- **`codes/libs/libbhoo/` (`libbhoo`)** — Pure UI toolkit, widgets, layout, theming, and GLES 3.0 / WASM renderer (published on crates.io).
- **`codes/libs/libbhoo-wayland/` (`libbhoo-wayland`)** — Native SpectreOS Wayland platform runtime built on `wayland-rs` + direct EGL 1.5 / GLES 3.0: `xdg_toplevel` windows with `zwp_text_input_v3` IME client support (`run_window`) and `zwlr_layer_shell_v1` overlays/panels (`run_layer`).
- **`codes/libs/spectre-sdk/` (`spectre-sdk`)** — Zero-dependency OS services SDK: XDG Base Directory paths, Freedesktop Desktop Entry v1.5 discovery, `org.freedesktop.Notifications` v1.3, `org.spectreos.OSK0` keyboard D-Bus control, and `~/.config/wisp/settings.conf` live theme/preference sync.

## Structure a native app

Keep each app in its own directory under `codes/apps/<app>/` using the standard layout:

- **`src/`** — owns the app's pages, navigation, and presentation state. When the app runs both inside Wisp and as a standalone Wayland client, share that code between the two entry points and let the host supply system data and execute actions requested by the UI (for example, Settings accepts a `SettingsHostContext` and returns a `SettingsAction`). [Settings UI and host interface](../../codes/apps/settings/src/lib.rs) · [Standalone entry point](../../codes/apps/settings/src/main.rs)
- **`assets/`** — stores the app's required Freedesktop Desktop Entry (`org.spectreos.<App>.desktop`) alongside icons, layouts, and static media.
- **`test/`** — stores the app's test suites and fixtures, including `test/web-tests.json` for the debug-only browser workbench and future integration/UI/snapshot tests.
- **`.cargo/config.toml`** — wires the uniform per-app `cargo dev`, `cargo release`, `cargo app-test`, `cargo app-clean`, and `cargo test-web` aliases.
- **`flake.nix`** — provides a reproducible Nix dev shell (`nix develop`), sandboxed release package (`nix build`), and binary-cache release entry point for the app.

## Chapters

- [App structure, assets, and tests](app-structure.md) defines the required `codes/apps/<app>/` directory layout, `assets/org.spectreos.<App>.desktop` Freedesktop entries, `test/` organization, and new-app checklist.
- [Cargo commands](cargo-commands.md) covers per-app and repo-wide `cargo dev`, `cargo release`, `cargo app-test`, `cargo app-clean`, and `cargo test-web` workflows.
- [Nix flakes and binary caching](nix-flake.md) covers per-app `flake.nix` structure, `nix develop` / `nix build` / `nix run`, and pushing versioned releases to a binary cache.
- [Web debugging](web-debugging.md) covers the debug-only WASM browser workbench, reusable test-case buttons (`test/web-tests.json`), and live System Notification / D-Bus inspection.
- [Responsiveness](responsiveness.md) covers the first frame, background work, caching, and measuring launch latency on the phone.

- [Building libbhoo apps across platforms](multiplatform.md) covers native Wayland, WASM, GPU and typography.
