//! SpectreOS Wallpaper Service (`org.spectreos.Wallpaper1`), Live Wallpaper Engine
//! (`org.spectreos.WallpaperEngine1`), and Freedesktop Wallpaper Portal
//! (`org.freedesktop.portal.Wallpaper`) client & state helpers.

use crate::xdg;
use std::{
    collections::HashSet,
    fmt, fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    str::FromStr,
};

/// Session D-Bus well-known name for the SpectreOS Wallpaper Service.
pub const BUS_NAME: &str = "org.spectreos.Wallpaper1";
/// Session D-Bus object path for the SpectreOS Wallpaper Service.
pub const OBJECT_PATH: &str = "/org/spectreos/Wallpaper1";
/// Session D-Bus interface for wallpaper management.
pub const INTERFACE: &str = "org.spectreos.Wallpaper1";
/// Session D-Bus interface implemented by live wallpaper engine processes.
pub const ENGINE_INTERFACE: &str = "org.spectreos.WallpaperEngine1";

/// Freedesktop Desktop Portal well-known name.
pub const PORTAL_BUS_NAME: &str = "org.freedesktop.portal.Desktop";
/// Freedesktop Desktop Portal object path.
pub const PORTAL_OBJECT_PATH: &str = "/org/freedesktop/portal/desktop";
/// Freedesktop Wallpaper Portal interface (`SetWallpaperURI` / `SetWallpaperFile`).
pub const PORTAL_INTERFACE: &str = "org.freedesktop.portal.Wallpaper";

/// Android-compatible hint bit indicating dark text is legible over the wallpaper.
pub const HINT_SUPPORTS_DARK_TEXT: u32 = 1 << 0;
/// Android-compatible hint bit indicating dark theme pairs well with the wallpaper.
pub const HINT_SUPPORTS_DARK_THEME: u32 = 1 << 1;

const DEFAULT_PRIMARY_RGB: [u8; 3] = [115, 113, 136];

/// Target surface(s) for a wallpaper operation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WallpaperDestination {
    Home,
    Lock,
    #[default]
    Both,
}

impl WallpaperDestination {
    /// Canonical SpectreOS D-Bus / config destination string (`"home"`, `"lock"`, `"both"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Lock => "lock",
            Self::Both => "both",
        }
    }

    /// Freedesktop `org.freedesktop.portal.Wallpaper` `set-on` string
    /// (`"background"`, `"lockscreen"`, `"both"`).
    pub const fn as_portal_str(self) -> &'static str {
        match self {
            Self::Home => "background",
            Self::Lock => "lockscreen",
            Self::Both => "both",
        }
    }

    /// Parse destination string (`"home"`, `"lock"`, `"both"`, or Freedesktop aliases).
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "home" | "background" => Some(Self::Home),
            "lock" | "lockscreen" => Some(Self::Lock),
            "both" => Some(Self::Both),
            _ => None,
        }
    }
}

impl fmt::Display for WallpaperDestination {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for WallpaperDestination {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        WallpaperDestination::from_str(s).ok_or(())
    }
}

/// Normalized crop rectangle (`0.0..=1.0`) for a static wallpaper image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CropHint {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Default for CropHint {
    fn default() -> Self {
        Self::FULL
    }
}

impl CropHint {
    /// Full uncropped normalized frame `[0.0, 0.0, 1.0, 1.0]`.
    pub const FULL: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    };

    /// Construct a clamped normalized crop rectangle.
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
        .clamped()
    }

    /// Clamp coordinates into `[0.0, 1.0]` and ensure positive area within bounds.
    pub fn clamped(self) -> Self {
        let x = if self.x.is_finite() {
            self.x.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let y = if self.y.is_finite() {
            self.y.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let max_w = (1.0 - x).max(0.0);
        let max_h = (1.0 - y).max(0.0);
        let width = if self.width.is_finite() && self.width > 0.0 {
            self.width.clamp(0.0, max_w)
        } else {
            max_w
        };
        let height = if self.height.is_finite() && self.height > 0.0 {
            self.height.clamp(0.0, max_h)
        } else {
            max_h
        };
        if width <= 0.0 || height <= 0.0 {
            Self::FULL
        } else {
            Self {
                x,
                y,
                width,
                height,
            }
        }
    }

    /// Lossless comma-separated serialization `x,y,width,height`.
    pub fn to_csv(self) -> String {
        format!("{},{},{},{}", self.x, self.y, self.width, self.height)
    }

    /// Parse `x,y,width,height`.
    pub fn parse_csv(s: &str) -> Option<Self> {
        let mut parts = s.split(',').map(|p| p.trim().parse::<f32>().ok());
        let x = parts.next()??;
        let y = parts.next()??;
        let width = parts.next()??;
        let height = parts.next()??;
        if parts.next().is_some() {
            return None;
        }
        Some(
            Self {
                x,
                y,
                width,
                height,
            }
            .clamped(),
        )
    }
}

/// Active wallpaper target bound to Home or Lock screen.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum WallpaperTarget {
    Preset(usize),
    Static {
        path: String,
        crop: CropHint,
        parallax: bool,
    },
    Live {
        id: String,
    },
    #[default]
    Original,
}

impl WallpaperTarget {
    /// Format target tag (`preset:<idx>`, `static:<path>`, `live:<id>`, or `original`).
    pub fn to_entry(&self) -> String {
        match self {
            Self::Preset(idx) => format!("preset:{idx}"),
            Self::Static { path, .. } => format!("static:{}", sanitize_single_line(path)),
            Self::Live { id } => format!("live:{}", sanitize_single_line(id)),
            Self::Original => "original".into(),
        }
    }

    /// Parse a target tag (`preset:<idx>`, `static:<path>`, `live:<id>`, `original`,
    /// or legacy Wisp `photo-*.png` filenames).
    pub fn parse_entry(raw: &str) -> Self {
        let val = raw.trim();
        if let Some(rest) = val.strip_prefix("preset:")
            && let Ok(idx) = rest.trim().parse::<usize>()
        {
            return Self::Preset(idx);
        }
        if let Some(rest) = val.strip_prefix("static:")
            && !rest.is_empty()
        {
            return Self::Static {
                path: rest.to_string(),
                crop: CropHint::FULL,
                parallax: false,
            };
        }
        if let Some(rest) = val.strip_prefix("live:") {
            let id = rest.trim();
            if !id.is_empty() {
                return Self::Live { id: id.to_string() };
            }
        }
        if val.eq_ignore_ascii_case("original") {
            return Self::Original;
        }
        if is_legacy_photo_key(val) {
            return Self::Static {
                path: val.to_string(),
                crop: CropHint::FULL,
                parallax: false,
            };
        }
        Self::Original
    }
}

