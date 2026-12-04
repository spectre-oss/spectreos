//! Shared WASM-safe data model for SpectreOS Wallpaper & Style (`spectre-wallpaper`).

use bhoo::monet::{MonetStyle, WallpaperColors};
use bhoo::{Image, SystemIcon, TextStyle};

/// The 4 primary Monet palette styles displayed in the Android 13 Wallpaper & Style picker
/// (matching AOSP 13 `ColorProvider.kt`).
pub const AOSP_PICKER_STYLES: [MonetStyle; 4] = [
    MonetStyle::TonalSpot,
    MonetStyle::Spritz,
    MonetStyle::Vibrant,
    MonetStyle::Expressive,
];

/// Home screen grid presets matching Wisp's `grid_idx` (`0..=5`).
pub const GRIDS: [(&str, usize, usize); 6] = [
    ("5×5", 5, 5),
    ("4×5", 4, 5),
    ("4×4", 4, 4),
    ("3×3", 3, 3),
    ("2×2", 2, 2),
    ("5×6", 5, 6),
];

/// Lock screen corner shortcut options matching Wisp's `lock_shortcuts` (`0..=6`).
pub const SHORTCUTS: [&str; 7] = [
    "None",
    "Mute",
    "Video camera",
    "Camera",
    "Do Not Disturb",
    "Flashlight",
    "Device controls",
];

/// Icon style options matching Wisp's `icon_style` (`0..=6`).
pub const ICON_STYLES: [&str; 7] = [
    "Default", "Outline", "Sharp", "Rounded", "Circular", "Compact", "Filled",
];

/// Adaptive icon shape options matching Wisp's `icon_shape` (`0..=6`).
pub const ICON_SHAPES: [&str; 7] = [
    "Default",
    "Pebble",
    "Square",
    "Vessel",
    "Tapered rectangle",
    "Teardrop",
    "Squircle",
];

/// System font options matching Wisp's `font_style` (`0..=3`).
pub const FONT_STYLES: [&str; 4] = ["Default", "Serif", "Monospace", "Compact sans"];

/// Map a lock screen shortcut index (`0..=6`) to its `bhoo::SystemIcon`.
pub const fn shortcut_system_icon(shortcut: usize) -> Option<SystemIcon> {
    match shortcut {
        1 => Some(SystemIcon::Silent),
        2 => Some(SystemIcon::ScreenRecord),
        3 => Some(SystemIcon::Camera),
        4 => Some(SystemIcon::Dnd),
        5 => Some(SystemIcon::Flashlight),
        6 => Some(SystemIcon::DeviceControls),
        _ => None,
    }
}

/// Apply the user's selected font style index (`0..=3`) to a `bhoo::TextStyle`.
pub fn customize_font(mut style: TextStyle, font: usize) -> TextStyle {
    match font {
        1 => style.family = bhoo::FontFamily::Serif,
        2 => style.family = bhoo::FontFamily::Monospace,
        3 => style.letter_spacing = -0.38,
        _ => {}
    }
    style
}

/// Canonical `settings.conf` slug for a `MonetStyle`.
pub const fn monet_style_slug(style: MonetStyle) -> &'static str {
    match style {
        MonetStyle::TonalSpot => "tonal_spot",
        MonetStyle::Spritz => "spritz",
        MonetStyle::Vibrant => "vibrant",
        MonetStyle::Expressive => "expressive",
        MonetStyle::Rainbow => "rainbow",
        MonetStyle::FruitSalad => "fruit_salad",
        MonetStyle::Content => "content",
    }
}

/// Human-readable label for a `MonetStyle`.
pub const fn monet_style_label(style: MonetStyle) -> &'static str {
    match style {
        MonetStyle::TonalSpot => "Tonal Spot",
        MonetStyle::Spritz => "Neutral",
        MonetStyle::Vibrant => "Vibrant",
        MonetStyle::Expressive => "Expressive",
        MonetStyle::Rainbow => "Rainbow",
        MonetStyle::FruitSalad => "Fruit Salad",
        MonetStyle::Content => "Content",
    }
}

