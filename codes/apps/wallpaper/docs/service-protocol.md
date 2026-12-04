# Wallpaper Service, Live Engine, and Settings Sync Protocol

`spectre-wallpaper` and `spectre-live-wallpaper` communicate with Wisp and the rest of SpectreOS exclusively through `spectre-sdk`'s documented D-Bus interfaces and atomic XDG state files.

## 1. Wallpaper Service Client (`org.spectreos.Wallpaper1`)

Bus details:
- **Well-known name**: `org.spectreos.Wallpaper1`
- **Object path**: `/org/spectreos/Wallpaper1`
- **Interface**: `org.spectreos.Wallpaper1`

All calls run on the dedicated background worker thread (`src/worker.rs`) so the UI never stalls:

| User Action | `spectre-sdk` Call | Fallback Behavior (No Compositor Daemon) |
| --- | --- | --- |
| Initial app load | `WallpaperClient::get_state()` | Falls back to `$XDG_RUNTIME_DIR/wisp/wallpaper-state.conf`, then legacy `$XDG_DATA_HOME/wisp/wallpapers/active` |
| Apply built-in preset (`0..8`) | `WallpaperClient::set_preset_wallpaper(idx, dest)` | Updates `$XDG_RUNTIME_DIR/wisp/wallpaper-state.conf` atomically if D-Bus is absent |
| Apply curated design (`8..20`) | Rasterizes crisp `1080×2400` PNG to `$XDG_DATA_HOME/wisp/wallpapers/curated-{idx}.png` then `WallpaperClient::set_static_wallpaper(...)` | Falls back to `set_preset_wallpaper(idx % 8, dest)` or runtime state file update |
| Apply local photo | `WallpaperClient::set_static_wallpaper(path, dest, crop, parallax)` | Updates runtime state file with normalized `CropHint` & `parallax` flag |
| Apply live wallpaper | `WallpaperClient::set_live_wallpaper(id, dest)` | Updates runtime state file with `live:<id>` target |

## 2. Live Wallpaper Engine Protocol (`org.spectreos.WallpaperEngine1`)

Live wallpaper plugins install `.desktop` descriptors into:
- `$XDG_DATA_HOME/spectreos/wallpapers/live/*.desktop`
- `$XDG_DATA_DIRS/spectreos/wallpapers/live/*.desktop` (e.g. `/usr/share/spectreos/wallpapers/live/`)

Bundled descriptors:
- `org.spectreos.live.aurora.desktop` → `Exec=spectre-live-wallpaper --preset aurora`
- `org.spectreos.live.ripples.desktop` → `Exec=spectre-live-wallpaper --preset ripples`

### Runtime Surface & State Loop (`spectre-live-wallpaper`)

1. Binds a `zwlr_layer_shell_v1` surface via `bhoo_wayland::run_layer`:
   - `layer`: `Layer::Background`
   - `anchor`: `Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT`
   - `size`: `[0, 0]` (stretches to full output)
   - `exclusive_zone`: `-1` (spans behind status bar & gesture area)
   - `keyboard_interactivity`: `KeyboardInteractivity::None`
   - `namespace`: `"org.spectreos.wallpaper.live"`
2. Monitors `$XDG_RUNTIME_DIR/wisp/wallpaper-engine.conf` (`EngineRuntimeState`) by checking `fs::metadata(&path).modified()` at most once every `~32ms` (zero allocations when unchanged).
3. On modification, loads `EngineRuntimeState::load_runtime()` to read:
   - `visible: bool` — returns `FrameAction::Redraw` (locked to Wisp's VSync `wl_surface.frame`) while `visible == true`, and `FrameAction::Wait` (with a 250ms idle wake poll) when `visible == false` so battery and GPU usage drop to zero when occluded or screen-off.
   - `x_offset`, `zoom_out` — smoothly exponentially eased toward target values so launcher page swipes and overview zoom transitions remain fluid.
   - `dark_mode`, `accent_rgb` — dynamically re-tints the live Monet palette without restarting the process.
   - `tap_seq`, `tap_pos` — whenever `tap_seq` increments, injects a new `TapRipple` at normalized `tap_pos`.

## 3. Freedesktop Portal (`org.freedesktop.portal.Wallpaper`)

`spectre-sdk` provides `WallpaperClient::notify_portal_uri` mapping `WallpaperDestination::{Home, Lock, Both}` to `"background"`, `"lockscreen"`, and `"both"`. External apps launching `spectre-wallpaper --preview <path> --destination <home|lock|both>` enter `WallpaperPage::Preview` directly after background decoding.

## 4. Live Theme & Style Sync (`~/.config/wisp/settings.conf`)

Style changes (Dark theme, Monet seed / `accent_rgb`, `wallpaper_color_slot`, `color_style`, `themed_icons`, `grid_idx`, `lock_shortcuts`, `icon_style`, `icon_shape`, `font_style`) are persisted via `SystemPreferences::save()` after merging against the latest file on disk so unrelated Wisp/Settings keys in `extra` (`brightness`, `night_light`, `nav_mode`, `shiraz_enabled`, etc.) are always preserved losslessly.

While the app window is open, the worker checks `settings.conf` and `wallpaper-state.conf` modification timestamps roughly every `500ms` so external changes (e.g. toggling Dark theme from Quick Settings) live-morph the app theme immediately.