fn is_legacy_photo_key(val: &str) -> bool {
    val.starts_with("photo-")
        && val.ends_with(".png")
        && val
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-.".contains(&byte))
}

fn sanitize_single_line(s: &str) -> String {
    s.chars().filter(|&c| c != '\n' && c != '\r').collect()
}

/// Extracted Material You / Android 13 `WallpaperColors` summary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WallpaperColorsInfo {
    pub primary: [u8; 3],
    pub secondary: Option<[u8; 3]>,
    pub tertiary: Option<[u8; 3]>,
    pub seeds: Vec<[u8; 3]>,
    pub supports_dark_text: bool,
    pub supports_dark_theme: bool,
}

impl Default for WallpaperColorsInfo {
    fn default() -> Self {
        Self {
            primary: DEFAULT_PRIMARY_RGB,
            secondary: None,
            tertiary: None,
            seeds: Vec::new(),
            supports_dark_text: false,
            supports_dark_theme: true,
        }
    }
}

impl WallpaperColorsInfo {
    /// Format an RGB triplet as lowercase 6-digit hex (`rrggbb`).
    pub fn format_hex(rgb: [u8; 3]) -> String {
        format!("{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
    }

    /// Parse a 6-digit hex color string (with optional leading `#`).
    pub fn parse_hex(s: &str) -> Option<[u8; 3]> {
        let hex = s.trim().strip_prefix('#').unwrap_or(s.trim());
        if hex.len() != 6 {
            return None;
        }
        let value = u32::from_str_radix(hex, 16).ok()?;
        Some([
            ((value >> 16) & 0xff) as u8,
            ((value >> 8) & 0xff) as u8,
            (value & 0xff) as u8,
        ])
    }

    /// Combine Android-compatible legibility hint flags.
    pub const fn hints_bitmask(&self) -> u32 {
        let mut mask = 0;
        if self.supports_dark_text {
            mask |= HINT_SUPPORTS_DARK_TEXT;
        }
        if self.supports_dark_theme {
            mask |= HINT_SUPPORTS_DARK_THEME;
        }
        mask
    }

    fn write_prefixed(&self, out: &mut String, prefix: &str) {
        out.push_str(&format!(
            "{prefix}_primary={}\n",
            Self::format_hex(self.primary)
        ));
        out.push_str(&format!(
            "{prefix}_secondary={}\n",
            self.secondary.map_or(String::new(), Self::format_hex)
        ));
        out.push_str(&format!(
            "{prefix}_tertiary={}\n",
            self.tertiary.map_or(String::new(), Self::format_hex)
        ));
        let seeds: Vec<String> = self.seeds.iter().copied().map(Self::format_hex).collect();
        out.push_str(&format!("{prefix}_seeds={}\n", seeds.join(",")));
        out.push_str(&format!(
            "{prefix}_supports_dark_text={}\n",
            self.supports_dark_text
        ));
        out.push_str(&format!(
            "{prefix}_supports_dark_theme={}\n",
            self.supports_dark_theme
        ));
    }

    fn apply_prefixed_key(&mut self, suffix: &str, val: &str) {
        match suffix {
            "primary" => {
                if let Some(rgb) = Self::parse_hex(val) {
                    self.primary = rgb;
                }
            }
            "secondary" => {
                self.secondary = Self::parse_hex(val);
            }
            "tertiary" => {
                self.tertiary = Self::parse_hex(val);
            }
            "seeds" => {
                self.seeds = val
                    .split(',')
                    .filter(|part| !part.trim().is_empty())
                    .filter_map(Self::parse_hex)
                    .collect();
            }
            "supports_dark_text" => {
                self.supports_dark_text = parse_bool(val);
            }
            "supports_dark_theme" => {
                self.supports_dark_theme = parse_bool(val);
            }
            _ => {}
        }
    }
}

/// Complete snapshot of active SpectreOS wallpaper assignments, colors, and dimensions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WallpaperState {
    pub revision: u64,
    pub home: WallpaperTarget,
    pub lock: WallpaperTarget,
    pub home_colors: WallpaperColorsInfo,
    pub lock_colors: WallpaperColorsInfo,
    pub dimensions: [u32; 2],
}

impl WallpaperState {
    /// Atomic runtime state path (`$XDG_RUNTIME_DIR/wisp/wallpaper-state.conf`).
    pub fn runtime_state_path() -> Option<PathBuf> {
        xdg::runtime_dir().map(|d| d.join("wisp").join("wallpaper-state.conf"))
    }

    /// Legacy persistent Wisp wallpaper pointer (`$XDG_DATA_HOME/wisp/wallpapers/active`).
    pub fn legacy_active_path() -> Option<PathBuf> {
        xdg::data_home().map(|d| d.join("wisp").join("wallpapers").join("active"))
    }

