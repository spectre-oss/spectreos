# Wisp Wallpaper Service & Compositing Architecture

Wisp implements an Android 13-inspired Wallpaper Service, Material You (`Monet`) color extraction pipeline, `zwlr_layer_shell_v1` live wallpaper compositing, AOSP 13 wallpaper motion interpolators, and Freedesktop Portal integration directly inside the unified compositor and shell.

## 1. AOSP 13 → Wisp Architecture Mapping

Pinned AOSP 13 (`android13-release`, commit `d27f9960456403533af0a0d5d9f14cf71c9c8cf6`) and `xdg-desktop-portal` (`13efaf0b2f50a0c3a835b12bbc8c2dddf852cec2`) references map onto Wisp and its sibling libraries as follows:

| AOSP 13 / Freedesktop Reference | Wisp / SpectreOS Component | Responsibility |
| --- | --- | --- |
| `com.android.server.wallpaper.WallpaperManagerService` & `IWallpaperManager.aidl` | `src/wallpaper_service.rs` (`WallpaperDaemon`), `src/wallpaper.rs` (`Library`) | Owns session D-Bus `org.spectreos.Wallpaper1`, manages atomic Home/Lock wallpaper state & monotonic `revision`, copies static images into durable storage, emits `WallpaperChanged` / `ColorsChanged`, and serves `org.freedesktop.DBus.Properties`. |
| `com.android.server.wm.WallpaperController` & `WallpaperWindowToken` | `src/compositor.rs` (`WispCompositorState::render_frame`), `src/lib.rs` (`WispShell::has_transparent_background`) | Composites `zwlr_layer_shell_v1` `WlrLayer::Background` / `WlrLayer::Bottom` surfaces behind `BhooElement`, toggles `BhooElement::opaque` & transparent `f.clear(Color(0, 0, 0, 0))`, and gates VSync `wl_surface.frame` delivery on visibility. |
| `com.android.systemui.ImageWallpaper` & `ImageGLWallpaper` | `src/wallpaper.rs` (`Wallpaper`, `WallpaperTransition`) + `libbhoo` standalone textures | Full-resolution static image rendering up to `2560px` (backed by `libbhoo` standalone GLES3 textures up to `4096×4096`), horizontal parallax UV panning, depth zoom, and `260 ms` emphasized crossfade. |
| `android.service.wallpaper.WallpaperService` & `IWallpaperEngine.aidl` | `src/wallpaper_service.rs` (`LiveWallpaperHost`) & `org.spectreos.WallpaperEngine1` | Discovers `*.desktop` live wallpaper plugins (`spectre_sdk::wallpaper::discover_live_wallpapers`), supervises the active engine child process, publishes throttled `EngineRuntimeState`, and signals `StateChanged` / `TapCommand`. |
| `com.android.launcher3.util.WallpaperOffsetInterpolator` | `src/wallpaper_service.rs` (`WallpaperOffsetInterpolator`) | Distributes static wallpaper parallax across at least `MIN_PARALLAX_PAGE_SPAN = 4` pages (exact `num_screens` for live wallpapers), supports RTL right-aligned offsets, and animates screen-count changes over `250 ms` (`DEACCEL_1_5`). |
| `com.android.launcher3.statehandlers.DepthController` | `src/wallpaper_service.rs` (`WallpaperDepthController`) | Quantizes continuous launcher/overlay depth `depth ∈ [0.0, 1.0]` in `1/256` steps from Drawer, Overview, Notification Shade, Widgets, and App transitions into zoom `1.0 + (1.0 - depth) * 0.08` and a subtle protective scrim. |
| `com.android.systemui.monet.ColorScheme` & `android.app.WallpaperColors` | `libbhoo::monet::{WallpaperColors, MonetScheme, MonetStyle}` + `src/wallpaper.rs` | Extracts up to 4 hue-separated CAM16/HCT Monet seed colors and dark-text / dark-theme legibility hints from RGBA8 pixels, automatically refreshing dynamic accents when wallpaper changes. |
| `org.freedesktop.portal.Wallpaper` | `WallpaperDaemon` (`SetWallpaperURI`) & `HostCommand::LaunchWallpaperApp` | Bridges external wallpaper URI requests to the standalone `spectre-wallpaper` preview/crop UI (or applies local files directly when `show_preview=false`). |

---

## 2. D-Bus API Reference