/// Parse a `settings.conf` `color_style` value into a `MonetStyle`.
pub fn parse_monet_style(slug: &str) -> MonetStyle {
    match slug.trim().to_ascii_lowercase().as_str() {
        "spritz" => MonetStyle::Spritz,
        "vibrant" => MonetStyle::Vibrant,
        "expressive" => MonetStyle::Expressive,
        "rainbow" => MonetStyle::Rainbow,
        "fruit_salad" => MonetStyle::FruitSalad,
        "content" => MonetStyle::Content,
        _ => MonetStyle::TonalSpot,
    }
}

/// Top-level route inside Wallpaper & Style.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WallpaperPage {
    #[default]
    Hub,
    Categories,
    CategoryGrid(CategoryId),
    MyPhotos,
    Preview,
    AppGrid,
    Shortcuts,
    StyleChoice(StyleKind),
}

impl WallpaperPage {
    pub fn debug_slug(self) -> &'static str {
        match self {
            Self::Hub => "hub",
            Self::Categories => "categories",
            Self::CategoryGrid(CategoryId::OnDevice) => "category:on_device",
            Self::CategoryGrid(CategoryId::SolidColors) => "category:solid",
            Self::CategoryGrid(CategoryId::LiveWallpapers) => "category:live",
            Self::MyPhotos => "my_photos",
            Self::Preview => "preview",
            Self::AppGrid => "app_grid",
            Self::Shortcuts => "shortcuts",
            Self::StyleChoice(StyleKind::Icon) => "style:icon",
            Self::StyleChoice(StyleKind::Font) => "style:font",
            Self::StyleChoice(StyleKind::Shape) => "style:shape",
        }
    }
}

/// Curated wallpaper collections shown on the Categories screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CategoryId {
    OnDevice,
    SolidColors,
    LiveWallpapers,
}

impl CategoryId {
    pub const fn title(self) -> &'static str {
        match self {
            Self::OnDevice => "On-device wallpapers",
            Self::SolidColors => "Solid colors",
            Self::LiveWallpapers => "Live wallpapers",
        }
    }
}

/// Style sub-pages linked from the Hub list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StyleKind {
    Icon,
    Font,
    Shape,
}

impl StyleKind {
    pub const fn title(self) -> &'static str {
        match self {
            Self::Icon => "Icon",
            Self::Font => "Font",
            Self::Shape => "Shape",
        }
    }
}

/// Active color palette tab on the Hub screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorTab {
    #[default]
    WallpaperColors,
    BasicColors,
}

impl ColorTab {
    pub const fn debug_slug(self) -> &'static str {
        match self {
            Self::WallpaperColors => "wallpaper",
            Self::BasicColors => "basic",
        }
    }
}

/// Target surface(s) when applying a wallpaper.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DestinationChoice {
    Home,
    Lock,
    #[default]
    Both,
}

impl DestinationChoice {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Home => "Home screen",
            Self::Lock => "Lock screen",
            Self::Both => "Home and lock screens",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "home" | "background" => Some(Self::Home),
            "lock" | "lockscreen" => Some(Self::Lock),
            "both" => Some(Self::Both),
            _ => None,
        }
    }

    #[cfg(feature = "wayland")]
    pub const fn to_sdk(self) -> spectre_sdk::WallpaperDestination {
        match self {
            Self::Home => spectre_sdk::WallpaperDestination::Home,
            Self::Lock => spectre_sdk::WallpaperDestination::Lock,
            Self::Both => spectre_sdk::WallpaperDestination::Both,
        }
    }
}

/// Normalized crop rectangle (`0.0..=1.0`) for applying static images.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CropSpec {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Default for CropSpec {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        }
    }
}

impl CropSpec {
    pub fn from_uv(uv: [f32; 4]) -> Self {
        let x0 = uv[0].clamp(0.0, 1.0);
        let y0 = uv[1].clamp(0.0, 1.0);
        let x1 = uv[2].clamp(x0, 1.0);
        let y1 = uv[3].clamp(y0, 1.0);
        let w = (x1 - x0).max(1e-4).min(1.0 - x0);
        let h = (y1 - y0).max(1e-4).min(1.0 - y0);
        Self {
            x: x0,
            y: y0,
            width: w,
            height: h,
        }
    }