    /// Lossless `key=value` serialization for `$XDG_RUNTIME_DIR/wisp/wallpaper-state.conf`.
    pub fn to_conf(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("revision={}\n", self.revision));
        out.push_str(&format!(
            "dimensions={}x{}\n",
            self.dimensions[0], self.dimensions[1]
        ));
        out.push_str(&format!("home={}\n", self.home.to_entry()));
        if let WallpaperTarget::Static { crop, parallax, .. } = &self.home {
            out.push_str(&format!("home_crop={}\n", crop.to_csv()));
            out.push_str(&format!("home_parallax={parallax}\n"));
        }
        out.push_str(&format!("lock={}\n", self.lock.to_entry()));
        if let WallpaperTarget::Static { crop, parallax, .. } = &self.lock {
            out.push_str(&format!("lock_crop={}\n", crop.to_csv()));
            out.push_str(&format!("lock_parallax={parallax}\n"));
        }
        self.home_colors.write_prefixed(&mut out, "home_colors");
        self.lock_colors.write_prefixed(&mut out, "lock_colors");
        out
    }

    /// Parse `wallpaper-state.conf` or legacy `$XDG_DATA_HOME/wisp/wallpapers/active`.
    pub fn parse(text: &str) -> Self {
        let mut state = Self::default();
        let mut home_crop: Option<CropHint> = None;
        let mut home_parallax: Option<bool> = None;
        let mut lock_crop: Option<CropHint> = None;
        let mut lock_parallax: Option<bool> = None;

        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            if let Some(suffix) = key.strip_prefix("home_colors_") {
                state.home_colors.apply_prefixed_key(suffix, val);
                continue;
            }
            if let Some(suffix) = key.strip_prefix("lock_colors_") {
                state.lock_colors.apply_prefixed_key(suffix, val);
                continue;
            }
            match key {
                "revision" => {
                    if let Ok(rev) = val.parse::<u64>() {
                        state.revision = rev;
                    }
                }
                "dimensions" => {
                    let parts = val
                        .split_once('x')
                        .or_else(|| val.split_once('X'))
                        .or_else(|| val.split_once(','));
                    if let Some((w, h)) = parts
                        && let (Ok(w), Ok(h)) = (w.trim().parse::<u32>(), h.trim().parse::<u32>())
                    {
                        state.dimensions = [w, h];
                    }
                }
                "home" => state.home = WallpaperTarget::parse_entry(val),
                "home_crop" => home_crop = CropHint::parse_csv(val),
                "home_parallax" => home_parallax = Some(parse_bool(val)),
                "lock" => state.lock = WallpaperTarget::parse_entry(val),
                "lock_crop" => lock_crop = CropHint::parse_csv(val),
                "lock_parallax" => lock_parallax = Some(parse_bool(val)),
                _ => {}
            }
        }

        if let WallpaperTarget::Static { crop, parallax, .. } = &mut state.home {
            if let Some(c) = home_crop {
                *crop = c;
            }
            if let Some(p) = home_parallax {
                *parallax = p;
            }
        }
        if let WallpaperTarget::Static { crop, parallax, .. } = &mut state.lock {
            if let Some(c) = lock_crop {
                *crop = c;
            }
            if let Some(p) = lock_parallax {
                *parallax = p;
            }
        }

        state
    }

    /// Resolve relative legacy `photo-*.png` entries against a wallpapers directory.
    pub fn resolve_legacy_paths(&mut self, wallpapers_dir: &Path) {
        for target in [&mut self.home, &mut self.lock] {
            if let WallpaperTarget::Static { path, .. } = target
                && is_legacy_photo_key(path)
            {
                *path = wallpapers_dir.join(&*path).to_string_lossy().into_owned();
            }
        }
    }

    /// Load state from an explicit file path.
    pub fn load_from(path: &Path) -> Option<Self> {
        fs::read_to_string(path).ok().map(|s| Self::parse(&s))
    }

    /// Load runtime wallpaper state from `$XDG_RUNTIME_DIR/wisp/wallpaper-state.conf`,
    /// falling back to legacy `$XDG_DATA_HOME/wisp/wallpapers/active`.
    pub fn load_runtime() -> Option<Self> {
        if let Some(path) = Self::runtime_state_path()
            && let Some(state) = Self::load_from(&path)
        {
            return Some(state);
        }
        if let Some(legacy) = Self::legacy_active_path()
            && let Some(mut state) = Self::load_from(&legacy)
        {
            if let Some(dir) = legacy.parent() {
                state.resolve_legacy_paths(dir);
            }
            return Some(state);
        }
        None
    }

    /// Atomically persist wallpaper state to `path` via a sibling `.conf.tmp` file.
    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        write_atomic(path, &self.to_conf())
    }

    /// Atomically persist wallpaper state to `$XDG_RUNTIME_DIR/wisp/wallpaper-state.conf`.
    pub fn save_runtime(&self) -> io::Result<()> {
        let path = Self::runtime_state_path().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "XDG_RUNTIME_DIR is unset; cannot locate wallpaper-state.conf",
            )
        })?;
        self.save_to(&path)
    }
}

/// Discovered SpectreOS Live Wallpaper plugin descriptor (`*.desktop`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveWallpaperInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub exec: String,
    pub settings_exec: Option<String>,
    pub thumbnail: Option<PathBuf>,
    pub supports_lock: bool,
    pub supports_ambient: bool,
    pub desktop_path: PathBuf,
}

impl LiveWallpaperInfo {
    /// Split `exec` into argv tokens, stripping Freedesktop `%` field codes.
    pub fn exec_argv(&self) -> Vec<String> {
        split_exec_argv(&self.exec)
    }

    /// Split optional `settings_exec` into argv tokens, stripping Freedesktop `%` field codes.
    pub fn settings_argv(&self) -> Option<Vec<String>> {
        self.settings_exec
            .as_deref()
            .map(split_exec_argv)
            .filter(|v| !v.is_empty())
    }
}

fn split_exec_argv(exec: &str) -> Vec<String> {
    exec.split_whitespace()
        .filter(|tok| !(tok.starts_with('%') && tok.len() == 2))
        .map(ToString::to_string)
        .collect()
}

fn resolve_thumbnail_path(desktop_path: &Path, raw: &str) -> PathBuf {
    let candidate = PathBuf::from(raw);
    if candidate.is_absolute() {
        candidate
    } else if let Some(parent) = desktop_path.parent()
        && !parent.as_os_str().is_empty()
    {
        parent.join(candidate)
    } else {
        candidate
    }
}

