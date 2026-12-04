use bhoo::monet::{self, WallpaperColors};
use bhoo::{Color, Frame, Image, ImageFit, Rect};
use image::{RgbaImage, imageops};
use spectre_sdk::wallpaper::{
    CropHint, WallpaperColorsInfo, WallpaperDestination, WallpaperState, WallpaperTarget,
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// Maximum wallpaper pixel dimension (upgraded from legacy 1022px atlas cap via `libbhoo`
/// standalone textures up to `4096×4096`).
pub const MAX_WALLPAPER_PX: u32 = 2560;

/// Duration (seconds) of the AOSP 13 wallpaper change crossfade.
pub const CROSSFADE_DURATION: f64 = 0.26;

pub const PRESETS: [&str; 8] = [
    "Obsidian Sand",
    "Forest Mist",
    "Twilight Plum",
    "Desert Ochre",
    "Deep Ocean",
    "Forest Sage",
    "Warm Terracotta",
    "Midnight Charcoal",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Destination {
    Home,
    Lock,
    Both,
}

impl From<WallpaperDestination> for Destination {
    fn from(value: WallpaperDestination) -> Self {
        match value {
            WallpaperDestination::Home => Self::Home,
            WallpaperDestination::Lock => Self::Lock,
            WallpaperDestination::Both => Self::Both,
        }
    }
}

impl From<Destination> for WallpaperDestination {
    fn from(value: Destination) -> Self {
        match value {
            Destination::Home => Self::Home,
            Destination::Lock => Self::Lock,
            Destination::Both => Self::Both,
        }
    }
}

/// Smooth 260 ms emphasized crossfade from a previous wallpaper to the newly applied wallpaper.
#[derive(Clone)]
pub struct WallpaperTransition {
    pub previous: Wallpaper,
    pub started_at: f64,
    pub duration: f64,
}

impl WallpaperTransition {
    pub fn new(previous: Wallpaper, now: f64) -> Self {
        Self {
            previous,
            started_at: now,
            duration: CROSSFADE_DURATION,
        }
    }

    /// Emphasized decelerate crossfade progress `∈ [0.0, 1.0]`.
    pub fn progress(&self, now: f64, anim_scale: f32) -> f32 {
        if anim_scale <= 0.0 || self.duration <= 0.0 {
            return 1.0;
        }
        let dur = self.duration * f64::from(anim_scale);
        let raw = ((now - self.started_at) / dur).clamp(0.0, 1.0) as f32;
        super::emphasized_decelerate(raw)
    }

    pub fn is_active(&self, now: f64, anim_scale: f32) -> bool {
        self.progress(now, anim_scale) < 0.999
    }
}

#[derive(Clone)]
pub enum Wallpaper {
    Preset(usize),
    Photo {
        key: String,
        image: Image,
        crop: CropHint,
        parallax: bool,
    },
    Live {
        id: String,
        fallback_preset: usize,
    },
    Original(Option<Image>),
}

impl Wallpaper {
    pub fn paint(&self, f: &mut Frame<'_>, rect: Rect, default: usize) {
        match self {
            Self::Preset(index) => super::paint_wallpaper(f, rect, *index),
            Self::Photo { image, .. } | Self::Original(Some(image)) => {
                f.paint_image(rect, image, ImageFit::Cover, 0.0);
            }
            Self::Live {
                fallback_preset, ..
            } => super::paint_wallpaper(f, rect, *fallback_preset),
            Self::Original(None) => super::paint_wallpaper(f, rect, default),
        }
    }

    /// Paint a single wallpaper layer with AOSP `DepthController` zoom (`1.0 + (1.0 - depth) * 0.08`)
    /// and `WallpaperOffsetInterpolator` horizontal parallax UV shift.
    fn paint_transformed(
        &self,
        f: &mut Frame<'_>,
        rect: Rect,
        default: usize,
        x_offset: f32,
        zoom: f32,
    ) {
        let x_offset = if x_offset.is_finite() {
            x_offset.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let zoom = if zoom.is_finite() {
            zoom.clamp(1.0, 1.25)
        } else {
            1.0
        };
        match self {
            Self::Photo {
                image, parallax, ..
            } => {
                if (zoom - 1.0).abs() < 1e-4 && !*parallax {
                    f.paint_image(rect, image, ImageFit::Cover, 0.0);
                    return;
                }
                let iw = image.width().max(1) as f32;
                let ih = image.height().max(1) as f32;
                let cover_scale = (rect.width / iw).max(rect.height / ih) * zoom;
                let drawn_w = iw * cover_scale;
                let drawn_h = ih * cover_scale;
                let extra_x = (drawn_w - rect.width).max(0.0);
                let extra_y = (drawn_h - rect.height).max(0.0);
                let shift_x = if extra_x > 0.5 && (*parallax || zoom > 1.001) {
                    -extra_x * x_offset
                } else {
                    -extra_x * 0.5
                };
                let shift_y = -extra_y * 0.5;
                let dest = Rect {
                    x: rect.x + shift_x,
                    y: rect.y + shift_y,
                    width: drawn_w,
                    height: drawn_h,
                };
                f.within(rect, |f| {
                    f.paint_image(dest, image, ImageFit::Contain, 0.0);
                });
            }
            Self::Original(Some(image)) => {
                if (zoom - 1.0).abs() < 1e-4 {
                    f.paint_image(rect, image, ImageFit::Cover, 0.0);
                    return;
                }
                let iw = image.width().max(1) as f32;
                let ih = image.height().max(1) as f32;
                let cover_scale = (rect.width / iw).max(rect.height / ih) * zoom;
                let drawn_w = iw * cover_scale;
                let drawn_h = ih * cover_scale;
                let extra_x = (drawn_w - rect.width).max(0.0);
                let extra_y = (drawn_h - rect.height).max(0.0);
                let dest = Rect {
                    x: rect.x - extra_x * x_offset,
                    y: rect.y - extra_y * 0.5,
                    width: drawn_w,
                    height: drawn_h,
                };
                f.within(rect, |f| {
                    f.paint_image(dest, image, ImageFit::Contain, 0.0);
                });
            }
            Self::Preset(index) => {
                paint_preset_transformed(f, rect, *index, x_offset, zoom);
            }
            Self::Live {
                fallback_preset, ..
            } => {
                paint_preset_transformed(f, rect, *fallback_preset, x_offset, zoom);
            }
            Self::Original(None) => {
                paint_preset_transformed(f, rect, default, x_offset, zoom);
            }
        }
    }

    /// Paint wallpaper with AOSP 13 motion (`WallpaperOffsetInterpolator` horizontal parallax,
    /// `WallpaperDepthController` zoom `1.0 + (1.0 - depth) * 0.08`, and smooth 260 ms crossfade).
    ///
    /// When `live_surface_active` is `true` (a `WlrLayer::Background` live wallpaper surface is
    /// mapped and ready behind Wisp), skips painting an opaque static fill so the live Wayland
    /// background shines cleanly through `BhooElement`.
    ///
    /// Returns `true` if a crossfade animation is still in progress.
    #[allow(clippy::too_many_arguments)]
    pub fn paint_with_motion(
        &self,
        f: &mut Frame<'_>,
        rect: Rect,
        default: usize,
        x_offset: f32,
        depth: f32,
        now: f64,
        anim_scale: f32,
        crossfade_prev: Option<&WallpaperTransition>,
        live_surface_active: bool,
    ) -> bool {
        let depth = if depth.is_finite() {
            depth.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let zoom = if anim_scale > 0.0 {
            1.0 + (1.0 - depth) * 0.08
        } else {
            1.0
        };

        if live_surface_active {
            if let Some(tr) = crossfade_prev {
                let t = tr.progress(now, anim_scale);
                if t < 0.999 {
                    let prev_alpha = (1.0 - t).clamp(0.0, 1.0);
                    f.push_layer(rect, prev_alpha);
                    tr.previous
                        .paint_transformed(f, rect, default, x_offset, zoom);
                    f.pop_layer();
                    return true;
                }
            }
            return false;
        }

        if let Some(tr) = crossfade_prev {
            let t = tr.progress(now, anim_scale);
            if t < 0.999 {
                tr.previous
                    .paint_transformed(f, rect, default, x_offset, zoom);
                f.push_layer(rect, t);
                self.paint_transformed(f, rect, default, x_offset, zoom);
                f.pop_layer();
                return true;
            }
        }

        self.paint_transformed(f, rect, default, x_offset, zoom);
        false
    }

    pub fn entry(&self) -> String {
        match self {
            Self::Preset(index) => format!("preset:{index}"),
            Self::Photo { key, .. } => key.clone(),
            Self::Live { id, .. } => format!("live:{id}"),
            Self::Original(_) => "original".into(),
        }
    }

    pub fn live_id(&self) -> Option<&str> {
        match self {
            Self::Live { id, .. } => Some(id.as_str()),
            _ => None,
        }
    }

    pub fn same_visual(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Preset(a), Self::Preset(b)) => a == b,
            (Self::Photo { key: a, .. }, Self::Photo { key: b, .. }) => a == b,
            (Self::Live { id: a, .. }, Self::Live { id: b, .. }) => a == b,
            (Self::Original(_), Self::Original(_)) => true,
            _ => false,
        }
    }

    pub fn uses_preset(&self, index: usize, default: usize) -> bool {
        match self {
            Self::Preset(selected) => *selected == index,
            Self::Original(None) => index == default,
            _ => false,
        }
    }

    pub fn to_target(&self, dir: Option<&Path>) -> WallpaperTarget {
        match self {
            Self::Preset(idx) => WallpaperTarget::Preset(*idx),
            Self::Photo {
                key,
                crop,
                parallax,
                ..
            } => {
                let path = match dir {
                    Some(d) if !Path::new(key).is_absolute() => {
                        d.join(key).to_string_lossy().into_owned()
                    }
                    _ => key.clone(),
                };
                WallpaperTarget::Static {
                    path,
                    crop: *crop,
                    parallax: *parallax,
                }
            }
            Self::Live { id, .. } => WallpaperTarget::Live { id: id.clone() },
            Self::Original(_) => WallpaperTarget::Original,
        }
    }

    /// Extract AOSP 13 Monet `WallpaperColors` (ranked seeds + dark-text/dark-theme hints).
    pub fn wallpaper_colors(&self, default: usize) -> WallpaperColors {
        match self {
            Self::Photo { image, .. } | Self::Original(Some(image)) => {
                WallpaperColors::from_rgba(image.width(), image.height(), image.pixels())
            }
            Self::Preset(index) => preset_wallpaper_colors(*index),
            Self::Live {
                fallback_preset, ..
            } => preset_wallpaper_colors(*fallback_preset),
            Self::Original(None) => preset_wallpaper_colors(default),
        }
    }

    /// Extract the 4 scored Material You Monet seed colors for Wallpaper & Style swatches.
    pub fn colors(&self, default: usize) -> [Color; 4] {
        match self {
            Self::Preset(index) => preset_colors(*index),
            Self::Live {
                fallback_preset, ..
            } => preset_colors(*fallback_preset),
            Self::Original(None) => preset_colors(default),
            Self::Photo { .. } | Self::Original(Some(_)) => {
                let wc = self.wallpaper_colors(default);
                let mut result = preset_colors(default);
                if !wc.seeds.is_empty() {
                    let (base_h, base_c, base_t) = monet::hct_from_rgb(wc.seeds[0]);
                    let fill_c = base_c.max(36.0);
                    let fill_t = base_t.clamp(42.0, 62.0);
                    for (slot, dest) in result.iter_mut().enumerate() {
                        *dest = wc.seeds.get(slot).copied().unwrap_or_else(|| {
                            monet::rgb_from_hct(base_h + 60.0 * slot as f64, fill_c, fill_t)
                        });
                    }
                }
                result
            }
        }
    }

    /// Convert extracted Monet `WallpaperColors` into serializable `spectre_sdk::wallpaper::WallpaperColorsInfo`.
    pub fn colors_info(&self, default: usize) -> WallpaperColorsInfo {
        let wc = self.wallpaper_colors(default);
        wallpaper_colors_to_info(&wc)
    }
}

fn paint_preset_transformed(f: &mut Frame<'_>, rect: Rect, idx: usize, x_offset: f32, zoom: f32) {
    if (zoom - 1.0).abs() < 1e-4 {
        super::paint_wallpaper(f, rect, idx);
        return;
    }
    let cx = rect.x + rect.width * 0.5;
    let cy = rect.y + rect.height * 0.5;
    let parallax_tx = -(x_offset - 0.5) * rect.width * (zoom - 1.0) * 0.85;
    f.within(rect, |f| {
        f.push_transform([cx, cy], [parallax_tx, 0.0], [zoom, zoom], 0.0);
        super::paint_wallpaper(f, rect, idx);
        f.pop_transform();
    });
}

fn wallpaper_colors_to_info(wc: &WallpaperColors) -> WallpaperColorsInfo {
    WallpaperColorsInfo {
        primary: [wc.primary.0, wc.primary.1, wc.primary.2],
        secondary: wc.secondary.map(|c| [c.0, c.1, c.2]),
        tertiary: wc.tertiary.map(|c| [c.0, c.1, c.2]),
        seeds: wc.seeds.iter().map(|c| [c.0, c.1, c.2]).collect(),
        supports_dark_text: wc.supports_dark_text,
        supports_dark_theme: wc.supports_dark_theme,
    }
}

fn preset_wallpaper_colors(index: usize) -> WallpaperColors {
    let swatches = preset_colors(index);
    let primary = swatches[0];
    let lstar = monet::lstar_from_rgb(primary);
    WallpaperColors {
        primary,
        secondary: Some(swatches[1]),
        tertiary: Some(swatches[2]),
        seeds: swatches.to_vec(),
        supports_dark_text: lstar > 78.0,
        supports_dark_theme: lstar < 58.0,
    }
}

fn preset_colors(index: usize) -> [Color; 4] {
    let [r, g, b] = [
        [115, 113, 136],
        [69, 109, 88],
        [113, 94, 151],
        [141, 99, 61],
        [52, 90, 139],
        [68, 109, 94],
        [148, 83, 69],
        [103, 112, 133],
    ][index % PRESETS.len()];
    [
        Color(r, g, b, 255),
        Color(r.saturating_add(64), g, b, 255),
        Color(r, g.saturating_add(50), b, 255),
        Color(r, g, b.saturating_add(56), 255),
    ]
}

pub struct Library {
    pub home: Wallpaper,
    pub lock: Wallpaper,
    pub revision: u64,
    live_colors: Option<WallpaperColorsInfo>,
    root: Option<PathBuf>,
    dir: Option<PathBuf>,
}

impl Default for Library {
    fn default() -> Self {
        #[cfg(all(not(target_arch = "wasm32"), not(test)))]
        let root = super::freedesktop::xdg_data_home().map(|dir| dir.join("wisp"));
        #[cfg(any(target_arch = "wasm32", test))]
        let root = None;
        Self::open(root)
    }
}

impl Library {
    fn open(root: Option<PathBuf>) -> Self {
        let original = load_original(root.as_deref());
        let dir = root.as_ref().map(|r| r.join("wallpapers"));
        let config = dir
            .as_deref()
            .and_then(|d| fs::read_to_string(d.join("active")).ok());
        let read_key = |k: &str| -> Option<String> {
            config.as_deref()?.lines().find_map(|line| {
                let (key, value) = line.split_once('=')?;
                (key.trim() == k).then(|| value.trim().to_string())
            })
        };
        let entry = |label: &str| {
            let value = read_key(label)?;
            let crop = read_key(&format!("{label}_crop"))
                .and_then(|s| CropHint::parse_csv(&s))
                .unwrap_or(CropHint::FULL);
            let parallax = read_key(&format!("{label}_parallax"))
                .is_some_and(|s| s.eq_ignore_ascii_case("true") || s == "1");
            if let Some(index) = value
                .strip_prefix("preset:")
                .and_then(|index| index.parse::<usize>().ok())
            {
                return (index < PRESETS.len()).then_some(Wallpaper::Preset(index));
            }
            if let Some(id) = value.strip_prefix("live:") {
                let id = id.trim();
                if !id.is_empty() {
                    return Some(Wallpaper::Live {
                        id: id.to_string(),
                        fallback_preset: 0,
                    });
                }
            }
            if let Some(raw_path) = value.strip_prefix("static:") {
                let candidate = PathBuf::from(raw_path);
                let resolved = if candidate.is_absolute() {
                    candidate
                } else if let Some(d) = dir.as_deref() {
                    d.join(candidate)
                } else {
                    return None;
                };
                let pixels = spectre_files::read_image(&resolved, MAX_WALLPAPER_PX).ok()?;
                return Some(Wallpaper::Photo {
                    key: raw_path.to_string(),
                    image: make_image(pixels).ok()?,
                    crop,
                    parallax,
                });
            }
            if is_photo_key(&value) {
                let d = dir.as_deref()?;
                let pixels = spectre_files::read_image(&d.join(&value), MAX_WALLPAPER_PX).ok()?;
                return Some(Wallpaper::Photo {
                    key: value,
                    image: make_image(pixels).ok()?,
                    crop,
                    parallax,
                });
            }
            None
        };
        let revision = read_key("revision")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(1);
        Self {
            home: entry("home").unwrap_or_else(|| original.clone()),
            lock: entry("lock").unwrap_or_else(|| original.clone()),
            revision,
            live_colors: None,
            root,
            dir,
        }
    }

    /// Return Monet colors for Home or Lock, honoring live-wallpaper reported colors when active.
    pub fn colors_info(&self, is_lock: bool, default: usize) -> WallpaperColorsInfo {
        let wp = if is_lock { &self.lock } else { &self.home };
        if matches!(wp, Wallpaper::Live { .. })
            && let Some(ref live) = self.live_colors
        {
            return live.clone();
        }
        wp.colors_info(default)
    }

    /// Return 4 Monet swatch colors for Home, honoring live-reported colors when active.
    pub fn home_swatch_colors(&self, default: usize) -> [Color; 4] {
        if matches!(self.home, Wallpaper::Live { .. })
            && let Some(ref live) = self.live_colors
            && !live.seeds.is_empty()
        {
            let mut result = preset_colors(default);
            let first = Color(live.seeds[0][0], live.seeds[0][1], live.seeds[0][2], 255);
            let (base_h, base_c, base_t) = monet::hct_from_rgb(first);
            for (i, slot) in result.iter_mut().enumerate() {
                *slot = live
                    .seeds
                    .get(i)
                    .map(|&[r, g, b]| Color(r, g, b, 255))
                    .unwrap_or_else(|| {
                        monet::rgb_from_hct(
                            base_h + 60.0 * i as f64,
                            base_c.max(36.0),
                            base_t.clamp(42.0, 62.0),
                        )
                    });
            }
            return result;
        }
        self.home.colors(default)
    }

    pub fn set_live_colors(&mut self, colors: WallpaperColorsInfo) {
        self.live_colors = Some(colors);
        self.revision = self.revision.saturating_add(1);
    }

    /// Snapshot current state into `spectre_sdk::wallpaper::WallpaperState`.
    pub fn to_state(&self, default: usize, dimensions: [u32; 2]) -> WallpaperState {
        WallpaperState {
            revision: self.revision,
            home: self.home.to_target(self.dir.as_deref()),
            lock: self.lock.to_target(self.dir.as_deref()),
            home_colors: self.colors_info(false, default),
            lock_colors: self.colors_info(true, default),
            dimensions,
        }
    }

    /// Persist `$XDG_RUNTIME_DIR/wisp/wallpaper-state.conf` atomically (no-op in tests & WASM).
    pub fn persist_runtime_state(&self, default: usize, dimensions: [u32; 2]) {
        #[cfg(all(not(target_arch = "wasm32"), not(test)))]
        {
            let _ = self.to_state(default, dimensions).save_runtime();
        }
        #[cfg(any(target_arch = "wasm32", test))]
        {
            let _ = (default, dimensions);
        }
    }

    fn commit_wallpapers(&mut self, home: Wallpaper, lock: Wallpaper) -> io::Result<()> {
        let next_rev = self.revision.saturating_add(1);
        if let Some(dir) = self.dir.as_ref() {
            fs::create_dir_all(dir)?;
            let tick = now_nanos();
            let mut body = format!(
                "revision={next_rev}\nhome={}\nlock={}\n",
                home.entry(),
                lock.entry()
            );
            if let Wallpaper::Photo { crop, parallax, .. } = &home {
                body.push_str(&format!(
                    "home_crop={}\nhome_parallax={parallax}\n",
                    crop.to_csv()
                ));
            }
            if let Wallpaper::Photo { crop, parallax, .. } = &lock {
                body.push_str(&format!(
                    "lock_crop={}\nlock_parallax={parallax}\n",
                    crop.to_csv()
                ));
            }
            let temp = dir.join(format!(".active-{tick}-{}", std::process::id()));
            if let Err(error) =
                fs::write(&temp, body).and_then(|()| fs::rename(&temp, dir.join("active")))
            {
                let _ = fs::remove_file(temp);
                return Err(error);
            }
        }
        self.home = home;
        self.lock = lock;
        self.revision = next_rev;
        if !matches!(self.home, Wallpaper::Live { .. })
            && !matches!(self.lock, Wallpaper::Live { .. })
        {
            self.live_colors = None;
        }
        Ok(())
    }

    pub fn apply(
        &mut self,
        pending: &Pending,
        destination: Destination,
        aspect: f32,
    ) -> io::Result<()> {
        let dir = self
            .dir
            .as_ref()
            .ok_or_else(|| io::Error::other("Wallpaper storage is unavailable"))?;
        fs::create_dir_all(dir)?;
        let tick = now_nanos();
        let wallpaper = match &pending.source {
            Source::Preset(index) => Wallpaper::Preset(*index),
            Source::Current(wallpaper) => wallpaper.clone(),
            Source::Photo { pixels, .. } => {
                let (x, y, width, height) = crop_area(
                    pixels.width(),
                    pixels.height(),
                    aspect,
                    pending.zoom,
                    pending.center,
                );
                let mut cropped = imageops::crop_imm(pixels, x, y, width, height).to_image();
                if width.max(height) > MAX_WALLPAPER_PX {
                    cropped = image::DynamicImage::ImageRgba8(cropped)
                        .resize(
                            MAX_WALLPAPER_PX,
                            MAX_WALLPAPER_PX,
                            imageops::FilterType::Lanczos3,
                        )
                        .into_rgba8();
                }
                flatten_opaque_alpha(&mut cropped);
                let key = format!("photo-{tick}-{}.png", std::process::id());
                let image = make_image(cropped.clone())?;
                cropped.save(dir.join(&key)).map_err(io::Error::other)?;
                let crop = CropHint::new(
                    x as f32 / pixels.width().max(1) as f32,
                    y as f32 / pixels.height().max(1) as f32,
                    width as f32 / pixels.width().max(1) as f32,
                    height as f32 / pixels.height().max(1) as f32,
                );
                Wallpaper::Photo {
                    key,
                    image,
                    crop,
                    parallax: false,
                }
            }
        };
        let home = if destination == Destination::Lock {
            self.home.clone()
        } else {
            wallpaper.clone()
        };
        let lock = if destination == Destination::Home {
            self.lock.clone()
        } else {
            wallpaper
        };
        self.commit_wallpapers(home, lock)
    }

    /// Apply a static image file (from D-Bus `SetStaticWallpaper` or Portal), cropping with
    /// normalized `crop: CropHint`, capping at `2560px`, copying into Wisp's durable wallpaper
    /// store, and persisting both `active` and runtime state.
    pub fn apply_static_path(
        &mut self,
        path: &Path,
        destination: WallpaperDestination,
        crop: CropHint,
        parallax: bool,
        aspect: f32,
    ) -> io::Result<()> {
        let pixels = spectre_files::read_image(path, MAX_WALLPAPER_PX)?;
        let crop = crop.clamped();
        let src_w = pixels.width().max(1);
        let src_h = pixels.height().max(1);

        let mut cropped = if crop != CropHint::FULL {
            let cx = (crop.x * src_w as f32)
                .round()
                .clamp(0.0, (src_w - 1) as f32) as u32;
            let cy = (crop.y * src_h as f32)
                .round()
                .clamp(0.0, (src_h - 1) as f32) as u32;
            let cw = ((crop.width * src_w as f32).round() as u32)
                .max(1)
                .min(src_w - cx);
            let ch = ((crop.height * src_h as f32).round() as u32)
                .max(1)
                .min(src_h - cy);
            imageops::crop_imm(&pixels, cx, cy, cw, ch).to_image()
        } else if !parallax && aspect.is_finite() && aspect > 0.2 {
            // Preserve full source up to MAX_WALLPAPER_PX so parallax/zoom-out headroom works cleanly.
            pixels
        } else {
            pixels
        };

        if cropped.width().max(cropped.height()) > MAX_WALLPAPER_PX {
            cropped = image::DynamicImage::ImageRgba8(cropped)
                .resize(
                    MAX_WALLPAPER_PX,
                    MAX_WALLPAPER_PX,
                    imageops::FilterType::Lanczos3,
                )
                .into_rgba8();
        }
        flatten_opaque_alpha(&mut cropped);

        let tick = now_nanos();
        let key = format!("photo-{tick}-{}.png", std::process::id());
        let image = make_image(cropped.clone())?;
        if let Some(dir) = self.dir.as_ref() {
            fs::create_dir_all(dir)?;
            cropped.save(dir.join(&key)).map_err(io::Error::other)?;
        }

        let wallpaper = Wallpaper::Photo {
            key,
            image,
            crop,
            parallax,
        };
        let dest = Destination::from(destination);
        let home = if dest == Destination::Lock {
            self.home.clone()
        } else {
            wallpaper.clone()
        };
        let lock = if dest == Destination::Home {
            self.lock.clone()
        } else {
            wallpaper
        };
        self.commit_wallpapers(home, lock)
    }

    /// Apply a built-in preset wallpaper (`0..PRESETS.len()`).
    pub fn apply_preset(
        &mut self,
        index: usize,
        destination: WallpaperDestination,
    ) -> io::Result<()> {
        if index >= PRESETS.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Preset index {index} out of range (0..{})", PRESETS.len()),
            ));
        }
        let wallpaper = Wallpaper::Preset(index);
        let dest = Destination::from(destination);
        let home = if dest == Destination::Lock {
            self.home.clone()
        } else {
            wallpaper.clone()
        };
        let lock = if dest == Destination::Home {
            self.lock.clone()
        } else {
            wallpaper
        };
        self.commit_wallpapers(home, lock)
    }

    /// Apply a live wallpaper by descriptor ID.
    pub fn apply_live(&mut self, id: &str, destination: WallpaperDestination) -> io::Result<()> {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Live wallpaper id cannot be empty",
            ));
        }
        let wallpaper = Wallpaper::Live {
            id: trimmed.to_string(),
            fallback_preset: 0,
        };
        let dest = Destination::from(destination);
        let home = if dest == Destination::Lock {
            self.home.clone()
        } else {
            wallpaper.clone()
        };
        let lock = if dest == Destination::Home {
            self.lock.clone()
        } else {
            wallpaper
        };
        self.commit_wallpapers(home, lock)
    }

    /// Clear wallpaper assignment(s) back to the default `Original` wallpaper.
    pub fn clear(&mut self, destination: WallpaperDestination) -> io::Result<()> {
        let original = load_original(self.root.as_deref());
        let dest = Destination::from(destination);
        let home = if dest == Destination::Lock {
            self.home.clone()
        } else {
            original.clone()
        };
        let lock = if dest == Destination::Home {
            self.lock.clone()
        } else {
            original
        };
        self.commit_wallpapers(home, lock)
    }
}

