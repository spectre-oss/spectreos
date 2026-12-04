//! Shared SpectreOS / Wisp live preferences (`~/.config/wisp/settings.conf`).

use crate::xdg;
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

/// Supported Material You / Monet dynamic color palette styles (Android 13+).
pub const COLOR_STYLES: [&str; 7] = [
    "tonal_spot",
    "spritz",
    "vibrant",
    "expressive",
    "rainbow",
    "fruit_salad",
    "content",
];

/// System color scheme preference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    #[default]
    Dark,
}

/// Live system UI preferences shared between Wisp, Settings, and native SpectreOS apps.
#[derive(Clone, Debug, PartialEq)]
pub struct SystemPreferences {
    pub theme: ThemeMode,
    pub accent_idx: usize,
    pub accent_rgb: Option<[u8; 3]>,
    pub wallpaper_color_slot: Option<usize>,
    pub color_style: String,
    pub themed_icons: bool,
    pub grid_idx: usize,
    pub lock_shortcuts: [usize; 2],
    pub icon_style: usize,
    pub icon_shape: usize,
    pub font_style: usize,
    pub anim_scale_idx: usize,
    pub font_scale: f32,
    pub reduced_motion: bool,
    pub locale: String,
    pub extra: BTreeMap<String, String>,
}

impl Default for SystemPreferences {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            accent_idx: 0,
            accent_rgb: None,
            wallpaper_color_slot: None,
            color_style: "tonal_spot".into(),
            themed_icons: true,
            grid_idx: 0,
            lock_shortcuts: [5, 3],
            icon_style: 0,
            icon_shape: 0,
            font_style: 0,
            anim_scale_idx: 2,
            font_scale: 1.0,
            reduced_motion: false,
            locale: "en-US".into(),
            extra: BTreeMap::new(),
        }
    }
}

fn parse_bool(val: &str) -> bool {
    val.eq_ignore_ascii_case("true") || val == "1"
}