/// Parse a live wallpaper `.desktop` entry supporting `[SpectreOS Live Wallpaper]` and
/// `[Desktop Entry]` sections.
pub fn parse_live_wallpaper_desktop(
    id: impl Into<String>,
    path: impl Into<PathBuf>,
    text: &str,
) -> Option<LiveWallpaperInfo> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Section {
        None,
        DesktopEntry,
        LiveWallpaper,
    }

    let desktop_path = path.into();
    let mut section = Section::None;
    let mut saw_valid_section = false;
    let mut hidden = false;

    let mut name = String::new();
    let mut description = String::new();
    let mut description_explicit = false;
    let mut author = String::new();
    let mut exec = String::new();
    let mut settings_exec: Option<String> = None;
    let mut thumbnail: Option<PathBuf> = None;
    let mut icon_fallback: Option<PathBuf> = None;
    let mut supports_lock = true;
    let mut supports_ambient = false;

    // Track whether [SpectreOS Live Wallpaper] explicitly set a field so it takes precedence
    // over [Desktop Entry] regardless of section ordering in the file.
    let mut live_set_name = false;
    let mut live_set_desc = false;
    let mut live_set_exec = false;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = match line {
                "[SpectreOS Live Wallpaper]" => {
                    saw_valid_section = true;
                    Section::LiveWallpaper
                }
                "[Desktop Entry]" => {
                    saw_valid_section = true;
                    Section::DesktopEntry
                }
                _ => Section::None,
            };
            continue;
        }
        if section == Section::None {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        let is_live = section == Section::LiveWallpaper;

        match key {
            "Hidden" => {
                if parse_bool(val) {
                    hidden = true;
                }
            }
            "Name" => {
                if is_live || !live_set_name {
                    name = val.to_string();
                    if is_live {
                        live_set_name = true;
                    }
                }
            }
            "Description" => {
                if is_live || !live_set_desc {
                    description = val.to_string();
                    description_explicit = true;
                    if is_live {
                        live_set_desc = true;
                    }
                }
            }
            "Comment" => {
                if (is_live || !live_set_desc) && !description_explicit {
                    description = val.to_string();
                }
            }
            "Author" | "X-SpectreOS-Author" => {
                author = val.to_string();
            }
            "Exec" => {
                if is_live || !live_set_exec {
                    exec = val.to_string();
                    if is_live {
                        live_set_exec = true;
                    }
                }
            }
            "SettingsExec" | "X-SpectreOS-SettingsExec" => {
                settings_exec = (!val.is_empty()).then(|| val.to_string());
            }
            "Thumbnail" | "X-SpectreOS-Thumbnail" => {
                thumbnail = (!val.is_empty()).then(|| resolve_thumbnail_path(&desktop_path, val));
            }
            "Icon" => {
                if !val.is_empty() {
                    icon_fallback = Some(resolve_thumbnail_path(&desktop_path, val));
                }
            }
            "SupportsLock" | "X-SpectreOS-SupportsLock" => {
                supports_lock = parse_bool(val);
            }
            "SupportsAmbient" | "X-SpectreOS-SupportsAmbient" => {
                supports_ambient = parse_bool(val);
            }
            _ => {}
        }
    }

    if !saw_valid_section || hidden || name.is_empty() || exec.is_empty() {
        return None;
    }

    Some(LiveWallpaperInfo {
        id: id.into(),
        name,
        description,
        author,
        exec,
        settings_exec,
        thumbnail: thumbnail.or(icon_fallback),
        supports_lock,
        supports_ambient,
        desktop_path,
    })
}

/// Discover installed live wallpapers across `$XDG_DATA_HOME/spectreos/wallpapers/live/`
/// and `$XDG_DATA_DIRS/spectreos/wallpapers/live/` (first occurrence per ID wins).
pub fn discover_live_wallpapers() -> Vec<LiveWallpaperInfo> {
    let dirs: Vec<PathBuf> = xdg::data_dirs()
        .into_iter()
        .map(|d| d.join("spectreos").join("wallpapers").join("live"))
        .collect();
    discover_live_wallpapers_in_dirs(&dirs)
}

/// Discover live wallpaper `*.desktop` entries inside explicit directories
/// (first occurrence per wallpaper ID wins).
pub fn discover_live_wallpapers_in_dirs(dirs: &[PathBuf]) -> Vec<LiveWallpaperInfo> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("desktop"))
            .collect();
        paths.sort();
        for path in paths {
            let Some(id) = path.file_stem().map(|s| s.to_string_lossy().into_owned()) else {
                continue;
            };
            if id.is_empty() || seen.contains(&id) {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            if let Some(info) = parse_live_wallpaper_desktop(id.clone(), &path, &text) {
                seen.insert(id);
                out.push(info);
            }
        }
    }
    out.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    out
}

/// Shared runtime state exported by Wisp for live wallpaper engines
/// (`$XDG_RUNTIME_DIR/wisp/wallpaper-engine.conf`).
#[derive(Clone, Debug, PartialEq)]
pub struct EngineRuntimeState {
    pub visible: bool,
    pub locked: bool,
    pub x_offset: f32,
    pub y_offset: f32,
    pub x_step: f32,
    pub zoom_out: f32,
    pub dark_mode: bool,
    pub tap_seq: u64,
    pub tap_pos: [f32; 2],
    pub accent_rgb: [u8; 3],
}

impl Default for EngineRuntimeState {
    fn default() -> Self {
        Self {
            visible: true,
            locked: false,
            x_offset: 0.0,
            y_offset: 0.0,
            x_step: 0.0,
            zoom_out: 0.0,
            dark_mode: true,
            tap_seq: 0,
            tap_pos: [0.0, 0.0],
            accent_rgb: DEFAULT_PRIMARY_RGB,
        }
    }
}

impl EngineRuntimeState {
    /// Default runtime engine state path (`$XDG_RUNTIME_DIR/wisp/wallpaper-engine.conf`).
    pub fn runtime_state_path() -> Option<PathBuf> {
        xdg::runtime_dir().map(|d| d.join("wisp").join("wallpaper-engine.conf"))
    }