    #[cfg(feature = "wayland")]
    pub fn to_sdk(self) -> spectre_sdk::CropHint {
        spectre_sdk::CropHint::new(self.x, self.y, self.width, self.height)
    }

    #[cfg(feature = "wayland")]
    pub fn from_sdk(hint: spectre_sdk::CropHint) -> Self {
        Self {
            x: hint.x,
            y: hint.y,
            width: hint.width,
            height: hint.height,
        }
    }
}

/// Renderer variant for a live wallpaper entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LivePresetKind {
    Aurora,
    Ripples,
    External,
}

/// Metadata for a bundled or discovered `.desktop` live wallpaper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveWallpaperEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub preset_kind: LivePresetKind,
    pub supports_lock: bool,
    pub supports_ambient: bool,
    pub external_exec: Option<String>,
}

/// Wallpaper source rendered in Hub previews or the interactive Preview screen.
#[derive(Clone, Debug)]
pub enum WallpaperSource {
    Preset(usize),
    Photo {
        path: String,
        name: String,
        image: Image,
        colors: WallpaperColors,
    },
    Live {
        id: String,
    },
}

impl WallpaperSource {
    pub fn is_live(&self) -> bool {
        matches!(self, Self::Live { .. })
    }
}

/// Snapshot of an active Home or Lock wallpaper received from the background worker.
#[derive(Clone, Debug)]
pub enum ActiveTargetSnapshot {
    Preset(usize),
    Static {
        path: String,
        name: String,
        image: Option<Image>,
        colors: Option<WallpaperColors>,
        crop: CropSpec,
        parallax: bool,
    },
    Live {
        id: String,
    },
    Original,
}

/// WASM-safe copy of SpectreOS style & appearance preferences synchronized with
/// `~/.config/wisp/settings.conf`.
#[derive(Clone, Debug, PartialEq)]
pub struct StylePrefs {
    pub dark_theme: bool,
    pub accent_idx: usize,
    pub accent_rgb: Option<[u8; 3]>,
    pub wallpaper_color_slot: Option<usize>,
    pub color_style: MonetStyle,
    pub themed_icons: bool,
    pub grid_idx: usize,
    pub lock_shortcuts: [usize; 2],
    pub icon_style: usize,
    pub icon_shape: usize,
    pub font_style: usize,
    pub anim_scale: f32,
    pub reduced_motion: bool,
}

impl Default for StylePrefs {
    fn default() -> Self {
        Self {
            dark_theme: true,
            accent_idx: 0,
            accent_rgb: None,
            wallpaper_color_slot: Some(0),
            color_style: MonetStyle::TonalSpot,
            themed_icons: true,
            grid_idx: 0,
            lock_shortcuts: [5, 3],
            icon_style: 0,
            icon_shape: 0,
            font_style: 0,
            anim_scale: 1.0,
            reduced_motion: false,
        }
    }
}

impl StylePrefs {
    pub fn grid_dims(&self) -> (usize, usize) {
        let (_, cols, rows) = GRIDS[self.grid_idx.min(GRIDS.len() - 1)];
        (cols, rows)
    }

