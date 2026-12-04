//! Android 13-inspired Wallpaper Service, D-Bus bindings (`org.spectreos.Wallpaper1`,
//! `org.spectreos.WallpaperEngine1`, Freedesktop Wallpaper Portal bridge), AOSP 13
//! `WallpaperOffsetInterpolator` & `WallpaperDepthController`, and Live Wallpaper process host.
//!
//! Pinned AOSP 13 (`android13-release`, commit `d27f9960456403533af0a0d5d9f14cf71c9c8cf6`) references:
//! - `com.android.launcher3.util.WallpaperOffsetInterpolator`
//! - `com.android.launcher3.statehandlers.DepthController`
//! - `com.android.server.wallpaper.WallpaperManagerService`
//! - `android.service.wallpaper.WallpaperService`
//! - `org.freedesktop.portal.Wallpaper` (commit `13efaf0b2f50a0c3a835b12bbc8c2dddf852cec2`)
//!
//! Uses `libsystemd`'s non-variadic `sd-bus` C ABI (`#[cfg(feature = "compositor")]`) directly
//! inside Smithay's `calloop` event loop with zero extra crate dependencies.

use spectre_sdk::wallpaper::{CropHint, WallpaperColorsInfo, WallpaperDestination};
use std::path::PathBuf;

/// Events delivered from the `org.spectreos.Wallpaper1` D-Bus service into `WispShell`.
#[derive(Clone, Debug, PartialEq)]
pub enum WallpaperServiceEvent {
    SetStatic {
        path: PathBuf,
        destination: WallpaperDestination,
        crop: CropHint,
        parallax: bool,
    },
    SetPreset {
        index: usize,
        destination: WallpaperDestination,
    },
    SetLive {
        id: String,
        destination: WallpaperDestination,
    },
    Clear {
        destination: WallpaperDestination,
    },
    SetOffsets {
        x_offset: f32,
        y_offset: f32,
        x_step: f32,
    },
    SetZoomOut {
        zoom: f32,
    },
    ReportLiveColors {
        colors: WallpaperColorsInfo,
    },
    PortalPreview {
        path_or_uri: String,
        destination: WallpaperDestination,
    },
}

/// Faithful Rust port of Android 13 `Interpolators.DEACCEL_1_5` (`DecelerateInterpolator(1.5f)`):
/// `1.0 - (1.0 - t)^(2 * 1.5) = 1.0 - (1.0 - t)^3`.
#[inline]
pub fn deaccel_1_5(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

/// Faithful Rust port of AOSP 13 `WallpaperOffsetInterpolator.java`.
///
/// Maps workspace horizontal scroll progress across pages into normalized wallpaper parallax
/// offsets `x_offset ∈ [0.0, 1.0]` and step size `x_step = 1 / (parallax_pages - 1)`:
/// - Static wallpapers span at least `MIN_PARALLAX_PAGE_SPAN` (4) pages so 1- or 2-page
///   workspaces don't stretch the full image horizontally on a single swipe.
/// - Live wallpapers span the exact scrollable screen count (`num_screens`).
/// - RTL workspaces right-align the parallax origin (`1.0` on page 0).
/// - Screen count changes animate smoothly over `ANIMATION_DURATION` (250 ms) with `DEACCEL_1_5`.
#[derive(Clone, Debug)]
pub struct WallpaperOffsetInterpolator {
    is_rtl: bool,
    locked_to_default_page: bool,
    num_screens: usize,
    current_offset: f32,
    final_offset: f32,
    x_step: f32,
    animating: bool,
    anim_start_time: f64,
    anim_start_offset: f32,
    external_override: bool,
}

impl Default for WallpaperOffsetInterpolator {
    fn default() -> Self {
        Self::new(false)
    }
}

impl WallpaperOffsetInterpolator {
    /// Minimum virtual page span for static wallpaper parallax (AOSP `MIN_PARALLAX_PAGE_SPAN`).
    pub const MIN_PARALLAX_PAGE_SPAN: usize = 4;
    /// Duration (seconds) when re-centering parallax after page count changes (AOSP `250ms`).
    pub const ANIMATION_DURATION: f64 = 0.25;

    pub fn new(is_rtl: bool) -> Self {
        let initial = if is_rtl { 1.0 } else { 0.0 };
        Self {
            is_rtl,
            locked_to_default_page: false,
            num_screens: 0,
            current_offset: initial,
            final_offset: initial,
            x_step: 1.0 / (Self::MIN_PARALLAX_PAGE_SPAN - 1) as f32,
            animating: false,
            anim_start_time: 0.0,
            anim_start_offset: initial,
            external_override: false,
        }
    }

    pub fn set_rtl(&mut self, is_rtl: bool) {
        self.is_rtl = is_rtl;
    }

    pub fn is_rtl(&self) -> bool {
        self.is_rtl
    }

    pub fn set_lock_to_default_page(&mut self, locked: bool) {
        self.locked_to_default_page = locked;
    }

    pub fn is_locked_to_default_page(&self) -> bool {
        self.locked_to_default_page
    }

    pub fn num_pages_for_parallax(num_screens: usize, is_live: bool) -> usize {
        let screens = num_screens.max(1);
        if is_live {
            screens
        } else {
            screens.max(Self::MIN_PARALLAX_PAGE_SPAN)
        }
    }

    /// Compute the target `(x_offset, x_step)` for normalized workspace scroll `page_scroll_norm ∈ [0.0, 1.0]`.
    pub fn offset_for_scroll(
        &self,
        page_scroll_norm: f32,
        num_screens: usize,
        is_live: bool,
    ) -> (f32, f32) {
        let parallax_pages = Self::num_pages_for_parallax(num_screens, is_live);
        let denom = parallax_pages.saturating_sub(1).max(1) as f32;
        let x_step = if parallax_pages <= 1 {
            1.0
        } else {
            1.0 / denom
        };

        if self.locked_to_default_page || num_screens <= 1 {
            return (if self.is_rtl { 1.0 } else { 0.0 }, x_step);
        }

        let span = (num_screens - 1) as f32;
        let clamped = if page_scroll_norm.is_finite() {
            page_scroll_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let x_offset = if self.is_rtl {
            ((denom - span) + (1.0 - clamped) * span) / denom
        } else {
            (clamped * span) / denom
        };
        (x_offset.clamp(0.0, 1.0), x_step)
    }

    /// Synchronize the interpolator with current workspace scroll and advance any running
    /// page-count transition animation. Returns `(x_offset, x_step)`.
    pub fn sync_with_scroll(
        &mut self,
        page_scroll_norm: f32,
        num_screens: usize,
        is_live: bool,
        now: f64,
        anim_scale: f32,
    ) -> (f32, f32) {
        if self.external_override {
            return (self.current_offset, self.x_step);
        }

        let screens = num_screens.max(1);
        let (target_offset, x_step) = self.offset_for_scroll(page_scroll_norm, screens, is_live);
        self.x_step = x_step;

        if screens != self.num_screens {
            if self.num_screens > 0 && anim_scale > 0.0 {
                self.animating = true;
                self.anim_start_offset = self.current_offset;
                self.anim_start_time = now;
            }
            self.num_screens = screens;
        }

        self.final_offset = target_offset;

        if self.animating {
            if anim_scale <= 0.0 {
                self.current_offset = self.final_offset;
                self.animating = false;
            } else {
                let dur = (Self::ANIMATION_DURATION * f64::from(anim_scale)).max(1e-6);
                let elapsed = (now - self.anim_start_time).max(0.0);
                let t0 = (elapsed / dur).clamp(0.0, 1.0) as f32;
                let t1 = deaccel_1_5(t0);
                self.current_offset =
                    self.anim_start_offset + (self.final_offset - self.anim_start_offset) * t1;
                if elapsed >= dur {
                    self.current_offset = self.final_offset;
                    self.animating = false;
                }
            }
        } else {
            self.current_offset = self.final_offset;
        }

        (self.current_offset, self.x_step)
    }

    /// Apply an explicit external D-Bus `SetOffsets` update.
    pub fn set_external_offset(&mut self, x_offset: f32, x_step: f32) {
        if x_offset.is_finite() {
            let clamped = x_offset.clamp(0.0, 1.0);
            self.current_offset = clamped;
            self.final_offset = clamped;
        }
        if x_step.is_finite() && x_step >= 0.0 {
            self.x_step = x_step.clamp(0.0, 1.0);
        }
        self.animating = false;
        self.external_override = true;
    }

    /// Clear any external D-Bus offset override so workspace scrolling drives parallax again.
    pub fn clear_external_override(&mut self) {
        self.external_override = false;
    }

    pub fn jump_to_final(&mut self) {
        self.current_offset = self.final_offset;
        self.animating = false;
    }

    pub fn current_offset(&self) -> f32 {
        self.current_offset
    }

    pub fn x_step(&self) -> f32 {
        self.x_step
    }

    pub fn is_animating(&self) -> bool {
        self.animating
    }
}

/// Faithful Rust port of AOSP 13 `DepthController.java`.
///
/// Maps continuous launcher/system depth `depth ∈ [0.0, 1.0]` (`0.0` = Home at rest / zoomed in
/// slightly for parallax headroom, `1.0` = Overview, App Drawer, Notification Shade, or App Open /
/// zoomed out) to wallpaper scale `1.0 + (1.0 - depth) * 0.08` and a subtle protective scrim alpha.
#[derive(Clone, Debug, Default)]
pub struct WallpaperDepthController {
    depth: f32,
    external_zoom: Option<f32>,
}

impl WallpaperDepthController {
    /// Maximum additional wallpaper zoom at rest (`depth == 0.0` -> `1.08x`).
    pub const MAX_ZOOM_BONUS: f32 = 0.08;
    /// Subtle darkening scrim alpha at full depth (`depth == 1.0`).
    pub const MAX_SCRIM_ALPHA: f32 = 0.16;

    pub fn new() -> Self {
        Self::default()
    }

    /// Quantize depth into `1/256` steps (matching AOSP `DepthController.setDepth`) to avoid
    /// imperceptible GPU/IPC thrashing. Returns `true` if the quantized depth changed.
    pub fn set_depth(&mut self, depth: f32) -> bool {
        let clamped = if depth.is_finite() {
            depth.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let quantized = ((clamped * 256.0).round() as i32 as f32 / 256.0).clamp(0.0, 1.0);
        if (self.depth - quantized).abs() < f32::EPSILON {
            return false;
        }
        self.depth = quantized;
        true
    }

    /// Set or clear an explicit external D-Bus `SetZoomOut` depth override.
    pub fn set_external_zoom(&mut self, zoom: Option<f32>) {
        self.external_zoom = zoom
            .filter(|z| z.is_finite())
            .map(|z| ((z.clamp(0.0, 1.0) * 256.0).round() as i32 as f32 / 256.0).clamp(0.0, 1.0));
    }

    /// Current effective depth `∈ [0.0, 1.0]`.
    pub fn depth(&self) -> f32 {
        match self.external_zoom {
            Some(ext) => self.depth.max(ext),
            None => self.depth,
        }
    }

    /// Wallpaper scale factor: `1.0 + (1.0 - depth) * 0.08`, or `1.0` when reduced motion /
    /// `anim_scale <= 0.0` is active.
    pub fn zoom_scale(&self, anim_scale: f32) -> f32 {
        if anim_scale <= 0.0 {
            1.0
        } else {
            1.0 + (1.0 - self.depth()) * Self::MAX_ZOOM_BONUS
        }
    }

    /// Subtle depth scrim alpha (`0.0` at Home rest, up to `MAX_SCRIM_ALPHA` at `depth == 1.0`).
    pub fn scrim_alpha(&self) -> f32 {
        (self.depth() * Self::MAX_SCRIM_ALPHA).clamp(0.0, Self::MAX_SCRIM_ALPHA)
    }
}

/// Decode a `file://` URI (with `%XX` percent-decoding) or plain absolute path into a `PathBuf`.
pub fn decode_file_uri_or_path(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix("file://") {
        // Strip optional `localhost` authority: `file://localhost/path` -> `/path`
        let path_part = rest.strip_prefix("localhost").unwrap_or(rest);
        if !path_part.starts_with('/') {
            return None;
        }
        let decoded = percent_decode_utf8(path_part);
        Some(PathBuf::from(decoded))
    } else if trimmed.starts_with('/') {
        Some(PathBuf::from(trimmed))
    } else {
        None
    }
}

fn percent_decode_utf8(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_nibble(bytes[i + 1]), hex_nibble(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Format `WallpaperColorsInfo` as a clean `key=value` string for `GetWallpaperColors`.
pub fn format_wallpaper_colors_conf(colors: &WallpaperColorsInfo) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "primary={}\n",
        WallpaperColorsInfo::format_hex(colors.primary)
    ));
    out.push_str(&format!(
        "secondary={}\n",
        colors
            .secondary
            .map_or(String::new(), WallpaperColorsInfo::format_hex)
    ));
    out.push_str(&format!(
        "tertiary={}\n",
        colors
            .tertiary
            .map_or(String::new(), WallpaperColorsInfo::format_hex)
    ));
    let seeds_csv: Vec<String> = colors
        .seeds
        .iter()
        .copied()
        .map(WallpaperColorsInfo::format_hex)
        .collect();
    out.push_str(&format!("seeds={}\n", seeds_csv.join(",")));
    out.push_str(&format!(
        "supports_dark_text={}\n",
        colors.supports_dark_text
    ));
    out.push_str(&format!(
        "supports_dark_theme={}\n",
        colors.supports_dark_theme
    ));
    out.push_str(&format!("hints={}\n", colors.hints_bitmask()));
    out
}

/// Format discovered live wallpapers as newline-delimited TSV:
/// `id\tname\tdescription\tauthor\tsupports_lock`.
pub fn format_live_wallpapers_tsv(items: &[spectre_sdk::wallpaper::LiveWallpaperInfo]) -> String {
    let clean = |s: &str| s.replace(['\t', '\r', '\n'], " ");
    let mut out = String::new();
    for item in items {
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\n",
            clean(&item.id),
            clean(&item.name),
            clean(&item.description),
            clean(&item.author),
            item.supports_lock,
        ));
    }
    out
}