fn load_original(root: Option<&Path>) -> Wallpaper {
    Wallpaper::Original(root.and_then(|root| {
        let photo =
            spectre_files::read_image(&root.join("wallpaper.png"), MAX_WALLPAPER_PX).ok()?;
        make_image(photo).ok()
    }))
}

fn is_photo_key(value: &str) -> bool {
    value.starts_with("photo-")
        && value.ends_with(".png")
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-.".contains(&byte))
}

fn flatten_opaque_alpha(image: &mut RgbaImage) {
    for pixel in image.pixels_mut() {
        for channel in 0..3 {
            pixel[channel] = (u16::from(pixel[channel]) * u16::from(pixel[3]) / 255) as u8;
        }
        pixel[3] = 255;
    }
}

fn now_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}

pub enum Source {
    Preset(usize),
    Current(Wallpaper),
    Photo {
        pixels: RgbaImage,
        preview: Image,
        name: String,
    },
}

pub struct Pending {
    pub source: Source,
    pub(crate) return_to: super::LauncherSub,
    pub lock_tab: bool,
    pub show_info: bool,
    pub edit: bool,
    pub show_apply: bool,
    pub zoom: f32,
    pub center: [f32; 2],
    pub drag: Option<[f32; 2]>,
}

impl Pending {
    pub(crate) fn new(source: Source, return_to: super::LauncherSub, lock_tab: bool) -> Self {
        Self {
            source,
            return_to,
            lock_tab,
            show_info: false,
            edit: false,
            show_apply: false,
            zoom: 1.0,
            center: [0.5, 0.5],
            drag: None,
        }
    }