    pub fn grid_label(&self) -> &'static str {
        GRIDS[self.grid_idx.min(GRIDS.len() - 1)].0
    }

    pub fn shortcuts_subtitle(&self) -> String {
        let left = SHORTCUTS[self.lock_shortcuts[0].min(SHORTCUTS.len() - 1)];
        let right = SHORTCUTS[self.lock_shortcuts[1].min(SHORTCUTS.len() - 1)];
        match (self.lock_shortcuts[0], self.lock_shortcuts[1]) {
            (0, 0) => "None".into(),
            (_, 0) => left.into(),
            (0, _) => right.into(),
            _ => format!("{left} · {right}"),
        }
    }

    #[cfg(feature = "wayland")]
    pub fn from_system_prefs(sys: &spectre_sdk::SystemPreferences) -> Self {
        Self {
            dark_theme: sys.theme == spectre_sdk::ThemeMode::Dark,
            accent_idx: sys.accent_idx.min(3),
            accent_rgb: sys.accent_rgb,
            wallpaper_color_slot: sys.wallpaper_color_slot,
            color_style: parse_monet_style(&sys.color_style),
            themed_icons: sys.themed_icons,
            grid_idx: sys.grid_idx.min(GRIDS.len() - 1),
            lock_shortcuts: [
                sys.lock_shortcuts[0].min(SHORTCUTS.len() - 1),
                sys.lock_shortcuts[1].min(SHORTCUTS.len() - 1),
            ],
            icon_style: sys.icon_style.min(ICON_STYLES.len() - 1),
            icon_shape: sys.icon_shape.min(ICON_SHAPES.len() - 1),
            font_style: sys.font_style.min(FONT_STYLES.len() - 1),
            anim_scale: sys.anim_scale(),
            reduced_motion: sys.reduced_motion,
        }
    }

    #[cfg(feature = "wayland")]
    pub fn apply_to_system_prefs(&self, sys: &mut spectre_sdk::SystemPreferences) {
        sys.theme = if self.dark_theme {
            spectre_sdk::ThemeMode::Dark
        } else {
            spectre_sdk::ThemeMode::Light
        };
        sys.accent_idx = self.accent_idx.min(3);
        sys.accent_rgb = self.accent_rgb;
        sys.wallpaper_color_slot = self.wallpaper_color_slot.filter(|s| *s < 4);
        sys.color_style = monet_style_slug(self.color_style).to_string();
        sys.themed_icons = self.themed_icons;
        sys.grid_idx = self.grid_idx.min(GRIDS.len() - 1);
        sys.lock_shortcuts = [
            self.lock_shortcuts[0].min(SHORTCUTS.len() - 1),
            self.lock_shortcuts[1].min(SHORTCUTS.len() - 1),
        ];
        sys.icon_style = self.icon_style.min(ICON_STYLES.len() - 1);
        sys.icon_shape = self.icon_shape.min(ICON_SHAPES.len() - 1);
        sys.font_style = self.font_style.min(FONT_STYLES.len() - 1);
    }
}

/// Outbound actions emitted by `WallpaperApp::show` for the host / worker thread.
#[derive(Clone, Debug, PartialEq)]
pub enum WallpaperAction {
    None,
    LoadPhoto {
        request_id: u64,
        path: String,
    },
    ApplyPreset {
        request_id: u64,
        index: usize,
        destination: DestinationChoice,
    },
    ApplyPhoto {
        request_id: u64,
        path: String,
        destination: DestinationChoice,
        crop: CropSpec,
        parallax: bool,
    },
    ApplyLive {
        request_id: u64,
        id: String,
        destination: DestinationChoice,
    },
    SavePrefs(StylePrefs),
}

/// Asynchronous events delivered from the native background worker back into `WallpaperApp`.
#[derive(Clone, Debug)]
pub enum WorkerEvent {
    InitialStateLoaded {
        home: ActiveTargetSnapshot,
        lock: ActiveTargetSnapshot,
        home_seeds: Vec<bhoo::Color>,
        lock_seeds: Vec<bhoo::Color>,
        prefs: StylePrefs,
        live_wallpapers: Vec<LiveWallpaperEntry>,
        dimensions: [u32; 2],
    },
    PhotoLoaded {
        request_id: u64,
        path: String,
        name: String,
        image: Image,
        colors: WallpaperColors,
    },
    PhotoLoadFailed {
        request_id: u64,
        path: String,
        error: String,
    },
    ApplySucceeded {
        request_id: u64,
        destination: DestinationChoice,
        summary: String,
    },
    ApplyFailed {
        request_id: u64,
        error: String,
    },
    PrefsExternalUpdated(StylePrefs),
    StateExternalUpdated {
        home: ActiveTargetSnapshot,
        lock: ActiveTargetSnapshot,
        home_seeds: Vec<bhoo::Color>,
        lock_seeds: Vec<bhoo::Color>,
    },
}