// =============================================================================
// NATIVE D-BUS WALLPAPER SERVICE & LIVE WALLPAPER HOST (`#[cfg(feature = "compositor")]`)
// =============================================================================

#[cfg(feature = "compositor")]
mod native {
    use super::*;
    use crate::notifications::sdbus::*;
    use crate::wallpaper::PRESETS;
    use spectre_sdk::wallpaper::{
        EngineRuntimeState, HINT_SUPPORTS_DARK_TEXT, HINT_SUPPORTS_DARK_THEME, WallpaperState,
        discover_live_wallpapers,
    };
    use std::collections::VecDeque;
    use std::ffi::{CStr, CString, c_char, c_int, c_void};
    use std::os::unix::io::RawFd;
    use std::path::Path;
    use std::process::{Child, Command, Stdio};
    use std::ptr;
    use std::time::{Duration, Instant};

    const INTROSPECT_XML: &str = r#"<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node name="/org/spectreos/Wallpaper1">
  <interface name="org.freedesktop.DBus.Introspectable">
    <method name="Introspect">
      <arg name="xml_data" type="s" direction="out"/>
    </method>
  </interface>
  <interface name="org.freedesktop.DBus.Properties">
    <method name="Get">
      <arg name="interface_name" type="s" direction="in"/>
      <arg name="property_name" type="s" direction="in"/>
      <arg name="value" type="v" direction="out"/>
    </method>
    <method name="GetAll">
      <arg name="interface_name" type="s" direction="in"/>
      <arg name="properties" type="a{sv}" direction="out"/>
    </method>
  </interface>
  <interface name="org.spectreos.Wallpaper1">
    <method name="GetState">
      <arg name="state_conf" type="s" direction="out"/>
    </method>
    <method name="SetStaticWallpaper">
      <arg name="path" type="s" direction="in"/>
      <arg name="destination" type="s" direction="in"/>
      <arg name="crop_x" type="d" direction="in"/>
      <arg name="crop_y" type="d" direction="in"/>
      <arg name="crop_w" type="d" direction="in"/>
      <arg name="crop_h" type="d" direction="in"/>
      <arg name="parallax" type="b" direction="in"/>
      <arg name="ok" type="b" direction="out"/>
    </method>
    <method name="SetPresetWallpaper">
      <arg name="index" type="u" direction="in"/>
      <arg name="destination" type="s" direction="in"/>
      <arg name="ok" type="b" direction="out"/>
    </method>
    <method name="SetLiveWallpaper">
      <arg name="id" type="s" direction="in"/>
      <arg name="destination" type="s" direction="in"/>
      <arg name="ok" type="b" direction="out"/>
    </method>
    <method name="ClearWallpaper">
      <arg name="destination" type="s" direction="in"/>
      <arg name="ok" type="b" direction="out"/>
    </method>
    <method name="ListLiveWallpapers">
      <arg name="entries_tsv" type="s" direction="out"/>
    </method>
    <method name="GetWallpaperColors">
      <arg name="destination" type="s" direction="in"/>
      <arg name="colors_conf" type="s" direction="out"/>
    </method>
    <method name="GetDimensions">
      <arg name="width" type="u" direction="out"/>
      <arg name="height" type="u" direction="out"/>
    </method>
    <method name="SetOffsets">
      <arg name="x_offset" type="d" direction="in"/>
      <arg name="y_offset" type="d" direction="in"/>
      <arg name="x_step" type="d" direction="in"/>
    </method>
    <method name="SetWallpaperOffsets">
      <arg name="x_offset" type="d" direction="in"/>
      <arg name="y_offset" type="d" direction="in"/>
      <arg name="x_step" type="d" direction="in"/>
    </method>
    <method name="SetZoomOut">
      <arg name="zoom" type="d" direction="in"/>
    </method>
    <method name="SetWallpaperZoomOut">
      <arg name="zoom" type="d" direction="in"/>
    </method>
    <method name="ReportLiveColors">
      <arg name="primary_hex" type="s" direction="in"/>
      <arg name="seeds_csv" type="s" direction="in"/>
      <arg name="hints" type="u" direction="in"/>
    </method>
    <method name="SetWallpaperURI">
      <arg name="parent_window" type="s" direction="in"/>
      <arg name="uri" type="s" direction="in"/>
      <arg name="destination" type="s" direction="in"/>
      <arg name="show_preview" type="b" direction="in"/>
      <arg name="ok" type="b" direction="out"/>
    </method>
    <property name="Revision" type="t" access="read"/>
    <property name="HomeEntry" type="s" access="read"/>
    <property name="LockEntry" type="s" access="read"/>
    <property name="Dimensions" type="(uu)" access="read"/>
    <signal name="WallpaperChanged">
      <arg name="destination" type="s"/>
      <arg name="entry" type="s"/>
      <arg name="revision" type="t"/>
    </signal>
    <signal name="ColorsChanged">
      <arg name="destination" type="s"/>
      <arg name="primary_hex" type="s"/>
      <arg name="seeds_csv" type="s"/>
      <arg name="hints" type="u"/>
    </signal>
  </interface>
  <interface name="org.spectreos.WallpaperEngine1">
    <signal name="StateChanged">
      <arg name="visible" type="b"/>
      <arg name="locked" type="b"/>
      <arg name="x_offset" type="d"/>
      <arg name="y_offset" type="d"/>
      <arg name="x_step" type="d"/>
      <arg name="zoom_out" type="d"/>
      <arg name="dark_mode" type="b"/>
    </signal>
    <signal name="TapCommand">
      <arg name="x" type="d"/>
      <arg name="y" type="d"/>
    </signal>
  </interface>
</node>
"#;