Wisp claims the session bus well-known name **`org.spectreos.Wallpaper1`** (`SD_BUS_NAME_REPLACE_EXISTING | SD_BUS_NAME_ALLOW_REPLACEMENT`) and exports object path **`/org/spectreos/Wallpaper1`** using zero-dependency `libsystemd` `sd-bus` C FFI polled directly inside Smithay's `calloop` event loop.

### 2.1 Interface `org.spectreos.Wallpaper1`

#### Methods

| Method | Input Signature | Output Signature | Description |
| --- | --- | --- | --- |
| `GetState` | `()` | `(s)` | Returns lossless `key=value` `WallpaperState::to_conf()` snapshot (`revision`, `dimensions`, `home`, `lock`, crops, parallax flags, and extracted Monet colors). |
| `SetStaticWallpaper` | `(s path, s destination, d crop_x, d crop_y, d crop_w, d crop_h, b parallax)` | `(b)` | Loads & crops a local image (`<= 2560px`, accepts absolute path or `file://` URI), persists an opaque copy in Wisp storage, updates `destination` (`"home"`, `"lock"`, `"both"`, or portal aliases `"background"`, `"lockscreen"`), and triggers crossfade + Monet color refresh. |
| `SetPresetWallpaper` | `(u index, s destination)` | `(b)` | Applies built-in preset wallpaper `0..7` to `destination`. |
| `SetLiveWallpaper` | `(s id, s destination)` | `(b)` | Activates discovered live wallpaper `id` for `destination` and spawns its engine process via `LiveWallpaperHost`. |
| `ClearWallpaper` | `(s destination)` | `(b)` | Resets `destination` back to `Original` (`$XDG_DATA_HOME/wisp/wallpaper.png` or default preset). |
| `ListLiveWallpapers` | `()` | `(s)` | Returns newline-delimited TSV rows: `id\tname\tdescription\tauthor\tsupports_lock` from XDG live wallpaper discovery. |
| `GetWallpaperColors` | `(s destination)` | `(s)` | Returns `key=value` color metadata (`primary`, `secondary`, `tertiary`, `seeds`, `supports_dark_text`, `supports_dark_theme`, `hints`) for `"home"` or `"lock"`. |
| `GetDimensions` | `()` | `(uu)` | Returns active display physical dimensions `(width, height)`. |
| `SetOffsets` *(alias: `SetWallpaperOffsets`)* | `(d x_offset, d y_offset, d x_step)` | `()` | Sets normalized wallpaper parallax offsets externally (`0.0..=1.0`). Cleared automatically on interactive Home workspace swipe. |
| `SetZoomOut` *(alias: `SetWallpaperZoomOut`)* | `(d zoom)` | `()` | Sets external depth/zoom-out factor (`0.0..=1.0`). |
| `ReportLiveColors` | `(s primary_hex, s seeds_csv, u hints)` *(also accepts `spectre-sdk` `(sssasbb)`)* | `()` | Allows a running live wallpaper engine to report dynamic Monet seed colors and dark-text (`1 << 0`) / dark-theme (`1 << 1`) hints. |
| `SetWallpaperURI` | `(s parent_window, s uri, s destination, b show_preview)` | `(b)` | Freedesktop Wallpaper Portal bridge. When `show_preview=true` (or non-local URI), launches `spectre-wallpaper --preview <uri> --destination <dest>`; when `show_preview=false` and `uri` resolves to a local path, applies directly. |

> Wisp also responds to `org.freedesktop.DBus.Introspectable.Introspect`, `org.freedesktop.DBus.Properties.Get` / `GetAll`, and direct `org.freedesktop.portal.Wallpaper.SetWallpaperURI(s parent_window, s uri, a{sv} options)` calls on `/org/spectreos/Wallpaper1`.

#### Read-Only Properties (`org.freedesktop.DBus.Properties`)

| Property | Type | Value |
| --- | --- | --- |
| `Revision` | `t` (`u64`) | Monotonically incremented counter bumped on every wallpaper or live-color change. |
| `HomeEntry` | `s` | Active Home target entry (`preset:<n>`, `static:<path>`, `live:<id>`, or `original`). |
| `LockEntry` | `s` | Active Lock target entry. |
| `Dimensions` | `(uu)` | Physical display `(width, height)` in pixels. |

#### Signals