    /// Lossless `key=value` serialization.
    pub fn to_conf(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("visible={}\n", self.visible));
        out.push_str(&format!("locked={}\n", self.locked));
        out.push_str(&format!("x_offset={}\n", finite_or_zero(self.x_offset)));
        out.push_str(&format!("y_offset={}\n", finite_or_zero(self.y_offset)));
        out.push_str(&format!("x_step={}\n", finite_or_zero(self.x_step)));
        out.push_str(&format!("zoom_out={}\n", finite_or_zero(self.zoom_out)));
        out.push_str(&format!("dark_mode={}\n", self.dark_mode));
        out.push_str(&format!("tap_seq={}\n", self.tap_seq));
        out.push_str(&format!(
            "tap_pos={},{}\n",
            finite_or_zero(self.tap_pos[0]),
            finite_or_zero(self.tap_pos[1])
        ));
        out.push_str(&format!(
            "accent_rgb={}\n",
            WallpaperColorsInfo::format_hex(self.accent_rgb)
        ));
        out
    }

    /// Parse `wallpaper-engine.conf` text into `EngineRuntimeState`.
    pub fn parse(text: &str) -> Self {
        let mut state = Self::default();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            match key {
                "visible" => state.visible = parse_bool(val),
                "locked" => state.locked = parse_bool(val),
                "x_offset" => {
                    if let Ok(f) = val.parse::<f32>()
                        && f.is_finite()
                    {
                        state.x_offset = f;
                    }
                }
                "y_offset" => {
                    if let Ok(f) = val.parse::<f32>()
                        && f.is_finite()
                    {
                        state.y_offset = f;
                    }
                }
                "x_step" => {
                    if let Ok(f) = val.parse::<f32>()
                        && f.is_finite()
                    {
                        state.x_step = f;
                    }
                }
                "zoom_out" => {
                    if let Ok(f) = val.parse::<f32>()
                        && f.is_finite()
                    {
                        state.zoom_out = f;
                    }
                }
                "dark_mode" => state.dark_mode = parse_bool(val),
                "tap_seq" => {
                    if let Ok(seq) = val.parse::<u64>() {
                        state.tap_seq = seq;
                    }
                }
                "tap_pos" => {
                    if let Some((x, y)) = val.split_once(',')
                        && let (Ok(x), Ok(y)) = (x.trim().parse::<f32>(), y.trim().parse::<f32>())
                        && x.is_finite()
                        && y.is_finite()
                    {
                        state.tap_pos = [x, y];
                    }
                }
                "accent_rgb" => {
                    if let Some(rgb) = WallpaperColorsInfo::parse_hex(val) {
                        state.accent_rgb = rgb;
                    }
                }
                _ => {}
            }
        }
        state
    }

    /// Load runtime engine state from an explicit file path (falling back to defaults).
    pub fn load_from(path: &Path) -> Self {
        fs::read_to_string(path)
            .map(|s| Self::parse(&s))
            .unwrap_or_default()
    }

    /// Load runtime engine state from `$XDG_RUNTIME_DIR/wisp/wallpaper-engine.conf`.
    pub fn load_runtime() -> Self {
        Self::runtime_state_path()
            .map(|p| Self::load_from(&p))
            .unwrap_or_default()
    }

    /// Atomically write runtime engine state to `path` via sibling `.conf.tmp`.
    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        write_atomic(path, &self.to_conf())
    }

    /// Atomically write runtime engine state to `$XDG_RUNTIME_DIR/wisp/wallpaper-engine.conf`.
    pub fn save_runtime(&self) -> io::Result<()> {
        let path = Self::runtime_state_path().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "XDG_RUNTIME_DIR is unset; cannot locate wallpaper-engine.conf",
            )
        })?;
        self.save_to(&path)
    }
}

/// Session D-Bus client for `org.spectreos.Wallpaper1` and `org.freedesktop.portal.Wallpaper`.
#[derive(Clone, Copy, Debug, Default)]
pub struct WallpaperClient;

impl WallpaperClient {
    /// Query active wallpaper state via `org.spectreos.Wallpaper1.GetState`, falling back
    /// quickly to `$XDG_RUNTIME_DIR/wisp/wallpaper-state.conf` and
    /// `$XDG_DATA_HOME/wisp/wallpapers/active`.
    pub fn get_state() -> WallpaperState {
        if let Some(state) = query_dbus_state() {
            return state;
        }
        WallpaperState::load_runtime().unwrap_or_default()
    }

    /// Apply a static image wallpaper via `org.spectreos.Wallpaper1.SetStaticWallpaper`.
    pub fn set_static_wallpaper(
        path: &Path,
        dest: WallpaperDestination,
        crop: CropHint,
        parallax: bool,
    ) -> io::Result<()> {
        let path_str = path.to_str().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Wallpaper path must be valid UTF-8",
            )
        })?;
        let args = build_set_static_args(path_str, dest, crop, parallax);
        call_gdbus_checked(&args)
    }

    /// Apply a built-in preset wallpaper via `org.spectreos.Wallpaper1.SetPresetWallpaper`.
    pub fn set_preset_wallpaper(index: usize, dest: WallpaperDestination) -> io::Result<()> {
        let args = build_set_preset_args(index, dest);
        call_gdbus_checked(&args)
    }

    /// Apply a discovered live wallpaper by ID via `org.spectreos.Wallpaper1.SetLiveWallpaper`.
    pub fn set_live_wallpaper(id: &str, dest: WallpaperDestination) -> io::Result<()> {
        let args = build_set_live_args(id, dest);
        call_gdbus_checked(&args)
    }

    /// Clear wallpaper(s) back to default via `org.spectreos.Wallpaper1.ClearWallpaper`.
    pub fn clear_wallpaper(dest: WallpaperDestination) -> io::Result<()> {
        let args = build_clear_args(dest);
        call_gdbus_checked(&args)
    }

    /// Update workspace parallax scroll offsets (`x_offset`, `y_offset`, `x_step`).
    pub fn set_wallpaper_offsets(x_offset: f32, y_offset: f32, x_step: f32) -> io::Result<()> {
        let args = build_offsets_args(x_offset, y_offset, x_step);
        spawn_gdbus(&args)
    }

    /// Update overview / lock zoom-out depth factor (`0.0..=1.0`).
    pub fn set_wallpaper_zoom_out(zoom: f32) -> io::Result<()> {
        let args = build_zoom_out_args(zoom);
        spawn_gdbus(&args)
    }

    /// Report dynamic Material You colors from a running live wallpaper engine.
    pub fn report_live_colors(colors: &WallpaperColorsInfo) -> io::Result<()> {
        let args = build_report_live_colors_args(colors);
        spawn_gdbus(&args)
    }

    /// Request wallpaper update via Freedesktop `org.freedesktop.portal.Wallpaper.SetWallpaperURI`.
    pub fn notify_portal_uri(
        uri: &str,
        dest: WallpaperDestination,
        show_preview: bool,
    ) -> io::Result<()> {
        let args = build_portal_uri_args(uri, dest, show_preview);
        call_gdbus_checked(&args)
    }
}

fn parse_bool(val: &str) -> bool {
    val.eq_ignore_ascii_case("true") || val == "1"
}

fn finite_or_zero(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

fn write_atomic(path: &Path, content: &str) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("conf.tmp");
    if let Err(err) = fs::write(&tmp, content).and_then(|()| fs::rename(&tmp, path)) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}