fn parse_hex_rgb(val: &str) -> Option<[u8; 3]> {
    let hex = val.strip_prefix('#').unwrap_or(val);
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

fn is_known_key(key: &str) -> bool {
    matches!(
        key,
        "theme"
            | "dark_theme"
            | "accent_idx"
            | "accent_rgb"
            | "wallpaper_color_slot"
            | "color_style"
            | "themed_icons"
            | "grid_idx"
            | "lock_shortcuts"
            | "icon_style"
            | "icon_shape"
            | "font_style"
            | "anim_scale_idx"
            | "font_scale"
            | "reduced_motion"
            | "locale"
    )
}

impl SystemPreferences {
    /// Animation speed multipliers indexed by [`Self::anim_scale_idx`] (`0..=4`).
    pub const ANIMATION_SCALES: [f32; 5] = [0.0, 0.5, 1.0, 1.5, 2.0];

    /// Default config file path (`$XDG_CONFIG_HOME/wisp/settings.conf`).
    pub fn default_path() -> Option<PathBuf> {
        xdg::wisp_config_dir().map(|d| d.join("settings.conf"))
    }

    /// Effective animation duration scale (`0.0` when [`Self::reduced_motion`] is enabled).
    pub fn anim_scale(&self) -> f32 {
        if self.reduced_motion {
            return 0.0;
        }
        Self::ANIMATION_SCALES
            .get(self.anim_scale_idx)
            .copied()
            .unwrap_or(1.0)
    }

    /// Parse `key=value` lines into `SystemPreferences`, preserving unknown keys in `extra`.
    pub fn parse(text: &str) -> Self {
        let mut prefs = Self::default();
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
                "theme" | "dark_theme" => {
                    prefs.theme = if val.eq_ignore_ascii_case("light")
                        || val.eq_ignore_ascii_case("false")
                        || val == "0"
                    {
                        ThemeMode::Light
                    } else {
                        ThemeMode::Dark
                    };
                }
                "accent_idx" => {
                    if let Ok(i) = val.parse::<usize>() {
                        prefs.accent_idx = i.min(3);
                    }
                }
                "accent_rgb" => {
                    prefs.accent_rgb = parse_hex_rgb(val);
                }
                "wallpaper_color_slot" => {
                    prefs.wallpaper_color_slot = val.parse::<usize>().ok().filter(|slot| *slot < 4);
                }
                "color_style" => {
                    let normalized = val.to_ascii_lowercase();
                    if COLOR_STYLES.contains(&normalized.as_str()) {
                        prefs.color_style = normalized;
                    }
                }
                "themed_icons" => {
                    prefs.themed_icons = parse_bool(val);
                }
                "grid_idx" => {
                    if let Ok(i) = val.parse::<usize>() {
                        prefs.grid_idx = i.min(5);
                    }
                }
                "lock_shortcuts" => {
                    if let Some((left, right)) = val.split_once(',')
                        && let (Ok(left), Ok(right)) = (
                            left.trim().parse::<usize>(),
                            right.trim().parse::<usize>(),
                        )
                    {
                        prefs.lock_shortcuts = [left.min(6), right.min(6)];
                    }
                }
                "icon_style" => {
                    if let Ok(i) = val.parse::<usize>() {
                        prefs.icon_style = i.min(6);
                    }
                }
                "icon_shape" => {
                    if let Ok(i) = val.parse::<usize>() {
                        prefs.icon_shape = i.min(6);
                    }
                }
                "font_style" => {
                    if let Ok(i) = val.parse::<usize>() {
                        prefs.font_style = i.min(3);
                    }
                }
                "anim_scale_idx" => {
                    if let Ok(i) = val.parse::<usize>() {
                        prefs.anim_scale_idx = i.min(Self::ANIMATION_SCALES.len() - 1);
                    }
                }
                "font_scale" => {
                    if let Ok(scale) = val.parse::<f32>()
                        && scale.is_finite()
                    {
                        prefs.font_scale = scale.clamp(0.75, 2.0);
                    }
                }
                "reduced_motion" => {
                    prefs.reduced_motion = parse_bool(val);
                }
                "locale" => {
                    if !val.is_empty() {
                        prefs.locale = val.to_string();
                    }
                }
                _ => {
                    prefs.extra.insert(key.to_string(), val.to_string());
                }
            }
        }
        prefs
    }

    /// Serialize back to `key=value` format compatible with Wisp and Settings (`settings.conf`).
    pub fn to_conf(&self) -> String {
        let mut out = String::new();
        let is_dark = self.theme == ThemeMode::Dark;
        out.push_str(&format!("dark_theme={is_dark}\n"));
        out.push_str(&format!(
            "theme={}\n",
            if is_dark { "dark" } else { "light" }
        ));
        out.push_str(&format!("accent_idx={}\n", self.accent_idx.min(3)));
        out.push_str(&format!(
            "accent_rgb={}\n",
            self.accent_rgb
                .map_or(String::new(), |[r, g, b]| format!("{r:02x}{g:02x}{b:02x}"))
        ));
        out.push_str(&format!(
            "wallpaper_color_slot={}\n",
            self.wallpaper_color_slot
                .filter(|slot| *slot < 4)
                .map_or(String::new(), |slot| slot.to_string())
        ));
        let style = self.color_style.trim().to_ascii_lowercase();
        let style = if COLOR_STYLES.contains(&style.as_str()) {
            style.as_str()
        } else {
            "tonal_spot"
        };
        out.push_str(&format!("color_style={style}\n"));
        out.push_str(&format!("themed_icons={}\n", self.themed_icons));
        out.push_str(&format!("grid_idx={}\n", self.grid_idx.min(5)));
        out.push_str(&format!(
            "lock_shortcuts={},{}\n",
            self.lock_shortcuts[0].min(6),
            self.lock_shortcuts[1].min(6)
        ));
        out.push_str(&format!("icon_style={}\n", self.icon_style.min(6)));
        out.push_str(&format!("icon_shape={}\n", self.icon_shape.min(6)));
        out.push_str(&format!("font_style={}\n", self.font_style.min(3)));
        out.push_str(&format!(
            "anim_scale_idx={}\n",
            self.anim_scale_idx.min(Self::ANIMATION_SCALES.len() - 1)
        ));
        out.push_str(&format!("font_scale={:.2}\n", self.font_scale));
        out.push_str(&format!("reduced_motion={}\n", self.reduced_motion));
        out.push_str(&format!("locale={}\n", self.locale));
        for (k, v) in &self.extra {
            if !is_known_key(k) {
                out.push_str(&format!("{k}={v}\n"));
            }
        }
        out
    }

    /// Load preferences from `path`, falling back to defaults if the file is absent.
    pub fn load_from(path: &Path) -> Self {
        fs::read_to_string(path)
            .map(|s| Self::parse(&s))
            .unwrap_or_default()
    }

    /// Load preferences from `$XDG_CONFIG_HOME/wisp/settings.conf`.
    pub fn load() -> Self {
        Self::default_path()
            .map(|p| Self::load_from(&p))
            .unwrap_or_default()
    }

    /// Atomically save preferences to `path` via a sibling `.conf.tmp` file and `fs::rename`.
    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("conf.tmp");
        if let Err(err) = fs::write(&tmp, self.to_conf()).and_then(|()| fs::rename(&tmp, path)) {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
        Ok(())
    }

    /// Atomically save preferences to [`Self::default_path()`].
    pub fn save(&self) -> io::Result<()> {
        let path = Self::default_path().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "Wisp settings path unavailable (HOME / XDG_CONFIG_HOME unset)",
            )
        })?;
        self.save_to(&path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn roundtrips_preferences_and_preserves_unknown_keys() {
        let input = "theme=light\nfont_scale=1.25\nreduced_motion=true\nlocale=fa-IR\nwallpaper=night.png\n";
        let prefs = SystemPreferences::parse(input);
        assert_eq!(prefs.theme, ThemeMode::Light);
        assert!((prefs.font_scale - 1.25).abs() < 1e-4);
        assert!(prefs.reduced_motion);
        assert_eq!(prefs.locale, "fa-IR");
        assert_eq!(
            prefs.extra.get("wallpaper").map(String::as_str),
            Some("night.png")
        );
        let reparsed = SystemPreferences::parse(&prefs.to_conf());
        assert_eq!(reparsed, prefs);
    }

    #[test]
    fn roundtrips_settings_conf_format_with_wisp_and_settings_keys() {
        let settings_conf = concat!(
            "dark_theme=false\n",
            "night_light=true\n",
            "brightness=0.815\n",
            "accent_idx=2\n",
            "accent_rgb=4a7cf5\n",
            "wallpaper_color_slot=3\n",
            "color_style=expressive\n",
            "grid_idx=4\n",
            "themed_icons=false\n",
            "lock_shortcuts=1,6\n",
            "icon_style=3\n",
            "icon_shape=5\n",
            "font_style=2\n",
            "anim_scale_idx=1\n",
            "nav_mode=three_button\n",
            "shiraz_enabled=true\n",
        );

        let prefs = SystemPreferences::parse(settings_conf);
        assert_eq!(prefs.theme, ThemeMode::Light);
        assert_eq!(prefs.accent_idx, 2);
        assert_eq!(prefs.accent_rgb, Some([0x4a, 0x7c, 0xf5]));
        assert_eq!(prefs.wallpaper_color_slot, Some(3));
        assert_eq!(prefs.color_style, "expressive");
        assert_eq!(prefs.grid_idx, 4);
        assert!(!prefs.themed_icons);
        assert_eq!(prefs.lock_shortcuts, [1, 6]);
        assert_eq!(prefs.icon_style, 3);
        assert_eq!(prefs.icon_shape, 5);
        assert_eq!(prefs.font_style, 2);
        assert_eq!(prefs.anim_scale_idx, 1);
        assert!((prefs.anim_scale() - 0.5).abs() < 1e-6);

        // Non-SDK Settings keys are preserved intact in `extra`.
        assert_eq!(prefs.extra.get("night_light").map(String::as_str), Some("true"));
        assert_eq!(prefs.extra.get("brightness").map(String::as_str), Some("0.815"));
        assert_eq!(
            prefs.extra.get("nav_mode").map(String::as_str),
            Some("three_button")
        );
        assert_eq!(
            prefs.extra.get("shiraz_enabled").map(String::as_str),
            Some("true")
        );

        let serialized = prefs.to_conf();
        assert!(serialized.contains("dark_theme=false\n"));
        assert!(serialized.contains("theme=light\n"));
        assert!(serialized.contains("accent_rgb=4a7cf5\n"));
        assert!(serialized.contains("wallpaper_color_slot=3\n"));
        assert!(serialized.contains("color_style=expressive\n"));
        assert!(serialized.contains("lock_shortcuts=1,6\n"));
        assert!(serialized.contains("nav_mode=three_button\n"));

        let reparsed = SystemPreferences::parse(&serialized);
        assert_eq!(reparsed, prefs);
    }

    #[test]
    fn handles_empty_optional_fields_clamping_and_all_color_styles() {
        for style in COLOR_STYLES {
            let p = SystemPreferences::parse(&format!("color_style={style}\n"));
            assert_eq!(p.color_style, style);
        }

        let input = concat!(
            "accent_idx=99\n",
            "accent_rgb=\n",
            "wallpaper_color_slot=\n",
            "color_style=unknown_style\n",
            "grid_idx=42\n",
            "lock_shortcuts=99,88\n",
            "icon_style=99\n",
            "icon_shape=99\n",
            "font_style=99\n",
            "anim_scale_idx=99\n",
        );
        let prefs = SystemPreferences::parse(input);
        assert_eq!(prefs.accent_idx, 3);
        assert_eq!(prefs.accent_rgb, None);
        assert_eq!(prefs.wallpaper_color_slot, None);
        assert_eq!(prefs.color_style, "tonal_spot");
        assert_eq!(prefs.grid_idx, 5);
        assert_eq!(prefs.lock_shortcuts, [6, 6]);
        assert_eq!(prefs.icon_style, 6);
        assert_eq!(prefs.icon_shape, 6);
        assert_eq!(prefs.font_style, 3);
        assert_eq!(prefs.anim_scale_idx, 4);
        assert!((prefs.anim_scale() - 2.0).abs() < 1e-6);

        let conf = prefs.to_conf();
        assert!(conf.contains("accent_rgb=\n"));
        assert!(conf.contains("wallpaper_color_slot=\n"));
    }

    #[test]
    fn anim_scale_respects_reduced_motion_and_indices() {
        let mut prefs = SystemPreferences::default();
        assert_eq!(prefs.anim_scale_idx, 2);
        assert!((prefs.anim_scale() - 1.0).abs() < 1e-6);

        for (idx, expected) in [0.0_f32, 0.5, 1.0, 1.5, 2.0].into_iter().enumerate() {
            prefs.anim_scale_idx = idx;
            assert!((prefs.anim_scale() - expected).abs() < 1e-6);
        }

        prefs.anim_scale_idx = 4;
        prefs.reduced_motion = true;
        assert_eq!(prefs.anim_scale(), 0.0);
    }

    #[test]
    fn save_to_writes_atomically_and_cleans_tmp() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "spectre-sdk-theme-test-{}-{nonce}",
            std::process::id()
        ));
        let path = dir.join("settings.conf");
        let prefs = SystemPreferences {
            theme: ThemeMode::Light,
            accent_rgb: Some([0x12, 0x34, 0x56]),
            color_style: "vibrant".into(),
            ..SystemPreferences::default()
        };
        prefs.save_to(&path).unwrap();

        assert!(path.exists());
        assert!(!path.with_extension("conf.tmp").exists());
        let loaded = SystemPreferences::load_from(&path);
        assert_eq!(loaded, prefs);

        let _ = fs::remove_dir_all(&dir);
    }
}