| Signal | Signature | Emitted When |
| --- | --- | --- |
| `WallpaperChanged` | `(s destination, s entry, t revision)` | Active Home and/or Lock wallpaper target changes. |
| `ColorsChanged` | `(s destination, s primary_hex, s seeds_csv, u hints)` | Extracted static/preset Monet colors or live-engine reported colors change. |

### 2.2 Interface `org.spectreos.WallpaperEngine1`

Emitted from `/org/spectreos/Wallpaper1` so live wallpaper engines can react without polling:

| Signal | Signature | Description |
| --- | --- | --- |
| `StateChanged` | `(b visible, b locked, d x_offset, d y_offset, d x_step, d zoom_out, b dark_mode)` | Emitted whenever engine visibility, lock state, dark mode, parallax offset, or zoom-out depth changes (throttled cleanly for continuous streams). |
| `TapCommand` | `(d x, d y)` | Emitted with normalized `[0.0, 1.0]` coordinates when the user taps an empty area of the Home workspace. |

---

## 3. `zwlr_layer_shell_v1` `WlrLayer::Background` Compositing & Live Wallpapers

### 3.1 Compositing Pipeline & Zero-Flash Transparency

Smithay's `DrmCompositor` element list is ordered **front-to-back** (index `0` is topmost):

1. `LockFade` custom pixel shader (sleep/wake transitions)
2. `WlrLayer::Overlay` & `WlrLayer::Top` (e.g., `spectre-keyboard` OSK)
3. `BhooElement` (Wisp Home, Lock Screen, Shade, Overview, Launcher chrome)
4. Active fullscreen Wayland app (`xdg_toplevel`)
5. `WlrLayer::Bottom` & `WlrLayer::Background` (Live Wallpaper surfaces, bottommost)

Before building each UI frame, Wisp checks whether any mapped `WlrLayer::Background` / `WlrLayer::Bottom` surface is visible (`screen_on && (!shows_wayland_surface || lockscreen.locked || notification_shade_visible)`) **and** has committed a Wayland buffer:

- Until the first live buffer commits, `live_bg_mapped` remains `false`, so Wisp renders the live wallpaper's `fallback_preset` with zero black startup flash.
- Once ready, `WispShell::set_live_bg_mapped(true)` causes `WispShell::show` to issue `f.clear(Color(0, 0, 0, 0))` (telling `bhoo::GlesRenderer` to preserve the underlying FBO contents rather than clearing to opaque black) and skip painting an opaque static wallpaper fill.
- `BhooElement.opaque` is set to `false` whenever a transparent background is active so Smithay's damage tracker does not cull elements behind `BhooElement`.
- Independent Lock/Home assignments are honored: if Home uses a live wallpaper (`SupportsLock=false`) while Lock uses a static photo/preset, Lock remains opaque over its static wallpaper and Home composites transparently over the live background.

### 3.2 Occlusion & VSync Frame-Callback Throttling (0% Idle Power)

- `layer.send_frame(...)` is delivered to `WlrLayer::Background` / `WlrLayer::Bottom` surfaces **only** while `bg_visible` is `true`.
- When a fullscreen Wayland app completely covers the display or the screen turns off (`sleep_and_lock`), Wisp stops issuing frame callbacks, ignores hidden background surface commits, and writes `visible=false` to `wallpaper-engine.conf` + `WallpaperEngine1.StateChanged`. VSync-driven engines automatically sleep at **0% GPU/CPU**.

### 3.3 Live Wallpaper `.desktop` Descriptor Format

Live wallpaper plugins are discovered across `$XDG_DATA_HOME/spectreos/wallpapers/live/*.desktop` and `$XDG_DATA_DIRS/spectreos/wallpapers/live/*.desktop` (first occurrence per filename stem `id` wins). Both `[SpectreOS Live Wallpaper]` and `[Desktop Entry]` sections are supported:

```ini
[SpectreOS Live Wallpaper]
Name=Aurora Borealis
Description=Reactive northern lights GLES3 shader
Author=SpectreOS Team
Exec=/usr/libexec/spectre-wallpaper-aurora --fps 60
SettingsExec=spectre-wallpaper-aurora --settings
Thumbnail=aurora-preview.png
SupportsLock=true
SupportsAmbient=false
```