    struct SharedState {
        bus: *mut SdBus,
        snapshot: WallpaperState,
        events: VecDeque<WallpaperServiceEvent>,
    }

    unsafe fn read_string(m: *mut SdBusMessage) -> Option<String> {
        let mut p: *const c_char = ptr::null();
        let r = unsafe {
            sd_bus_message_read_basic(m, b's' as c_char, (&mut p as *mut *const c_char).cast())
        };
        if r <= 0 {
            return None;
        }
        if p.is_null() {
            return Some(String::new());
        }
        Some(unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
    }

    unsafe fn read_u32(m: *mut SdBusMessage) -> Option<u32> {
        let mut v: u32 = 0;
        let r =
            unsafe { sd_bus_message_read_basic(m, b'u' as c_char, (&mut v as *mut u32).cast()) };
        (r > 0).then_some(v)
    }

    unsafe fn read_f64(m: *mut SdBusMessage) -> Option<f64> {
        let mut v: f64 = 0.0;
        let r =
            unsafe { sd_bus_message_read_basic(m, b'd' as c_char, (&mut v as *mut f64).cast()) };
        (r > 0).then_some(v)
    }

    unsafe fn read_bool(m: *mut SdBusMessage) -> Option<bool> {
        let mut v: c_int = 0;
        let r =
            unsafe { sd_bus_message_read_basic(m, b'b' as c_char, (&mut v as *mut c_int).cast()) };
        (r > 0).then_some(v != 0)
    }

    unsafe fn send_empty_return(bus: *mut SdBus, call: *mut SdBusMessage) {
        let mut reply: *mut SdBusMessage = ptr::null_mut();
        if unsafe { sd_bus_message_new_method_return(call, &mut reply) } >= 0 && !reply.is_null() {
            unsafe {
                sd_bus_send(bus, reply, ptr::null_mut());
                sd_bus_message_unref(reply);
            }
        }
    }

    unsafe fn send_string_return(bus: *mut SdBus, call: *mut SdBusMessage, value: &str) {
        let mut reply: *mut SdBusMessage = ptr::null_mut();
        if unsafe { sd_bus_message_new_method_return(call, &mut reply) } >= 0 && !reply.is_null() {
            if let Ok(cval) = CString::new(value) {
                unsafe {
                    sd_bus_message_append_basic(reply, b's' as c_char, cval.as_ptr().cast());
                    sd_bus_send(bus, reply, ptr::null_mut());
                }
            }
            unsafe { sd_bus_message_unref(reply) };
        }
    }

    unsafe fn send_bool_return(bus: *mut SdBus, call: *mut SdBusMessage, value: bool) {
        let mut reply: *mut SdBusMessage = ptr::null_mut();
        if unsafe { sd_bus_message_new_method_return(call, &mut reply) } >= 0 && !reply.is_null() {
            let v: c_int = if value { 1 } else { 0 };
            unsafe {
                sd_bus_message_append_basic(reply, b'b' as c_char, (&v as *const c_int).cast());
                sd_bus_send(bus, reply, ptr::null_mut());
                sd_bus_message_unref(reply);
            }
        }
    }

    unsafe fn send_error(bus: *mut SdBus, call: *mut SdBusMessage, name: &CStr, msg: &CStr) {
        let err = SdBusError {
            name: name.as_ptr(),
            message: msg.as_ptr(),
            _need_free: 0,
        };
        let mut reply: *mut SdBusMessage = ptr::null_mut();
        if unsafe { sd_bus_message_new_method_error(call, &mut reply, &err) } >= 0
            && !reply.is_null()
        {
            unsafe {
                sd_bus_send(bus, reply, ptr::null_mut());
                sd_bus_message_unref(reply);
            }
        }
    }

    unsafe fn append_property_variant(
        reply: *mut SdBusMessage,
        snapshot: &WallpaperState,
        prop: &str,
    ) -> bool {
        match prop {
            "Revision" => {
                if unsafe { sd_bus_message_open_container(reply, b'v' as c_char, c"t".as_ptr()) }
                    < 0
                {
                    return false;
                }
                let rev = snapshot.revision;
                unsafe {
                    sd_bus_message_append_basic(reply, b't' as c_char, (&rev as *const u64).cast());
                    sd_bus_message_close_container(reply);
                }
                true
            }
            "HomeEntry" => {
                let entry = snapshot.home.to_entry();
                let Ok(centry) = CString::new(entry) else {
                    return false;
                };
                if unsafe { sd_bus_message_open_container(reply, b'v' as c_char, c"s".as_ptr()) }
                    < 0
                {
                    return false;
                }
                unsafe {
                    sd_bus_message_append_basic(reply, b's' as c_char, centry.as_ptr().cast());
                    sd_bus_message_close_container(reply);
                }
                true
            }
            "LockEntry" => {
                let entry = snapshot.lock.to_entry();
                let Ok(centry) = CString::new(entry) else {
                    return false;
                };
                if unsafe { sd_bus_message_open_container(reply, b'v' as c_char, c"s".as_ptr()) }
                    < 0
                {
                    return false;
                }
                unsafe {
                    sd_bus_message_append_basic(reply, b's' as c_char, centry.as_ptr().cast());
                    sd_bus_message_close_container(reply);
                }
                true
            }
            "Dimensions" => {
                if unsafe { sd_bus_message_open_container(reply, b'v' as c_char, c"(uu)".as_ptr()) }
                    < 0
                {
                    return false;
                }
                if unsafe { sd_bus_message_open_container(reply, b'r' as c_char, c"uu".as_ptr()) }
                    < 0
                {
                    unsafe { sd_bus_message_close_container(reply) };
                    return false;
                }
                let w = snapshot.dimensions[0];
                let h = snapshot.dimensions[1];
                unsafe {
                    sd_bus_message_append_basic(reply, b'u' as c_char, (&w as *const u32).cast());
                    sd_bus_message_append_basic(reply, b'u' as c_char, (&h as *const u32).cast());
                    sd_bus_message_close_container(reply);
                    sd_bus_message_close_container(reply);
                }
                true
            }
            _ => false,
        }
    }

    unsafe extern "C" fn handle_wallpaper_message(
        m: *mut SdBusMessage,
        userdata: *mut c_void,
        _ret_error: *mut SdBusError,
    ) -> c_int {
        if m.is_null() || userdata.is_null() {
            return 0;
        }
        let state = unsafe { &mut *userdata.cast::<SharedState>() };
        let bus = state.bus;

        // 1. org.freedesktop.DBus.Introspectable.Introspect
        if unsafe {
            sd_bus_message_is_method_call(
                m,
                c"org.freedesktop.DBus.Introspectable".as_ptr(),
                c"Introspect".as_ptr(),
            )
        } > 0
        {
            unsafe { send_string_return(bus, m, INTROSPECT_XML) };
            return 1;
        }

        // 2. org.freedesktop.DBus.Properties.Get(ss) -> v
        if unsafe {
            sd_bus_message_is_method_call(
                m,
                c"org.freedesktop.DBus.Properties".as_ptr(),
                c"Get".as_ptr(),
            )
        } > 0
        {
            let Some(iface) = (unsafe { read_string(m) }) else {
                unsafe {
                    send_error(
                        bus,
                        m,
                        c"org.freedesktop.DBus.Error.InvalidArgs",
                        c"Expected interface name",
                    );
                }
                return 1;
            };
            let Some(prop) = (unsafe { read_string(m) }) else {
                unsafe {
                    send_error(
                        bus,
                        m,
                        c"org.freedesktop.DBus.Error.InvalidArgs",
                        c"Expected property name",
                    );
                }
                return 1;
            };
            if !iface.is_empty() && iface != "org.spectreos.Wallpaper1" {
                unsafe {
                    send_error(
                        bus,
                        m,
                        c"org.freedesktop.DBus.Error.UnknownInterface",
                        c"Unknown interface",
                    );
                }
                return 1;
            }
            let mut reply: *mut SdBusMessage = ptr::null_mut();
            if unsafe { sd_bus_message_new_method_return(m, &mut reply) } >= 0 && !reply.is_null() {
                if unsafe { append_property_variant(reply, &state.snapshot, &prop) } {
                    unsafe {
                        sd_bus_send(bus, reply, ptr::null_mut());
                        sd_bus_message_unref(reply);
                    }
                } else {
                    unsafe {
                        sd_bus_message_unref(reply);
                        send_error(
                            bus,
                            m,
                            c"org.freedesktop.DBus.Error.UnknownProperty",
                            c"Unknown property",
                        );
                    }
                }
            }
            return 1;
        }

        // 3. org.freedesktop.DBus.Properties.GetAll(s) -> a{sv}
        if unsafe {
            sd_bus_message_is_method_call(
                m,
                c"org.freedesktop.DBus.Properties".as_ptr(),
                c"GetAll".as_ptr(),
            )
        } > 0
        {
            let iface = unsafe { read_string(m) }.unwrap_or_default();
            let mut reply: *mut SdBusMessage = ptr::null_mut();
            if unsafe { sd_bus_message_new_method_return(m, &mut reply) } >= 0 && !reply.is_null() {
                unsafe {
                    if sd_bus_message_open_container(reply, b'a' as c_char, c"{sv}".as_ptr()) >= 0 {
                        if iface.is_empty() || iface == "org.spectreos.Wallpaper1" {
                            for (key_c, prop_name) in [
                                (c"Revision", "Revision"),
                                (c"HomeEntry", "HomeEntry"),
                                (c"LockEntry", "LockEntry"),
                                (c"Dimensions", "Dimensions"),
                            ] {
                                if sd_bus_message_open_container(
                                    reply,
                                    b'e' as c_char,
                                    c"sv".as_ptr(),
                                ) >= 0
                                {
                                    sd_bus_message_append_basic(
                                        reply,
                                        b's' as c_char,
                                        key_c.as_ptr().cast(),
                                    );
                                    append_property_variant(reply, &state.snapshot, prop_name);
                                    sd_bus_message_close_container(reply);
                                }
                            }
                        }
                        sd_bus_message_close_container(reply);
                    }
                    sd_bus_send(bus, reply, ptr::null_mut());
                    sd_bus_message_unref(reply);
                }
            }
            return 1;
        }

        // 4. org.spectreos.Wallpaper1.GetState() -> (s)
        if unsafe {
            sd_bus_message_is_method_call(
                m,
                c"org.spectreos.Wallpaper1".as_ptr(),
                c"GetState".as_ptr(),
            )
        } > 0
        {
            let conf = state.snapshot.to_conf();
            unsafe { send_string_return(bus, m, &conf) };
            return 1;
        }

        // 5. org.spectreos.Wallpaper1.SetStaticWallpaper(ssddddb) -> (b)
        if unsafe {
            sd_bus_message_is_method_call(
                m,
                c"org.spectreos.Wallpaper1".as_ptr(),
                c"SetStaticWallpaper".as_ptr(),
            )
        } > 0
        {
            let (
                Some(path_raw),
                Some(dest_str),
                Some(crop_x),
                Some(crop_y),
                Some(crop_w),
                Some(crop_h),
                Some(parallax),
            ) = (unsafe {
                (
                    read_string(m),
                    read_string(m),
                    read_f64(m),
                    read_f64(m),
                    read_f64(m),
                    read_f64(m),
                    read_bool(m),
                )
            })
            else {
                unsafe {
                    send_error(
                        bus,
                        m,
                        c"org.freedesktop.DBus.Error.InvalidArgs",
                        c"Expected (s path, s destination, d crop_x, d crop_y, d crop_w, d crop_h, b parallax)",
                    );
                }
                return 1;
            };
            let Some(destination) = WallpaperDestination::from_str(&dest_str) else {
                unsafe { send_bool_return(bus, m, false) };
                return 1;
            };
            let path =
                decode_file_uri_or_path(&path_raw).unwrap_or_else(|| PathBuf::from(&path_raw));
            if path.as_os_str().is_empty() {
                unsafe { send_bool_return(bus, m, false) };
                return 1;
            }
            let crop = CropHint::new(crop_x as f32, crop_y as f32, crop_w as f32, crop_h as f32);
            tracing::info!(
                "Wallpaper1.SetStaticWallpaper path='{}' dest={} crop={:?} parallax={parallax}",
                path.display(),
                destination,
                crop
            );
            state.events.push_back(WallpaperServiceEvent::SetStatic {
                path,
                destination,
                crop,
                parallax,
            });
            unsafe { send_bool_return(bus, m, true) };
            return 1;
        }

        // 6. org.spectreos.Wallpaper1.SetPresetWallpaper(us) -> (b)
        if unsafe {
            sd_bus_message_is_method_call(
                m,
                c"org.spectreos.Wallpaper1".as_ptr(),
                c"SetPresetWallpaper".as_ptr(),
            )
        } > 0
        {
            let (Some(index), Some(dest_str)) = (unsafe { (read_u32(m), read_string(m)) }) else {
                unsafe {
                    send_error(
                        bus,
                        m,
                        c"org.freedesktop.DBus.Error.InvalidArgs",
                        c"Expected (u index, s destination)",
                    );
                }
                return 1;
            };
            let Some(destination) = WallpaperDestination::from_str(&dest_str) else {
                unsafe { send_bool_return(bus, m, false) };
                return 1;
            };
            let idx = index as usize;
            if idx >= PRESETS.len() {
                unsafe { send_bool_return(bus, m, false) };
                return 1;
            }
            tracing::info!("Wallpaper1.SetPresetWallpaper index={idx} dest={destination}");
            state.events.push_back(WallpaperServiceEvent::SetPreset {
                index: idx,
                destination,
            });
            unsafe { send_bool_return(bus, m, true) };
            return 1;
        }

        // 7. org.spectreos.Wallpaper1.SetLiveWallpaper(ss) -> (b)
        if unsafe {
            sd_bus_message_is_method_call(
                m,
                c"org.spectreos.Wallpaper1".as_ptr(),
                c"SetLiveWallpaper".as_ptr(),
            )
        } > 0
        {
            let (Some(id), Some(dest_str)) = (unsafe { (read_string(m), read_string(m)) }) else {
                unsafe {
                    send_error(
                        bus,
                        m,
                        c"org.freedesktop.DBus.Error.InvalidArgs",
                        c"Expected (s id, s destination)",
                    );
                }
                return 1;
            };
            let Some(destination) = WallpaperDestination::from_str(&dest_str) else {
                unsafe { send_bool_return(bus, m, false) };
                return 1;
            };
            let trimmed = id.trim();
            if trimmed.is_empty() {
                unsafe { send_bool_return(bus, m, false) };
                return 1;
            }
            tracing::info!("Wallpaper1.SetLiveWallpaper id='{trimmed}' dest={destination}");
            state.events.push_back(WallpaperServiceEvent::SetLive {
                id: trimmed.to_string(),
                destination,
            });
            unsafe { send_bool_return(bus, m, true) };
            return 1;
        }

        // 8. org.spectreos.Wallpaper1.ClearWallpaper(s) -> (b)
        if unsafe {
            sd_bus_message_is_method_call(
                m,
                c"org.spectreos.Wallpaper1".as_ptr(),
                c"ClearWallpaper".as_ptr(),
            )
        } > 0
        {
            let Some(dest_str) = (unsafe { read_string(m) }) else {
                unsafe {
                    send_error(
                        bus,
                        m,
                        c"org.freedesktop.DBus.Error.InvalidArgs",
                        c"Expected (s destination)",
                    );
                }
                return 1;
            };
            let Some(destination) = WallpaperDestination::from_str(&dest_str) else {
                unsafe { send_bool_return(bus, m, false) };
                return 1;
            };
            tracing::info!("Wallpaper1.ClearWallpaper dest={destination}");
            state
                .events
                .push_back(WallpaperServiceEvent::Clear { destination });
            unsafe { send_bool_return(bus, m, true) };
            return 1;
        }

        // 9. org.spectreos.Wallpaper1.ListLiveWallpapers() -> (s)
        if unsafe {
            sd_bus_message_is_method_call(
                m,
                c"org.spectreos.Wallpaper1".as_ptr(),
                c"ListLiveWallpapers".as_ptr(),
            )
        } > 0
        {
            let live = discover_live_wallpapers();
            let tsv = format_live_wallpapers_tsv(&live);
            unsafe { send_string_return(bus, m, &tsv) };
            return 1;
        }

        // 10. org.spectreos.Wallpaper1.GetWallpaperColors(s destination) -> (s)
        if unsafe {
            sd_bus_message_is_method_call(
                m,
                c"org.spectreos.Wallpaper1".as_ptr(),
                c"GetWallpaperColors".as_ptr(),
            )
        } > 0
        {
            let dest_str = unsafe { read_string(m) }.unwrap_or_else(|| "home".into());
            let colors = match WallpaperDestination::from_str(&dest_str) {
                Some(WallpaperDestination::Lock) => &state.snapshot.lock_colors,
                _ => &state.snapshot.home_colors,
            };
            let body = format_wallpaper_colors_conf(colors);
            unsafe { send_string_return(bus, m, &body) };
            return 1;
        }

        // 11. org.spectreos.Wallpaper1.GetDimensions() -> (uu)
        if unsafe {
            sd_bus_message_is_method_call(
                m,
                c"org.spectreos.Wallpaper1".as_ptr(),
                c"GetDimensions".as_ptr(),
            )
        } > 0
        {
            let mut reply: *mut SdBusMessage = ptr::null_mut();
            if unsafe { sd_bus_message_new_method_return(m, &mut reply) } >= 0 && !reply.is_null() {
                let w = state.snapshot.dimensions[0];
                let h = state.snapshot.dimensions[1];
                unsafe {
                    sd_bus_message_append_basic(reply, b'u' as c_char, (&w as *const u32).cast());
                    sd_bus_message_append_basic(reply, b'u' as c_char, (&h as *const u32).cast());
                    sd_bus_send(bus, reply, ptr::null_mut());
                    sd_bus_message_unref(reply);
                }
            }
            return 1;
        }

        // 12. org.spectreos.Wallpaper1.SetOffsets(ddd) / SetWallpaperOffsets(ddd) -> ()
        if unsafe {
            sd_bus_message_is_method_call(
                m,
                c"org.spectreos.Wallpaper1".as_ptr(),
                c"SetOffsets".as_ptr(),
            ) > 0
                || sd_bus_message_is_method_call(
                    m,
                    c"org.spectreos.Wallpaper1".as_ptr(),
                    c"SetWallpaperOffsets".as_ptr(),
                ) > 0
        } {
            let (Some(x_offset), Some(y_offset), Some(x_step)) =
                (unsafe { (read_f64(m), read_f64(m), read_f64(m)) })
            else {
                unsafe {
                    send_error(
                        bus,
                        m,
                        c"org.freedesktop.DBus.Error.InvalidArgs",
                        c"Expected (d x_offset, d y_offset, d x_step)",
                    );
                }
                return 1;
            };
            state.events.push_back(WallpaperServiceEvent::SetOffsets {
                x_offset: x_offset as f32,
                y_offset: y_offset as f32,
                x_step: x_step as f32,
            });
            unsafe { send_empty_return(bus, m) };
            return 1;
        }

        // 13. org.spectreos.Wallpaper1.SetZoomOut(d) / SetWallpaperZoomOut(d) -> ()
        if unsafe {
            sd_bus_message_is_method_call(
                m,
                c"org.spectreos.Wallpaper1".as_ptr(),
                c"SetZoomOut".as_ptr(),
            ) > 0
                || sd_bus_message_is_method_call(
                    m,
                    c"org.spectreos.Wallpaper1".as_ptr(),
                    c"SetWallpaperZoomOut".as_ptr(),
                ) > 0
        } {
            let Some(zoom) = (unsafe { read_f64(m) }) else {
                unsafe {
                    send_error(
                        bus,
                        m,
                        c"org.freedesktop.DBus.Error.InvalidArgs",
                        c"Expected (d zoom)",
                    );
                }
                return 1;
            };
            state.events.push_back(WallpaperServiceEvent::SetZoomOut {
                zoom: (zoom as f32).clamp(0.0, 1.0),
            });
            unsafe { send_empty_return(bus, m) };
            return 1;
        }

        // 14. org.spectreos.Wallpaper1.ReportLiveColors:
        //     Accepts both compact `(s primary_hex, s seeds_csv, u hints)` and
        //     `spectre-sdk` `(s primary, s secondary, s tertiary, as seeds, b dark_text, b dark_theme)`.
        if unsafe {
            sd_bus_message_is_method_call(
                m,
                c"org.spectreos.Wallpaper1".as_ptr(),
                c"ReportLiveColors".as_ptr(),
            )
        } > 0
        {
            let sig_ptr = unsafe { sd_bus_message_get_signature(m, 1) };
            let sig = if sig_ptr.is_null() {
                ""
            } else {
                unsafe { CStr::from_ptr(sig_ptr) }.to_str().unwrap_or("")
            };
            let parsed = if sig == "sssasbb" {
                let primary_s = unsafe { read_string(m) }.unwrap_or_default();
                let secondary_s = unsafe { read_string(m) }.unwrap_or_default();
                let tertiary_s = unsafe { read_string(m) }.unwrap_or_default();
                let mut seeds = Vec::new();
                if unsafe { sd_bus_message_enter_container(m, b'a' as c_char, c"s".as_ptr()) } >= 0
                {
                    while let Some(s) = unsafe { read_string(m) } {
                        if let Some(rgb) = WallpaperColorsInfo::parse_hex(&s) {
                            seeds.push(rgb);
                        }
                    }
                    unsafe { sd_bus_message_exit_container(m) };
                }
                let dark_text = unsafe { read_bool(m) }.unwrap_or(false);
                let dark_theme = unsafe { read_bool(m) }.unwrap_or(false);
                WallpaperColorsInfo::parse_hex(&primary_s).map(|primary| {
                    if seeds.is_empty() {
                        seeds.push(primary);
                    }
                    WallpaperColorsInfo {
                        primary,
                        secondary: WallpaperColorsInfo::parse_hex(&secondary_s),
                        tertiary: WallpaperColorsInfo::parse_hex(&tertiary_s),
                        seeds,
                        supports_dark_text: dark_text,
                        supports_dark_theme: dark_theme,
                    }
                })
            } else {
                let primary_s = unsafe { read_string(m) }.unwrap_or_default();
                let seeds_csv = unsafe { read_string(m) }.unwrap_or_default();
                let hints = unsafe { read_u32(m) }.unwrap_or(0);
                WallpaperColorsInfo::parse_hex(&primary_s).map(|primary| {
                    let mut seeds: Vec<[u8; 3]> = seeds_csv
                        .split(',')
                        .filter(|p| !p.trim().is_empty())
                        .filter_map(WallpaperColorsInfo::parse_hex)
                        .collect();
                    if seeds.is_empty() {
                        seeds.push(primary);
                    }
                    let secondary = seeds.get(1).copied();
                    let tertiary = seeds.get(2).copied();
                    WallpaperColorsInfo {
                        primary,
                        secondary,
                        tertiary,
                        seeds,
                        supports_dark_text: (hints & HINT_SUPPORTS_DARK_TEXT) != 0,
                        supports_dark_theme: (hints & HINT_SUPPORTS_DARK_THEME) != 0,
                    }
                })
            };
            if let Some(colors) = parsed {
                state
                    .events
                    .push_back(WallpaperServiceEvent::ReportLiveColors { colors });
                unsafe { send_empty_return(bus, m) };
            } else {
                unsafe {
                    send_error(
                        bus,
                        m,
                        c"org.freedesktop.DBus.Error.InvalidArgs",
                        c"Invalid primary_hex color in ReportLiveColors",
                    );
                }
            }
            return 1;
        }

        // 15. org.spectreos.Wallpaper1.SetWallpaperURI(s parent_window, s uri, s destination, b show_preview) -> (b)
        //     (Freedesktop Portal Wallpaper bridge)
        if unsafe {
            sd_bus_message_is_method_call(
                m,
                c"org.spectreos.Wallpaper1".as_ptr(),
                c"SetWallpaperURI".as_ptr(),
            )
        } > 0
        {
            let (Some(_parent_window), Some(uri), Some(dest_str), Some(show_preview)) =
                (unsafe { (read_string(m), read_string(m), read_string(m), read_bool(m)) })
            else {
                unsafe {
                    send_error(
                        bus,
                        m,
                        c"org.freedesktop.DBus.Error.InvalidArgs",
                        c"Expected (s parent_window, s uri, s destination, b show_preview)",
                    );
                }
                return 1;
            };
            let destination =
                WallpaperDestination::from_str(&dest_str).unwrap_or(WallpaperDestination::Both);
            if uri.trim().is_empty() {
                unsafe { send_bool_return(bus, m, false) };
                return 1;
            }
            tracing::info!(
                "Wallpaper1.SetWallpaperURI uri='{uri}' dest={destination} show_preview={show_preview}"
            );
            if show_preview {
                state
                    .events
                    .push_back(WallpaperServiceEvent::PortalPreview {
                        path_or_uri: uri,
                        destination,
                    });
            } else if let Some(path) = decode_file_uri_or_path(&uri) {
                state.events.push_back(WallpaperServiceEvent::SetStatic {
                    path,
                    destination,
                    crop: CropHint::FULL,
                    parallax: false,
                });
            } else {
                state
                    .events
                    .push_back(WallpaperServiceEvent::PortalPreview {
                        path_or_uri: uri,
                        destination,
                    });
            }
            unsafe { send_bool_return(bus, m, true) };
            return 1;
        }

        // 16. Direct org.freedesktop.portal.Wallpaper.SetWallpaperURI(s parent, s uri, a{sv} opts) -> (b)
        if unsafe {
            sd_bus_message_is_method_call(
                m,
                c"org.freedesktop.portal.Wallpaper".as_ptr(),
                c"SetWallpaperURI".as_ptr(),
            )
        } > 0
        {
            let _parent = unsafe { read_string(m) }.unwrap_or_default();
            let Some(uri) = (unsafe { read_string(m) }) else {
                unsafe {
                    send_error(
                        bus,
                        m,
                        c"org.freedesktop.DBus.Error.InvalidArgs",
                        c"Expected URI string",
                    );
                }
                return 1;
            };
            let mut show_preview = true;
            let mut destination = WallpaperDestination::Both;
            if unsafe { sd_bus_message_enter_container(m, b'a' as c_char, c"{sv}".as_ptr()) } >= 0 {
                while unsafe { sd_bus_message_enter_container(m, b'e' as c_char, c"sv".as_ptr()) }
                    > 0
                {
                    let key = unsafe { read_string(m) }.unwrap_or_default();
                    let mut vtype: c_char = 0;
                    let mut contents: *const c_char = ptr::null();
                    if unsafe { sd_bus_message_peek_type(m, &mut vtype, &mut contents) } > 0
                        && vtype == b'v' as c_char
                        && !contents.is_null()
                    {
                        let sig = unsafe { CStr::from_ptr(contents) }.to_str().unwrap_or("");
                        if unsafe { sd_bus_message_enter_container(m, b'v' as c_char, contents) }
                            > 0
                        {
                            match (key.as_str(), sig) {
                                ("show-preview", "b") => {
                                    if let Some(b) = unsafe { read_bool(m) } {
                                        show_preview = b;
                                    }
                                }
                                ("set-on", "s") => {
                                    if let Some(s) = unsafe { read_string(m) }
                                        && let Some(d) = WallpaperDestination::from_str(&s)
                                    {
                                        destination = d;
                                    }
                                }
                                _ => {
                                    unsafe { sd_bus_message_skip(m, contents) };
                                }
                            }
                            unsafe { sd_bus_message_exit_container(m) };
                        }
                    } else {
                        unsafe { sd_bus_message_skip(m, c"v".as_ptr()) };
                    }
                    unsafe { sd_bus_message_exit_container(m) };
                }
                unsafe { sd_bus_message_exit_container(m) };
            }
            if show_preview {
                state
                    .events
                    .push_back(WallpaperServiceEvent::PortalPreview {
                        path_or_uri: uri,
                        destination,
                    });
            } else if let Some(path) = decode_file_uri_or_path(&uri) {
                state.events.push_back(WallpaperServiceEvent::SetStatic {
                    path,
                    destination,
                    crop: CropHint::FULL,
                    parallax: false,
                });
            } else {
                state
                    .events
                    .push_back(WallpaperServiceEvent::PortalPreview {
                        path_or_uri: uri,
                        destination,
                    });
            }
            unsafe { send_bool_return(bus, m, true) };
            return 1;
        }

        0
    }

    /// Live `org.spectreos.Wallpaper1` & `org.spectreos.WallpaperEngine1` D-Bus service owned by
    /// Wisp's compositor `calloop` event loop.
    pub struct WallpaperDaemon {
        bus: *mut SdBus,
        slot: *mut SdBusSlot,
        shared: Box<SharedState>,
        fd: RawFd,
    }

    impl WallpaperDaemon {
        /// Connect to the user session bus and claim `org.spectreos.Wallpaper1` at
        /// `/org/spectreos/Wallpaper1`.
        pub fn start(initial_snapshot: WallpaperState) -> Result<Self, String> {
            let mut bus: *mut SdBus = ptr::null_mut();
            let r = unsafe { sd_bus_open_user(&mut bus) };
            if r < 0 || bus.is_null() {
                return Err(format!("sd_bus_open_user failed: errno={}", -r));
            }

            let mut shared = Box::new(SharedState {
                bus,
                snapshot: initial_snapshot,
                events: VecDeque::new(),
            });

            let mut slot: *mut SdBusSlot = ptr::null_mut();
            let r_obj = unsafe {
                sd_bus_add_object(
                    bus,
                    &mut slot,
                    c"/org/spectreos/Wallpaper1".as_ptr(),
                    handle_wallpaper_message,
                    (&mut *shared as *mut SharedState).cast(),
                )
            };
            if r_obj < 0 {
                unsafe { sd_bus_flush_close_unref(bus) };
                return Err(format!("sd_bus_add_object failed: errno={}", -r_obj));
            }

            let r_name = unsafe {
                sd_bus_request_name(
                    bus,
                    c"org.spectreos.Wallpaper1".as_ptr(),
                    SD_BUS_NAME_REPLACE_EXISTING | SD_BUS_NAME_ALLOW_REPLACEMENT,
                )
            };
            if r_name < 0 {
                unsafe {
                    sd_bus_slot_unref(slot);
                    sd_bus_flush_close_unref(bus);
                }
                return Err(format!(
                    "sd_bus_request_name(org.spectreos.Wallpaper1) failed: errno={}",
                    -r_name
                ));
            }

            let fd = unsafe { sd_bus_get_fd(bus) };
            if fd < 0 {
                unsafe {
                    sd_bus_slot_unref(slot);
                    sd_bus_flush_close_unref(bus);
                }
                return Err(format!("sd_bus_get_fd failed: errno={}", -fd));
            }

            tracing::info!(
                "Claimed D-Bus service org.spectreos.Wallpaper1 at /org/spectreos/Wallpaper1 (fd={fd})"
            );
            Ok(Self {
                bus,
                slot,
                shared,
                fd,
            })
        }

        pub fn fd(&self) -> RawFd {
            self.fd
        }

        /// Process all pending D-Bus messages and return newly queued wallpaper service events.
        pub fn process(&mut self) -> Vec<WallpaperServiceEvent> {
            loop {
                let r = unsafe { sd_bus_process(self.bus, ptr::null_mut()) };
                if r <= 0 {
                    break;
                }
            }
            unsafe { sd_bus_flush(self.bus) };
            self.shared.events.drain(..).collect()
        }

        /// Update the live snapshot served by `GetState`, `GetWallpaperColors`, `GetDimensions`,
        /// and `org.freedesktop.DBus.Properties`.
        pub fn update_snapshot(&mut self, state: &WallpaperState) {
            self.shared.snapshot = state.clone();
        }

        /// Emit `org.spectreos.Wallpaper1.WallpaperChanged(s destination, s entry, t revision)`.
        pub fn emit_wallpaper_changed(
            &mut self,
            destination: WallpaperDestination,
            entry: &str,
            revision: u64,
        ) {
            let Ok(cdest) = CString::new(destination.as_str()) else {
                return;
            };
            let Ok(centry) = CString::new(entry) else {
                return;
            };
            let mut sig: *mut SdBusMessage = ptr::null_mut();
            unsafe {
                if sd_bus_message_new_signal(
                    self.bus,
                    &mut sig,
                    c"/org/spectreos/Wallpaper1".as_ptr(),
                    c"org.spectreos.Wallpaper1".as_ptr(),
                    c"WallpaperChanged".as_ptr(),
                ) >= 0
                    && !sig.is_null()
                {
                    sd_bus_message_append_basic(sig, b's' as c_char, cdest.as_ptr().cast());
                    sd_bus_message_append_basic(sig, b's' as c_char, centry.as_ptr().cast());
                    sd_bus_message_append_basic(
                        sig,
                        b't' as c_char,
                        (&revision as *const u64).cast(),
                    );
                    sd_bus_send(self.bus, sig, ptr::null_mut());
                    sd_bus_message_unref(sig);
                    sd_bus_flush(self.bus);
                }
            }
        }

        /// Emit `org.spectreos.Wallpaper1.ColorsChanged(s destination, s primary_hex, s seeds_csv, u hints)`.
        pub fn emit_colors_changed(
            &mut self,
            destination: WallpaperDestination,
            colors: &WallpaperColorsInfo,
        ) {
            let Ok(cdest) = CString::new(destination.as_str()) else {
                return;
            };
            let primary_hex = WallpaperColorsInfo::format_hex(colors.primary);
            let Ok(cprimary) = CString::new(primary_hex) else {
                return;
            };
            let seeds_csv: String = colors
                .seeds
                .iter()
                .copied()
                .map(WallpaperColorsInfo::format_hex)
                .collect::<Vec<_>>()
                .join(",");
            let Ok(cseeds) = CString::new(seeds_csv) else {
                return;
            };
            let hints = colors.hints_bitmask();
            let mut sig: *mut SdBusMessage = ptr::null_mut();
            unsafe {
                if sd_bus_message_new_signal(
                    self.bus,
                    &mut sig,
                    c"/org/spectreos/Wallpaper1".as_ptr(),
                    c"org.spectreos.Wallpaper1".as_ptr(),
                    c"ColorsChanged".as_ptr(),
                ) >= 0
                    && !sig.is_null()
                {
                    sd_bus_message_append_basic(sig, b's' as c_char, cdest.as_ptr().cast());
                    sd_bus_message_append_basic(sig, b's' as c_char, cprimary.as_ptr().cast());
                    sd_bus_message_append_basic(sig, b's' as c_char, cseeds.as_ptr().cast());
                    sd_bus_message_append_basic(sig, b'u' as c_char, (&hints as *const u32).cast());
                    sd_bus_send(self.bus, sig, ptr::null_mut());
                    sd_bus_message_unref(sig);
                    sd_bus_flush(self.bus);
                }
            }
        }

        /// Emit `org.spectreos.WallpaperEngine1.StateChanged(bbddddb)` on `/org/spectreos/Wallpaper1`.
        pub fn emit_engine_state(&mut self, engine: &EngineRuntimeState) {
            let visible: c_int = if engine.visible { 1 } else { 0 };
            let locked: c_int = if engine.locked { 1 } else { 0 };
            let x_offset = f64::from(engine.x_offset);
            let y_offset = f64::from(engine.y_offset);
            let x_step = f64::from(engine.x_step);
            let zoom_out = f64::from(engine.zoom_out);
            let dark_mode: c_int = if engine.dark_mode { 1 } else { 0 };

            let mut sig: *mut SdBusMessage = ptr::null_mut();
            unsafe {
                if sd_bus_message_new_signal(
                    self.bus,
                    &mut sig,
                    c"/org/spectreos/Wallpaper1".as_ptr(),
                    c"org.spectreos.WallpaperEngine1".as_ptr(),
                    c"StateChanged".as_ptr(),
                ) >= 0
                    && !sig.is_null()
                {
                    sd_bus_message_append_basic(
                        sig,
                        b'b' as c_char,
                        (&visible as *const c_int).cast(),
                    );
                    sd_bus_message_append_basic(
                        sig,
                        b'b' as c_char,
                        (&locked as *const c_int).cast(),
                    );
                    sd_bus_message_append_basic(
                        sig,
                        b'd' as c_char,
                        (&x_offset as *const f64).cast(),
                    );
                    sd_bus_message_append_basic(
                        sig,
                        b'd' as c_char,
                        (&y_offset as *const f64).cast(),
                    );
                    sd_bus_message_append_basic(
                        sig,
                        b'd' as c_char,
                        (&x_step as *const f64).cast(),
                    );
                    sd_bus_message_append_basic(
                        sig,
                        b'd' as c_char,
                        (&zoom_out as *const f64).cast(),
                    );
                    sd_bus_message_append_basic(
                        sig,
                        b'b' as c_char,
                        (&dark_mode as *const c_int).cast(),
                    );
                    sd_bus_send(self.bus, sig, ptr::null_mut());
                    sd_bus_message_unref(sig);
                    sd_bus_flush(self.bus);
                }
            }
        }

        /// Emit `org.spectreos.WallpaperEngine1.TapCommand(dd)` on `/org/spectreos/Wallpaper1`.
        pub fn emit_tap_command(&mut self, x: f64, y: f64) {
            let mut sig: *mut SdBusMessage = ptr::null_mut();
            unsafe {
                if sd_bus_message_new_signal(
                    self.bus,
                    &mut sig,
                    c"/org/spectreos/Wallpaper1".as_ptr(),
                    c"org.spectreos.WallpaperEngine1".as_ptr(),
                    c"TapCommand".as_ptr(),
                ) >= 0
                    && !sig.is_null()
                {
                    sd_bus_message_append_basic(sig, b'd' as c_char, (&x as *const f64).cast());
                    sd_bus_message_append_basic(sig, b'd' as c_char, (&y as *const f64).cast());
                    sd_bus_send(self.bus, sig, ptr::null_mut());
                    sd_bus_message_unref(sig);
                    sd_bus_flush(self.bus);
                }
            }
        }
    }

    impl Drop for WallpaperDaemon {
        fn drop(&mut self) {
            unsafe {
                if !self.slot.is_null() {
                    sd_bus_slot_unref(self.slot);
                }
                if !self.bus.is_null() {
                    sd_bus_flush_close_unref(self.bus);
                }
            }
        }
    }

    /// Process supervisor and atomic runtime state publisher for the active live wallpaper engine.
    pub struct LiveWallpaperHost {
        active_id: Option<String>,
        child: Option<Child>,
        last_saved_state: Option<EngineRuntimeState>,
        last_save_at: Option<Instant>,
    }

    impl Default for LiveWallpaperHost {
        fn default() -> Self {
            Self::new()
        }
    }

    impl LiveWallpaperHost {
        pub fn new() -> Self {
            Self {
                active_id: None,
                child: None,
                last_saved_state: None,
                last_save_at: None,
            }
        }

        pub fn active_id(&self) -> Option<&str> {
            self.active_id.as_deref()
        }

        /// Reap an exited child process if it terminated on its own.
        pub fn poll_child(&mut self) -> bool {
            if let Some(child) = self.child.as_mut() {
                match child.try_wait() {
                    Ok(None) => return true,
                    Ok(Some(status)) => {
                        tracing::warn!(
                            "Live wallpaper engine '{}' exited with {status}",
                            self.active_id.as_deref().unwrap_or("<unknown>")
                        );
                        self.child = None;
                        return false;
                    }
                    Err(err) => {
                        tracing::warn!("Failed to poll live wallpaper child: {err}");
                        self.child = None;
                        return false;
                    }
                }
            }
            false
        }

        /// Cleanly stop any running live wallpaper engine child process.
        pub fn stop(&mut self) {
            if let Some(mut child) = self.child.take() {
                let pid = child.id();
                unsafe {
                    libc::kill(pid as libc::pid_t, libc::SIGTERM);
                }
                let deadline = Instant::now() + Duration::from_millis(120);
                loop {
                    match child.try_wait() {
                        Ok(Some(_)) => break,
                        Ok(None) if Instant::now() < deadline => {
                            std::thread::sleep(Duration::from_millis(10));
                        }
                        _ => {
                            let _ = child.kill();
                            let _ = child.wait();
                            break;
                        }
                    }
                }
                tracing::info!(
                    "Stopped live wallpaper engine '{}' (pid={pid})",
                    self.active_id.as_deref().unwrap_or("<unknown>")
                );
            }
            self.active_id = None;
        }

        /// Ensure the requested live wallpaper ID is running (or stopped if `None`).
        /// Returns `true` if a process transition occurred.
        pub fn sync_target(
            &mut self,
            target_id: Option<&str>,
            wayland_display: &str,
            font_path: Option<&Path>,
        ) -> bool {
            let running = self.poll_child();
            if target_id == self.active_id.as_deref() && (target_id.is_none() || running) {
                return false;
            }

            self.stop();

            let Some(id) = target_id else {
                return true;
            };

            let discovered = discover_live_wallpapers();
            let Some(info) = discovered.into_iter().find(|entry| entry.id == id) else {
                tracing::warn!(
                    "Live wallpaper '{id}' not found in XDG spectreos/wallpapers/live directories"
                );
                self.active_id = Some(id.to_string());
                return false;
            };

            let argv = info.exec_argv();
            let Some((program, args)) = argv.split_first() else {
                tracing::warn!("Live wallpaper '{id}' has empty Exec= command");
                self.active_id = Some(id.to_string());
                return false;
            };

            let mut cmd = Command::new(program);
            cmd.args(args)
                .env("WAYLAND_DISPLAY", wayland_display)
                .env("XDG_SESSION_TYPE", "wayland")
                .env("SPECTRE_WALLPAPER_ID", id)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            if let Some(runtime_dir) = std::env::var_os("XDG_RUNTIME_DIR") {
                cmd.env("XDG_RUNTIME_DIR", runtime_dir);
            }
            if let Some(dbus_addr) = std::env::var_os("DBUS_SESSION_BUS_ADDRESS") {
                cmd.env("DBUS_SESSION_BUS_ADDRESS", dbus_addr);
            }
            if let Some(font) = font_path {
                cmd.env("BHOO_FONT", font);
            } else if let Some(font) = std::env::var_os("BHOO_FONT") {
                cmd.env("BHOO_FONT", font);
            }

            match cmd.spawn() {
                Ok(child) => {
                    let pid = child.id();
                    tracing::info!(
                        "Started live wallpaper '{}' ({id}) -> {program} (pid={pid})",
                        info.name
                    );
                    self.active_id = Some(id.to_string());
                    self.child = Some(child);
                    true
                }
                Err(err) => {
                    tracing::warn!("Failed to spawn live wallpaper '{id}' ({program}): {err}");
                    self.active_id = Some(id.to_string());
                    false
                }
            }
        }

        /// Atomically persist `EngineRuntimeState` whenever it changes meaningfully, throttled
        /// cleanly for continuous float streams to avoid disk spam.
        /// Returns `true` when an update was committed (useful to mirror over D-Bus signals).
        pub fn sync_runtime_state(&mut self, state: &EngineRuntimeState) -> bool {
            let should_write = match &self.last_saved_state {
                None => true,
                Some(prev) => {
                    let discrete_changed = prev.visible != state.visible
                        || prev.locked != state.locked
                        || prev.dark_mode != state.dark_mode
                        || prev.tap_seq != state.tap_seq
                        || prev.accent_rgb != state.accent_rgb;
                    if discrete_changed {
                        true
                    } else {
                        let float_delta = (prev.x_offset - state.x_offset)
                            .abs()
                            .max((prev.y_offset - state.y_offset).abs())
                            .max((prev.x_step - state.x_step).abs())
                            .max((prev.zoom_out - state.zoom_out).abs());
                        let settled_edge = (state.zoom_out == 0.0 && prev.zoom_out != 0.0)
                            || (state.zoom_out == 1.0 && prev.zoom_out != 1.0)
                            || (state.x_offset == 0.0 && prev.x_offset != 0.0)
                            || (state.x_offset == 1.0 && prev.x_offset != 1.0);
                        let throttle_ok = self
                            .last_save_at
                            .is_none_or(|t| t.elapsed() >= Duration::from_millis(32));
                        (float_delta > 0.002 && throttle_ok) || settled_edge
                    }
                }
            };
            if !should_write {
                return false;
            }
            if let Err(err) = state.save_runtime() {
                tracing::debug!("Skipping wallpaper-engine.conf write: {err}");
            }
            self.last_saved_state = Some(state.clone());
            self.last_save_at = Some(Instant::now());
            true
        }
    }

    impl Drop for LiveWallpaperHost {
        fn drop(&mut self) {
            self.stop();
        }
    }
}

#[cfg(feature = "compositor")]
pub use native::{LiveWallpaperHost, WallpaperDaemon};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offset_interpolator_matches_aosp13_parallax_and_rtl() {
        let mut ltr = WallpaperOffsetInterpolator::new(false);
        // Single screen stays pinned at 0.0 in LTR.
        let (off, step) = ltr.sync_with_scroll(0.5, 1, false, 0.0, 1.0);
        assert_eq!(off, 0.0);
        assert!((step - 1.0 / 3.0).abs() < 1e-5);

        // Two screens with static wallpaper still span MIN_PARALLAX_PAGE_SPAN (4) => 0..1/3.
        let mut ltr2 = WallpaperOffsetInterpolator::new(false);
        let (o0, step2) = ltr2.sync_with_scroll(0.0, 2, false, 0.0, 1.0);
        let (o1, _) = ltr2.sync_with_scroll(1.0, 2, false, 0.0, 1.0);
        assert!((o0 - 0.0).abs() < 1e-5);
        assert!((o1 - 1.0 / 3.0).abs() < 1e-5);
        assert!((step2 - 1.0 / 3.0).abs() < 1e-5);

        // Two screens with LIVE wallpaper span full 0.0..=1.0 range.
        let mut live = WallpaperOffsetInterpolator::new(false);
        let (lo0, lstep) = live.sync_with_scroll(0.0, 2, true, 0.0, 1.0);
        let (lo1, _) = live.sync_with_scroll(1.0, 2, true, 0.0, 1.0);
        assert!((lo0 - 0.0).abs() < 1e-5);
        assert!((lo1 - 1.0).abs() < 1e-5);
        assert!((lstep - 1.0).abs() < 1e-5);

        // RTL starts at 1.0 on page 0 and shifts leftward toward 1 - (span/denom).
        let mut rtl = WallpaperOffsetInterpolator::new(true);
        let (r0, _) = rtl.sync_with_scroll(0.0, 2, false, 0.0, 1.0);
        let (r1, _) = rtl.sync_with_scroll(1.0, 2, false, 0.0, 1.0);
        assert!((r0 - 1.0).abs() < 1e-5);
        assert!((r1 - 2.0 / 3.0).abs() < 1e-5);

        // Page count change animates over 250ms with DEACCEL_1_5 when anim_scale > 0.
        let mut anim = WallpaperOffsetInterpolator::new(false);
        anim.sync_with_scroll(1.0, 2, false, 1.0, 1.0);
        let (mid, _) = anim.sync_with_scroll(1.0, 5, false, 1.0, 1.0);
        assert!(anim.is_animating());
        assert!((mid - 1.0 / 3.0).abs() < 1e-5);
        let (half, _) = anim.sync_with_scroll(1.0, 5, false, 1.125, 1.0);
        // DEACCEL_1_5(0.5) = 1 - 0.5^3 = 0.875
        let expected_half = (1.0 / 3.0) + (1.0 - 1.0 / 3.0) * 0.875;
        assert!((half - expected_half).abs() < 1e-4);
        let (done, _) = anim.sync_with_scroll(1.0, 5, false, 1.26, 1.0);
        assert!(!anim.is_animating());
        assert!((done - 1.0).abs() < 1e-5);
    }