    pub fn load(path: &Path) -> io::Result<Source> {
        let pixels = spectre_files::read_image(path, MAX_WALLPAPER_PX)?;
        let preview = make_image(pixels.clone())?;
        let name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned();
        Ok(Source::Photo {
            pixels,
            preview,
            name,
        })
    }

    pub fn paint(&self, f: &mut Frame<'_>, rect: Rect, default: usize, aspect: f32) {
        match &self.source {
            Source::Preset(index) => super::paint_wallpaper(f, rect, *index),
            Source::Current(wallpaper) => wallpaper.paint(f, rect, default),
            Source::Photo { preview, .. } => {
                let (x, y, w, h) = crop_area(
                    preview.width(),
                    preview.height(),
                    aspect,
                    self.zoom,
                    self.center,
                );
                let sx = rect.width / w as f32;
                let sy = rect.height / h as f32;
                let full = Rect {
                    x: rect.x - x as f32 * sx,
                    y: rect.y - y as f32 * sy,
                    width: preview.width() as f32 * sx,
                    height: preview.height() as f32 * sy,
                };
                f.within(rect, |f| {
                    f.paint_image(full, preview, ImageFit::Contain, 0.0);
                });
            }
        }
    }

    pub fn pan(&mut self, distance: [f32; 2], screen: Rect, aspect: f32) {
        if let Source::Photo { preview, .. } = &self.source {
            let (_, _, w, h) = crop_area(
                preview.width(),
                preview.height(),
                aspect,
                self.zoom,
                self.center,
            );
            let visible = [
                w as f32 / preview.width() as f32,
                h as f32 / preview.height() as f32,
            ];
            for (axis, edge) in [screen.width, screen.height].into_iter().enumerate() {
                let inset = visible[axis] * 0.5;
                self.center[axis] = (self.center[axis]
                    + distance[axis] * visible[axis] / edge.max(1.0))
                .clamp(inset, 1.0 - inset);
            }
        }
    }