When Wisp spawns an engine via `LiveWallpaperHost`, it passes `WAYLAND_DISPLAY`, `XDG_SESSION_TYPE=wayland`, `XDG_RUNTIME_DIR`, `DBUS_SESSION_BUS_ADDRESS`, `SPECTRE_WALLPAPER_ID`, and `BHOO_FONT`, and cleanly terminates the previous child (`SIGTERM` with `SIGKILL` fallback) on wallpaper switch or compositor shutdown.

---

## 4. Atomic Storage Layout

All persistence uses write-to-sibling-temp-file followed by atomic `rename(2)`:

| Path | Owner | Purpose |
| --- | --- | --- |
| `$XDG_DATA_HOME/wisp/wallpapers/photo-<nanos>-<pid>.png` | `wisp` (`wallpaper::Library`) | Durable cropped opaque PNG copies (up to `2560px`) so deleting the user's original source photo never breaks the active wallpaper. |
| `$XDG_DATA_HOME/wisp/wallpapers/active` | `wisp` (`wallpaper::Library`) | Durable pointer across reboots storing `revision`, `home`, `lock`, optional `home_crop`/`home_parallax`, `lock_crop`/`lock_parallax`. Supports `preset:<n>`, `photo-*.png`, `static:<path>`, `live:<id>`, and `original`. |
| `$XDG_DATA_HOME/wisp/wallpaper.png` | User / system | Optional default `Original` fallback wallpaper image. |
| `$XDG_RUNTIME_DIR/wisp/wallpaper-state.conf` | `wisp` (`spectre_sdk::wallpaper::WallpaperState`) | Atomic runtime snapshot read by `spectre-wallpaper`, `spectre-settings`, and SDK clients without blocking on D-Bus (`revision`, `dimensions`, targets, crops, parallax flags, and full Monet `home_colors_*` / `lock_colors_*`). |
| `$XDG_RUNTIME_DIR/wisp/wallpaper-engine.conf` | `wisp` (`LiveWallpaperHost` / `EngineRuntimeState`) | Atomic runtime telemetry read by live wallpaper engines (`visible`, `locked`, `x_offset`, `y_offset`, `x_step`, `zoom_out`, `dark_mode`, `tap_seq`, `tap_pos`, `accent_rgb`). |

---

## 5. Motion Curves & Reduced-Motion Behavior

| Transition | Curve / Formula | Duration | Reduced Motion / `anim_scale = 0` |
| --- | --- | --- | --- |
| **Workspace Horizontal Parallax** (`WallpaperOffsetInterpolator`) | `x_offset = (clamped * (num_screens - 1)) / (max(4, num_screens) - 1)` (static) or exact `num_screens` (live); RTL right-aligned (`1.0` on page 0). Page-count rebalance uses `DEACCEL_1_5`: `1 - (1 - t)^3`. | `250 ms × anim_scale` | Snaps immediately to target offset with no interpolation animation. |
| **Overlay / Launcher Depth Zoom** (`WallpaperDepthController`) | Quantized `depth ∈ [0.0, 1.0]` (`1/256` steps) from Drawer, Overview, Shade, Widgets, and App Open/Close → scale `1.0 + (1.0 - depth) * 0.08` + subtle scrim `depth * 0.16`. | Continuous 1:1 with driving animation/scrub | Zoom scale stays fixed at `1.0` (zero zoom motion); protective scrim still preserves legibility. |
| **Wallpaper Change Crossfade** (`WallpaperTransition`) | `emphasized_decelerate` (`cubic_bezier(0.05, 0.7, 0.1, 1.0)`), crossfading previous wallpaper underneath incoming wallpaper (or fading out previous wallpaper over live surface). | `260 ms × anim_scale` | Switches instantaneously (`progress = 1.0`). |
| **Lock → Home Unlock Transition** (when `lock != home`) | `emphasized_decelerate` synced with `LockScreen::unlock_progress()`, crossfading lock wallpaper into home wallpaper while settling scale `1.06× → 1.0×`. | `320 ms × anim_scale` (`UNLOCK_DURATION`) | Skips crossfade/scale and displays Home wallpaper immediately. |

### Home Long-Press Launch Flow

Long-pressing blank Home workspace and selecting **Wallpaper & style** emits `HostCommand::LaunchWallpaperApp` on native compositor sessions to launch or focus the standalone `spectre-wallpaper` (`org.spectreos.Wallpaper.desktop`) app, falling back automatically to Wisp's embedded `LauncherSub::WallpaperStyle` UI on WASM (`bhoo-web`), desktop previews, or when `spectre-wallpaper` is not installed.
