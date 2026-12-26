# SpectreOS Tooling (`tools/`)

Developer, build, asset-generation, and verification tooling for the SpectreOS monorepo.

## Prerequisites

- **Rust / Cargo** (`edition = "2024"`, targets `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `wasm32-unknown-unknown`) — for `spectre-xtask`, `bhoo-web-debug`, `msdf-icon-gen`, and WASM demos.
- **Python 3** — for build/packaging scripts, Android XML importers, Wayland verification, and review tooling.
- **Node.js & Chromium / Playwright** — for `build-bhoo-angular.mjs`, `bhoo-png-diff.mjs`, and web verification suites.
- **Java** — only needed if regenerating `loading_shapes.rs` via `BhooShapes.java`.

---

## Monorepo Task Runner & App Workbench

- [`spectre-xtask/`](spectre-xtask/Cargo.toml) — Zero-dependency Rust task runner wired into root [`.cargo/config.toml`](../.cargo/config.toml) (`cargo dev`, `cargo release`, `cargo app-check`, `cargo app-test`, `cargo app-run`, `cargo test-web`, `cargo test-web-watch`, `cargo clean-all`). See [`docs/writing-spectreos-apps/cargo-commands.md`](../docs/writing-spectreos-apps/cargo-commands.md).
- [`debug-bhoo-app.py`](debug-bhoo-app.py) — Compiles and serves the interactive WASM browser workbench for `files`, `settings`, `calendar`, `keyboard`, and `wisp` notifications (`cargo test-web <app>`).
- [`bhoo-web-debug/`](bhoo-web-debug/README.md) — Debug-only WASM browser workbench crate (`bhoo-web-debug`) hosting SpectreOS apps in a simulated phone viewport. Never linked into phone release binaries.

---

## Web, WASM & WebXDC Packaging (`libbhoo` / `bhoo-web`)

- [`build-bhoo-web.py`](build-bhoo-web.py) — Builds the Bhoo WASM playground (`--rust-only`) or full Bhoo + Angular Material comparison site.
- [`build-bhoo-angular.mjs`](build-bhoo-angular.mjs) — Bundles the optional Angular Material comparison UI.
- [`serve-bhoo-web.py`](serve-bhoo-web.py) — Local development HTTP server for `codes/apps/bhoo-web/site`.
- [`build-bhoo-webxdc.py`](build-bhoo-webxdc.py) — Packages focused components, gallery, or Android demos (`--plain`, `--component`, `--gallery`, `--launcher-demo`, `--contacts-demo`, `--gmail-demo`, `--android-demo`) as standalone `.xdc` WebXDC bundles.
- [`build-bhoo-app-tests.py`](build-bhoo-app-tests.py) — Packages the Android XML app-test suite as a WebXDC bundle.

---

## Android XML, Menu & Asset Importers

- [`import-android-layout.py`](import-android-layout.py) / [`test-android-layout.py`](test-android-layout.py) — Android layout XML importer and unit test suite.
- [`import-android-menu.py`](import-android-menu.py) / [`test-android-menu.py`](test-android-menu.py) — Android menu XML importer and unit test suite.
- [`import-android-app-tests.py`](import-android-app-tests.py) — Imports Android app layout test definitions for `bhoo-web`.
- [`android_png.py`](android_png.py) & [`android_vector.py`](android_vector.py) — Nine-patch/PNG and `VectorDrawable` converters for `libbhoo`.

---

## Icon, Shape & Spec Generators

- [`msdf-icon-gen/`](msdf-icon-gen/Cargo.toml) — Rust multi-channel signed distance field (MSDF) generator producing `codes/libs/libbhoo/assets/material-system/icons.msdf`.
- [`freedesktop_specs/`](freedesktop_specs/README.md) — Mirrors and converts Freedesktop.org specifications into `docs/freedesktop/`.
- [`BhooShapes.java`](BhooShapes.java) & [`generate-bhoo-loading.py`](generate-bhoo-loading.py) — Generates Material 3 loading indicator polygon morph shapes (`loading_shapes.rs`).
- [`generate-beercss-shapes.py`](generate-beercss-shapes.py) — Generates BeerCSS decorative shapes (`beercss_shapes.rs`).
- [`generate-material-symbols.py`](generate-material-symbols.py), [`generate-material-system-icons.py`](generate-material-system-icons.py), [`generate-material-navigation-icons.py`](generate-material-navigation-icons.py), [`generate-material-card-icon.py`](generate-material-card-icon.py) — Regenerates bundled Material icon tables.
- [`generate-android-clock-shapes.py`](generate-android-clock-shapes.py), [`generate-android-expandable-indicators.py`](generate-android-expandable-indicators.py), [`generate-android-search-icons.py`](generate-android-search-icons.py), [`generate-android-time-picker-icons.py`](generate-android-time-picker-icons.py), [`generate-android-zoomcontrols.py`](generate-android-zoomcontrols.py) — Regenerates Android widget vector/bitmap tables.
- [`generate-bhoo-media.mjs`](generate-bhoo-media.mjs) & [`generate-bhoo-test-video.py`](generate-bhoo-test-video.py) — Generates synthetic demo media assets for `bhoo-web`.

---

## Verification & Component Review Workflow

- [`test-bhoo-wayland.py`](test-bhoo-wayland.py) — Headless Weston + Mesa GLES pixel verification suite (`make -C codes/libs/libbhoo test-wayland`).
- [`test-bhoo-web.mjs`](test-bhoo-web.mjs) — Core Bhoo WebAssembly playground verification.
- [`test-bhoo-comparison.mjs`](test-bhoo-comparison.mjs) — Bhoo vs. Angular Material visual comparison check.
- [`test-bhoo-app-tests.mjs`](test-bhoo-app-tests.mjs) — Android XML app-test WebXDC verification.
- [`bhoo-png-diff.mjs`](bhoo-png-diff.mjs) — Pixel-wise PNG diff helper.
- [`bhoo-parity/`](bhoo-parity/README.md) — Video & website frame-by-frame animation sprite extractor (`video-sprite`, `web-sprite`), background headless WebGL2 1:1 frame & interaction parity comparator (`compare`, `suite`), and live file-watch verifier (`watch`).
- [`bhoo-review.py`](bhoo-review.py), [`bhoo-review-hook.py`](bhoo-review-hook.py), [`bhoo_review/`](bhoo_review/), [`test_bhoo_review.py`](test_bhoo_review.py) — Human-in-the-loop WebXDC component review packaging and ledger workflow (see [`codes/libs/libbhoo/docs/review-loop.md`](../codes/libs/libbhoo/docs/review-loop.md)).

---

### Phone animation timing

[`profile-phone-animations.py`](profile-phone-animations.py) uses the Python 3.10+ standard library.
It reads numeric timing events and creates a frame table, JSON or an offline player.
Run the app and compositor on the same Linux boot so their monotonic clocks agree.
In single-window mode, a hidden app ends the current animation sample.
The `background` rows count submissions and swaps while hidden, then time
the first swap after visibility returns. Unfinished intervals have no duration.

1. Set `SHIRAZ_ANIMATION_PROFILE=1` on the Shiraz daemon before launching the app.
   Keep the app's stderr for one run in a private location. Optional
   `SHIRAZ_PROFILE_TEXT=1` and `SHIRAZ_PROFILE_GRAPHICS=1` add measurement, shaping,
   upload, raster scan and bitmap copy counters. These measurements add overhead.
2. Set `WISP_MOTION_PROFILE=1` when starting Wisp for a bounded recording of display flips.
   With `WISP_MOTION_PROFILE=on-demand`, create `$XDG_RUNTIME_DIR/wisp-motion-profile`
   for the recording and remove it afterward. Allow a second for Wisp to notice each change.
   Save the corresponding Wisp log privately. Each recording stops after 4,096 flips.
3. Perform the gesture. Use the actual display refresh rate with `--hz` and set
   `--window-ms` long enough to include the transition. Keep raw logs out of Git
   because unrelated messages can contain app data.

```sh
python3 tools/profile-phone-animations.py app-stderr --wisp wisp-log --hz 60 --timeline
python3 tools/profile-phone-animations.py app-stderr --action 1 --html timing.html
python3 tools/profile-phone-animations.py app-stderr --action 0 --window-ms 5000 --json
python3 tools/profile-phone-animations.py --frames frame-stats --from-ms 3000 --duration-ms 1200 --timeline
python3 tools/test_phone_animations.py
```

Open the new HTML file locally to step between frames, select the longest gap or replay at
recorded speed. The player embeds only the selected timing rows. Each stream defaults to
360 rows and accepts `--frame-limit` up to 4,096. Use `--action 0` for frames from
activity entry to the first touch. Other actions start at finger release. Times before
release are negative. `--frames` reads the seven-column `SHIRAZ_FRAME_STATS` stream
and retains presented iterations in the requested interval.

Shiraz measures work through the SDL swap. Wisp counts completed DRM flips and uses
the hardware sequence to count missed refreshes when available. Other surfaces can
contribute to a nearby flip. A first swap does not prove interactivity. The activity
motion interval ends with the swap following the last animated frame. Whole-window
rates also include idle time, so use a continuous gesture or a selected time range
to assess pacing. Stage timings can overlap. No screen pixels are recorded.

On Linux, `startup.request_to_first_swap_ms` includes the time from the Rust
daemon receiving a launch to the first SDL swap when the runtime recorded a
request timestamp. The `startup.stage_ms` entries measure successive intervals
after Java entry. A missing stage contributes to the next recorded interval.
The first input or a visibility change ends this measurement.

For a page change within one activity, inspect the action’s `peak_stages`.
It identifies the longest callback, dispatch, decode, scaling and upload
durations with each submission time relative to touch release. Frame rows
include the dimensions of the largest recorded image operations. These
intervals can overlap. Use the actual swap and display times to assess pacing.

The separate Wisp animation and list benchmarks report `refresh_source` for the
frame budget. They prefer `wp_presentation`, then `wl_output`, then `assumed_60hz`
when neither reports a period. Check `output_refresh_assumed` before treating the
environment's output rate as measured. Presentation intervals still come from
timestamps. A headless run can have different timing from the phone's panel.

*Invoke any script with `--help` for its full CLI options.*