/// Encode a UTF-8 string as a GVariant single-quoted literal for safe argv passing to `gdbus`.
fn gvariant_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

fn gvariant_double(v: f32) -> String {
    format!("{:.6}", finite_or_zero(v))
}

fn gvariant_bool(v: bool) -> String {
    if v { "true" } else { "false" }.into()
}

fn build_wallpaper_method_prefix(method: &str) -> Vec<String> {
    vec![
        "call".into(),
        "--session".into(),
        "--dest".into(),
        BUS_NAME.into(),
        "--object-path".into(),
        OBJECT_PATH.into(),
        "--method".into(),
        format!("{INTERFACE}.{method}"),
        "--".into(),
    ]
}

fn build_set_static_args(
    path: &str,
    dest: WallpaperDestination,
    crop: CropHint,
    parallax: bool,
) -> Vec<String> {
    let crop = crop.clamped();
    let mut args = build_wallpaper_method_prefix("SetStaticWallpaper");
    args.push(gvariant_string(path));
    args.push(gvariant_string(dest.as_str()));
    args.push(gvariant_double(crop.x));
    args.push(gvariant_double(crop.y));
    args.push(gvariant_double(crop.width));
    args.push(gvariant_double(crop.height));
    args.push(gvariant_bool(parallax));
    args
}

fn build_set_preset_args(index: usize, dest: WallpaperDestination) -> Vec<String> {
    let mut args = build_wallpaper_method_prefix("SetPresetWallpaper");
    args.push(format!("uint32 {}", index as u32));
    args.push(gvariant_string(dest.as_str()));
    args
}

fn build_set_live_args(id: &str, dest: WallpaperDestination) -> Vec<String> {
    let mut args = build_wallpaper_method_prefix("SetLiveWallpaper");
    args.push(gvariant_string(id));
    args.push(gvariant_string(dest.as_str()));
    args
}

fn build_clear_args(dest: WallpaperDestination) -> Vec<String> {
    let mut args = build_wallpaper_method_prefix("ClearWallpaper");
    args.push(gvariant_string(dest.as_str()));
    args
}

fn build_offsets_args(x_offset: f32, y_offset: f32, x_step: f32) -> Vec<String> {
    let mut args = build_wallpaper_method_prefix("SetWallpaperOffsets");
    args.push(gvariant_double(x_offset));
    args.push(gvariant_double(y_offset));
    args.push(gvariant_double(x_step));
    args
}

fn build_zoom_out_args(zoom: f32) -> Vec<String> {
    let clamped = finite_or_zero(zoom).clamp(0.0, 1.0);
    let mut args = build_wallpaper_method_prefix("SetWallpaperZoomOut");
    args.push(gvariant_double(clamped));
    args
}

fn build_report_live_colors_args(colors: &WallpaperColorsInfo) -> Vec<String> {
    let mut args = build_wallpaper_method_prefix("ReportLiveColors");
    args.push(gvariant_string(&WallpaperColorsInfo::format_hex(
        colors.primary,
    )));
    args.push(gvariant_string(
        &colors
            .secondary
            .map_or(String::new(), WallpaperColorsInfo::format_hex),
    ));
    args.push(gvariant_string(
        &colors
            .tertiary
            .map_or(String::new(), WallpaperColorsInfo::format_hex),
    ));
    let seed_items: Vec<String> = colors
        .seeds
        .iter()
        .copied()
        .map(|rgb| gvariant_string(&WallpaperColorsInfo::format_hex(rgb)))
        .collect();
    args.push(format!("@as [{}]", seed_items.join(", ")));
    args.push(gvariant_bool(colors.supports_dark_text));
    args.push(gvariant_bool(colors.supports_dark_theme));
    args
}

fn build_portal_uri_args(uri: &str, dest: WallpaperDestination, show_preview: bool) -> Vec<String> {
    let options = format!(
        "{{'show-preview': <{}>, 'set-on': <{}>}}",
        gvariant_bool(show_preview),
        gvariant_string(dest.as_portal_str())
    );
    vec![
        "call".into(),
        "--session".into(),
        "--dest".into(),
        PORTAL_BUS_NAME.into(),
        "--object-path".into(),
        PORTAL_OBJECT_PATH.into(),
        "--method".into(),
        format!("{PORTAL_INTERFACE}.SetWallpaperURI"),
        "--".into(),
        "''".into(),
        gvariant_string(uri),
        options,
    ]
}

fn spawn_gdbus(args: &[String]) -> io::Result<()> {
    Command::new("gdbus")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}

fn call_gdbus_checked(args: &[String]) -> io::Result<()> {
    let mut full = Vec::with_capacity(args.len() + 2);
    if let Some((first, rest)) = args.split_first() {
        full.push(first.clone());
        full.push("--timeout".into());
        full.push("3".into());
        full.extend_from_slice(rest);
    } else {
        full.extend_from_slice(args);
    }
    let output = Command::new("gdbus")
        .args(&full)
        .stdin(Stdio::null())
        .output()?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(io::Error::other(if stderr.is_empty() {
            format!("gdbus exited with status {}", output.status)
        } else {
            stderr
        }))
    }
}

fn query_dbus_state() -> Option<WallpaperState> {
    let output = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--timeout",
            "1",
            "--dest",
            BUS_NAME,
            "--object-path",
            OBJECT_PATH,
            "--method",
            &format!("{INTERFACE}.GetState"),
        ])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8(output.stdout).ok()?;
    let payload = parse_gdbus_string_reply(&stdout)?;
    Some(WallpaperState::parse(&payload))
}