    #[test]
    fn depth_controller_scales_and_respects_reduced_motion() {
        let mut dc = WallpaperDepthController::new();
        assert_eq!(dc.depth(), 0.0);
        assert!((dc.zoom_scale(1.0) - 1.08).abs() < 1e-5);
        assert_eq!(dc.zoom_scale(0.0), 1.0);
        assert_eq!(dc.scrim_alpha(), 0.0);

        assert!(dc.set_depth(0.5));
        assert!(!dc.set_depth(0.5)); // quantized dedupe
        assert!((dc.zoom_scale(1.0) - 1.04).abs() < 1e-4);
        assert!(dc.scrim_alpha() > 0.0);

        assert!(dc.set_depth(1.0));
        assert!((dc.zoom_scale(1.0) - 1.0).abs() < 1e-5);
        assert!((dc.scrim_alpha() - WallpaperDepthController::MAX_SCRIM_ALPHA).abs() < 1e-5);
    }

    #[test]
    fn decodes_file_uris_with_percent_escapes() {
        assert_eq!(
            decode_file_uri_or_path("file:///home/spectre/My%20Photos/sunset%201.png"),
            Some(PathBuf::from("/home/spectre/My Photos/sunset 1.png"))
        );
        assert_eq!(
            decode_file_uri_or_path("file://localhost/tmp/wall.jpg"),
            Some(PathBuf::from("/tmp/wall.jpg"))
        );
        assert_eq!(
            decode_file_uri_or_path("/tmp/direct.png"),
            Some(PathBuf::from("/tmp/direct.png"))
        );
        assert_eq!(decode_file_uri_or_path("https://example.org/a.png"), None);
    }
}