    pub fn info(&self) -> String {
        match &self.source {
            Source::Preset(index) => PRESETS[*index].into(),
            Source::Current(Wallpaper::Live { id, .. }) => format!("Live wallpaper  ·  {id}"),
            Source::Current(_) => "Current wallpaper".into(),
            Source::Photo { name, pixels, .. } => {
                format!("{name}  ·  {} × {}", pixels.width(), pixels.height())
            }
        }
    }
}

fn make_image(image: RgbaImage) -> io::Result<Image> {
    Image::rgba(image.width(), image.height(), image.into_raw())
        .ok_or_else(|| io::Error::other("Could not prepare image"))
}

fn crop_area(
    width: u32,
    height: u32,
    aspect: f32,
    zoom: f32,
    center: [f32; 2],
) -> (u32, u32, u32, u32) {
    let aspect = aspect.clamp(0.2, 5.0);
    let crop_w = ((width as f32).min(height as f32 * aspect) / zoom)
        .round()
        .max(1.0) as u32;
    let crop_h = ((height as f32).min(width as f32 / aspect) / zoom)
        .round()
        .max(1.0) as u32;
    let x = (center[0] * width as f32 - crop_w as f32 * 0.5)
        .round()
        .clamp(0.0, (width - crop_w) as f32);
    let y = (center[1] * height as f32 - crop_h as f32 * 0.5)
        .round()
        .clamp(0.0, (height - crop_h) as f32);
    (x as u32, y as u32, crop_w, crop_h)
}