/// Unwrap and unescape a single-string GVariant tuple emitted by `gdbus call`,
/// e.g. `('revision=1\nhome=preset:2\n',)` or `("it's ok",)`.
fn parse_gdbus_string_reply(stdout: &str) -> Option<String> {
    let trimmed = stdout.trim();
    let stripped = trimmed.strip_prefix('(')?.strip_suffix(')')?.trim();
    let inner = stripped.strip_suffix(',').unwrap_or(stripped).trim();

    let mut chars = inner.chars();
    let quote = chars.next()?;
    if quote != '\'' && quote != '"' {
        return None;
    }
    let body = inner.strip_prefix(quote)?.strip_suffix(quote)?;

    let mut out = String::with_capacity(body.len());
    let mut it = body.chars();
    while let Some(ch) = it.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        let esc = it.next()?;
        match esc {
            '\\' => out.push('\\'),
            '\'' => out.push('\''),
            '"' => out.push('"'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'a' => out.push('\x07'),
            'b' => out.push('\x08'),
            'f' => out.push('\x0c'),
            'v' => out.push('\x0b'),
            'x' => {
                let hex: String = it.by_ref().take(2).collect();
                let byte = u8::from_str_radix(&hex, 16).ok()?;
                out.push(byte as char);
            }
            'u' => {
                let hex: String = it.by_ref().take(4).collect();
                let code = u32::from_str_radix(&hex, 16).ok()?;
                out.push(char::from_u32(code)?);
            }
            'U' => {
                let hex: String = it.by_ref().take(8).collect();
                let code = u32::from_str_radix(&hex, 16).ok()?;
                out.push(char::from_u32(code)?);
            }
            other => out.push(other),
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "spectre-sdk-wallpaper-{label}-{}-{nonce}",
            std::process::id()
        ))
    }

    #[test]
    fn destination_roundtrips_and_portal_mapping() {
        assert_eq!(WallpaperDestination::Home.as_str(), "home");
        assert_eq!(WallpaperDestination::Lock.as_str(), "lock");
        assert_eq!(WallpaperDestination::Both.as_str(), "both");
        assert_eq!(WallpaperDestination::Home.as_portal_str(), "background");
        assert_eq!(WallpaperDestination::Lock.as_portal_str(), "lockscreen");
        assert_eq!(WallpaperDestination::Both.as_portal_str(), "both");

        assert_eq!(
            WallpaperDestination::from_str("HOME"),
            Some(WallpaperDestination::Home)
        );
        assert_eq!(
            WallpaperDestination::from_str("lockscreen"),
            Some(WallpaperDestination::Lock)
        );
        assert_eq!(
            WallpaperDestination::from_str("both"),
            Some(WallpaperDestination::Both)
        );
        assert_eq!(WallpaperDestination::from_str("invalid"), None);
    }

    #[test]
    fn wallpaper_state_lossless_roundtrip_and_atomic_save() {
        let state = WallpaperState {
            revision: 42,
            home: WallpaperTarget::Static {
                path: "/home/spectre/Pictures/desert sunset.png".into(),
                crop: CropHint::new(0.125, 0.25, 0.75, 0.5),
                parallax: true,
            },
            lock: WallpaperTarget::Live {
                id: "org.spectreos.live.aurora".into(),
            },
            home_colors: WallpaperColorsInfo {
                primary: [0x4a, 0x7c, 0xf5],
                secondary: Some([0x2e, 0x5c, 0xb8]),
                tertiary: Some([0xd0, 0x84, 0x3b]),
                seeds: vec![[0x4a, 0x7c, 0xf5], [0xd0, 0x84, 0x3b], [0x33, 0xaa, 0x77]],
                supports_dark_text: false,
                supports_dark_theme: true,
            },
            lock_colors: WallpaperColorsInfo {
                primary: [0x1c, 0x99, 0x88],
                secondary: None,
                tertiary: Some([0xee, 0xdd, 0xcc]),
                seeds: vec![[0x1c, 0x99, 0x88]],
                supports_dark_text: true,
                supports_dark_theme: false,
            },
            dimensions: [1080, 2400],
        };

        let conf = state.to_conf();
        let parsed = WallpaperState::parse(&conf);
        assert_eq!(parsed, state);
        assert_eq!(
            state.home_colors.hints_bitmask(),
            HINT_SUPPORTS_DARK_THEME
        );
        assert_eq!(
            state.lock_colors.hints_bitmask(),
            HINT_SUPPORTS_DARK_TEXT
        );

        let dir = unique_temp_dir("state");
        let file = dir.join("wallpaper-state.conf");
        state.save_to(&file).unwrap();
        assert!(!file.with_extension("conf.tmp").exists());
        assert_eq!(WallpaperState::load_from(&file), Some(state));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn wallpaper_state_parses_legacy_wisp_active_file() {
        let legacy = "home=photo-1700000000000-42.png\nlock=preset:3\n";
        let mut parsed = WallpaperState::parse(legacy);
        assert_eq!(
            parsed.home,
            WallpaperTarget::Static {
                path: "photo-1700000000000-42.png".into(),
                crop: CropHint::FULL,
                parallax: false,
            }
        );
        assert_eq!(parsed.lock, WallpaperTarget::Preset(3));

        parsed.resolve_legacy_paths(Path::new("/home/spectre/.local/share/wisp/wallpapers"));
        assert_eq!(
            parsed.home,
            WallpaperTarget::Static {
                path: "/home/spectre/.local/share/wisp/wallpapers/photo-1700000000000-42.png".into(),
                crop: CropHint::FULL,
                parallax: false,
            }
        );
    }

    #[test]
    fn wallpaper_state_handles_out_of_order_crop_and_parallax_keys() {
        let conf = concat!(
            "home_crop=0.1,0.2,0.5,0.6\n",
            "home_parallax=true\n",
            "home=static:/tmp/wall.png\n",
            "lock=original\n",
        );
        let parsed = WallpaperState::parse(conf);
        assert_eq!(
            parsed.home,
            WallpaperTarget::Static {
                path: "/tmp/wall.png".into(),
                crop: CropHint::new(0.1, 0.2, 0.5, 0.6),
                parallax: true,
            }
        );
        assert_eq!(parsed.lock, WallpaperTarget::Original);
    }

    #[test]
    fn parses_live_wallpaper_desktop_sections_and_discovers_with_precedence() {
        let live_section_doc = r#"
[SpectreOS Live Wallpaper]
Name=Aurora Borealis
Description=Reactive northern lights shader
Author=SpectreOS Team
Exec=/usr/libexec/spectre-wallpaper-aurora --fps 60
SettingsExec=spectre-wallpaper-aurora --settings
Thumbnail=aurora-preview.png
SupportsLock=true
SupportsAmbient=true
"#;
        let path = PathBuf::from("/usr/share/spectreos/wallpapers/live/aurora.desktop");
        let info = parse_live_wallpaper_desktop("aurora", &path, live_section_doc).unwrap();
        assert_eq!(info.id, "aurora");
        assert_eq!(info.name, "Aurora Borealis");
        assert_eq!(info.description, "Reactive northern lights shader");
        assert_eq!(info.author, "SpectreOS Team");
        assert_eq!(
            info.exec_argv(),
            vec!["/usr/libexec/spectre-wallpaper-aurora", "--fps", "60"]
        );
        assert_eq!(
            info.settings_argv(),
            Some(vec![
                "spectre-wallpaper-aurora".into(),
                "--settings".into()
            ])
        );
        assert_eq!(
            info.thumbnail,
            Some(PathBuf::from(
                "/usr/share/spectreos/wallpapers/live/aurora-preview.png"
            ))
        );
        assert!(info.supports_lock);
        assert!(info.supports_ambient);

        // Also test [Desktop Entry] format & discovery precedence across user vs system dirs.
        let root = unique_temp_dir("live-discover");
        let user_dir = root.join("user");
        let sys_dir = root.join("sys");
        fs::create_dir_all(&user_dir).unwrap();
        fs::create_dir_all(&sys_dir).unwrap();

        fs::write(
            sys_dir.join("aurora.desktop"),
            "[Desktop Entry]\nName=System Aurora\nComment=Old\nExec=/usr/bin/sys-aurora\nSupportsLock=false\n",
        )
        .unwrap();
        fs::write(user_dir.join("aurora.desktop"), live_section_doc).unwrap();
        fs::write(
            sys_dir.join("waves.desktop"),
            "[Desktop Entry]\nName=Ocean Waves\nComment=Fluid shader\nExec=/usr/bin/waves %u\nIcon=/opt/waves.png\nSupportsLock=false\n",
        )
        .unwrap();
        fs::write(
            sys_dir.join("hidden.desktop"),
            "[Desktop Entry]\nName=Hidden\nExec=/bin/true\nHidden=true\n",
        )
        .unwrap();

        let found = discover_live_wallpapers_in_dirs(&[user_dir.clone(), sys_dir.clone()]);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].id, "aurora");
        assert_eq!(found[0].name, "Aurora Borealis"); // User dir won over sys dir.
        assert_eq!(found[1].id, "waves");
        assert_eq!(found[1].description, "Fluid shader");
        assert_eq!(found[1].thumbnail, Some(PathBuf::from("/opt/waves.png")));
        assert!(!found[1].supports_lock);
        assert!(!found[1].supports_ambient);
        assert_eq!(found[1].exec_argv(), vec!["/usr/bin/waves"]);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn engine_runtime_state_roundtrip_and_atomic_save() {
        let state = EngineRuntimeState {
            visible: false,
            locked: true,
            x_offset: 0.375,
            y_offset: 0.5,
            x_step: 0.25,
            zoom_out: 0.85,
            dark_mode: false,
            tap_seq: 19,
            tap_pos: [0.42, 0.78],
            accent_rgb: [0xaa, 0x55, 0x22],
        };
        let conf = state.to_conf();
        let parsed = EngineRuntimeState::parse(&conf);
        assert_eq!(parsed, state);

        let dir = unique_temp_dir("engine");
        let file = dir.join("wallpaper-engine.conf");
        state.save_to(&file).unwrap();
        assert!(!file.with_extension("conf.tmp").exists());
        assert_eq!(EngineRuntimeState::load_from(&file), state);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn gdbus_argument_builders_quote_safely_without_shell_interpolation() {
        let static_args = build_set_static_args(
            "/home/user/O'Brien; rm -rf / & $(whoami).png",
            WallpaperDestination::Both,
            CropHint::new(0.1, 0.2, 0.6, 0.7),
            true,
        );
        assert_eq!(static_args[0], "call");
        assert_eq!(static_args[3], BUS_NAME);
        assert_eq!(static_args[5], OBJECT_PATH);
        assert_eq!(static_args[7], "org.spectreos.Wallpaper1.SetStaticWallpaper");
        assert_eq!(static_args[8], "--");
        assert_eq!(
            static_args[9],
            "'/home/user/O\\'Brien; rm -rf / & $(whoami).png'"
        );
        assert_eq!(static_args[10], "'both'");
        assert_eq!(static_args[15], "true");

        let colors = WallpaperColorsInfo {
            primary: [0x11, 0x22, 0x33],
            secondary: Some([0x44, 0x55, 0x66]),
            tertiary: None,
            seeds: vec![[0x11, 0x22, 0x33], [0xaa, 0xbb, 0xcc]],
            supports_dark_text: true,
            supports_dark_theme: false,
        };
        let color_args = build_report_live_colors_args(&colors);
        assert_eq!(color_args[7], "org.spectreos.Wallpaper1.ReportLiveColors");
        assert_eq!(color_args[9], "'112233'");
        assert_eq!(color_args[10], "'445566'");
        assert_eq!(color_args[11], "''");
        assert_eq!(color_args[12], "@as ['112233', 'aabbcc']");
        assert_eq!(color_args[13], "true");
        assert_eq!(color_args[14], "false");

        let portal_args = build_portal_uri_args(
            "file:///home/user/wall.png",
            WallpaperDestination::Lock,
            true,
        );
        assert_eq!(portal_args[3], PORTAL_BUS_NAME);
        assert_eq!(portal_args[5], PORTAL_OBJECT_PATH);
        assert_eq!(
            portal_args[7],
            "org.freedesktop.portal.Wallpaper.SetWallpaperURI"
        );
        assert_eq!(portal_args[9], "''");
        assert_eq!(portal_args[10], "'file:///home/user/wall.png'");
        assert_eq!(
            portal_args[11],
            "{'show-preview': <true>, 'set-on': <'lockscreen'>}"
        );
    }

    #[test]
    fn parses_gdbus_string_replies_with_escapes() {
        let single = "('revision=7\\nhome=preset:2\\nlock=original\\n',)\n";
        let payload = parse_gdbus_string_reply(single).unwrap();
        let state = WallpaperState::parse(&payload);
        assert_eq!(state.revision, 7);
        assert_eq!(state.home, WallpaperTarget::Preset(2));
        assert_eq!(state.lock, WallpaperTarget::Original);

        let double = "(\"home=static:/tmp/o'clock.png\\n\",)\n";
        let payload2 = parse_gdbus_string_reply(double).unwrap();
        assert_eq!(payload2, "home=static:/tmp/o'clock.png\n");
    }
}