pub const SHORTCUTS: [&str; 7] = [
    "None",
    "Mute",
    "Video camera",
    "Camera",
    "Do Not Disturb",
    "Flashlight",
    "Device controls",
];

pub const ICON_STYLES: [&str; 7] = [
    "Default", "Outline", "Sharp", "Rounded", "Circular", "Compact", "Filled",
];

pub const ICON_SHAPES: [&str; 7] = [
    "Default",
    "Pebble",
    "Square",
    "Vessel",
    "Tapered rectangle",
    "Teardrop",
    "Squircle",
];

pub const FONT_STYLES: [&str; 4] = ["Default", "Serif", "Monospace", "Compact sans"];

pub fn customize_font(style: bhoo::TextStyle, font: usize) -> bhoo::TextStyle {
    bhoo::SystemFont::from_index(font).apply(style)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_is_bounded_and_centering_can_pan_to_both_edges() {
        assert_eq!(
            crop_area(1000, 500, 0.5, 1.0, [0.5, 0.5]),
            (375, 0, 250, 500)
        );
        assert_eq!(
            crop_area(1000, 500, 0.5, 2.0, [1.0, 1.0]),
            (875, 250, 125, 250)
        );
        assert_eq!(crop_area(1, 1, 0.48, 4.0, [0.5, 0.5]), (0, 0, 1, 1));
    }

    #[test]
    fn imports_persist_after_source_is_removed_and_keep_the_other_destination() {
        let path = std::env::temp_dir().join(format!(
            "spectre-wallpaper-test-{}-{}",
            std::process::id(),
            now_nanos()
        ));
        fs::create_dir(&path).unwrap();
        let mut lib = Library::open(Some(path.clone()));
        let preset = Pending::new(
            Source::Preset(3),
            super::super::LauncherSub::WallpaperPicker,
            true,
        );
        lib.apply(&preset, Destination::Lock, 0.5).unwrap();
        let source = path.join("local.png");
        RgbaImage::from_pixel(200, 160, image::Rgba([26, 174, 51, 255]))
            .save(&source)
            .unwrap();
        let pending = Pending::new(
            Pending::load(&source).unwrap(),
            super::super::LauncherSub::WallpaperFiles,
            false,
        );
        lib.apply(&pending, Destination::Home, 0.5).unwrap();
        fs::remove_file(source).unwrap();

        let reloaded = Library::open(Some(path.clone()));
        assert!(reloaded.lock.uses_preset(3, 0));
        assert!(matches!(reloaded.home, Wallpaper::Photo { ref image, .. }
            if (image.width(), image.height()) == (80, 160)));
        assert_eq!(reloaded.home.colors(0)[0], Color(26, 174, 51, 255));
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn high_res_static_and_live_wallpapers_roundtrip_and_extract_monet_colors() {
        let path = std::env::temp_dir().join(format!(
            "spectre-wallpaper-hires-test-{}-{}",
            std::process::id(),
            now_nanos()
        ));
        fs::create_dir(&path).unwrap();
        let mut lib = Library::open(Some(path.clone()));

        // Verify >1022px static wallpaper is NOT capped down to 1022px!
        let hires = path.join("hires.png");
        RgbaImage::from_pixel(1440, 1800, image::Rgba([30, 110, 230, 255]))
            .save(&hires)
            .unwrap();
        lib.apply_static_path(
            &hires,
            WallpaperDestination::Home,
            CropHint::FULL,
            true,
            0.5,
        )
        .unwrap();
        assert!(
            matches!(lib.home, Wallpaper::Photo { ref image, parallax: true, .. }
            if image.width() == 1440 && image.height() == 1800)
        );

        // Apply live wallpaper to lock screen and verify reload preserves both!
        lib.apply_live("org.spectreos.live.aurora", WallpaperDestination::Lock)
            .unwrap();
        let state = lib.to_state(0, [1080, 2246]);
        assert!(state.revision >= 3);
        assert_eq!(
            state.lock,
            WallpaperTarget::Live {
                id: "org.spectreos.live.aurora".into()
            }
        );
        assert_eq!(state.home_colors.primary, [30, 110, 230]);

        let reloaded = Library::open(Some(path.clone()));
        assert_eq!(reloaded.lock.live_id(), Some("org.spectreos.live.aurora"));
        assert!(
            matches!(reloaded.home, Wallpaper::Photo { ref image, parallax: true, .. }
            if image.width() == 1440 && image.height() == 1800)
        );

        // Clear lock screen back to Original
        let mut lib2 = reloaded;
        lib2.clear(WallpaperDestination::Lock).unwrap();
        assert!(matches!(lib2.lock, Wallpaper::Original(_)));

        fs::remove_dir_all(path).unwrap();
    }
}
