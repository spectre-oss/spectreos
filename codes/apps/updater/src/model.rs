//! Data models, channel manifest parser, and preference persistence for SpectreOS Updater.

use std::fmt;

pub const DEFAULT_CACHE_URL: &str = "https://cache.spectre.foo";
pub const TRUSTED_PUBLIC_KEY: &str =
    "cache.spectre.foo-1:PhuFc3DCSqr3OIFfgFxamCpBPgL5akHlBk+o0xpbm18=";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChannelId {
    P4aStable,
    P4aNightly,
    F1Stable,
    F1Nightly,
}

impl ChannelId {
    pub const ALL: &'static [Self] = &[
        Self::P4aStable,
        Self::P4aNightly,
        Self::F1Stable,
        Self::F1Nightly,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::P4aStable => "p4a-stable",
            Self::P4aNightly => "p4a-nightly",
            Self::F1Stable => "f1-stable",
            Self::F1Nightly => "f1-nightly",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::P4aStable => "Pixel 4a · Stable",
            Self::P4aNightly => "Pixel 4a · Nightly",
            Self::F1Stable => "Poco F1 · Stable",
            Self::F1Nightly => "Poco F1 · Nightly",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::P4aStable => "Tested releases for Google Pixel 4a (sunfish)",
            Self::P4aNightly => "Frequent incremental builds for Pixel 4a",
            Self::F1Stable => "Tested releases for Xiaomi Poco F1 (beryllium)",
            Self::F1Nightly => "Frequent incremental builds for Poco F1",
        }
    }

    pub fn from_slug(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "p4a-stable" | "p4a" | "sunfish" => Some(Self::P4aStable),
            "p4a-nightly" => Some(Self::P4aNightly),
            "f1-stable" | "f1" | "beryllium" => Some(Self::F1Stable),
            "f1-nightly" => Some(Self::F1Nightly),
            _ => None,
        }
    }

    pub fn detect_for_hostname(hostname: &str) -> Self {
        let lower = hostname.to_ascii_lowercase();
        if lower.contains("f1") || lower.contains("beryllium") {
            Self::F1Stable
        } else {
            Self::P4aStable
        }
    }
}

impl fmt::Display for ChannelId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.slug())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeepGenerations {
    #[default]
    Last3,
    Last5,
    All,
}

impl KeepGenerations {
    pub const ALL: &'static [Self] = &[Self::Last3, Self::Last5, Self::All];

    pub fn label(self) -> &'static str {
        match self {
            Self::Last3 => "Keep last 3",
            Self::Last5 => "Keep last 5",
            Self::All => "Keep all",
        }
    }

    pub fn keep_count(self) -> Option<usize> {
        match self {
            Self::Last3 => Some(3),
            Self::Last5 => Some(5),
            Self::All => None,
        }
    }

    pub fn as_config_str(self) -> &'static str {
        match self {
            Self::Last3 => "3",
            Self::Last5 => "5",
            Self::All => "all",
        }
    }

    pub fn from_config_str(s: &str) -> Self {
        match s.trim() {
            "5" => Self::Last5,
            "all" | "0" => Self::All,
            _ => Self::Last3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdaterPrefs {
    pub channel: ChannelId,
    pub wifi_only: bool,
    pub auto_check: bool,
    pub keep_generations: KeepGenerations,
    pub cache_url: String,
}

impl Default for UpdaterPrefs {
    fn default() -> Self {
        Self {
            channel: ChannelId::P4aStable,
            wifi_only: true,
            auto_check: true,
            keep_generations: KeepGenerations::Last3,
            cache_url: DEFAULT_CACHE_URL.into(),
        }
    }
}

impl UpdaterPrefs {
    pub fn serialize_conf(&self) -> String {
        format!(
            "channel={}\nwifi_only={}\nauto_check={}\nkeep_generations={}\ncache_url={}\n",
            self.channel.slug(),
            self.wifi_only,
            self.auto_check,
            self.keep_generations.as_config_str(),
            self.cache_url.trim_end_matches('/'),
        )
    }

    pub fn parse_conf(text: &str, default_channel: ChannelId) -> Self {
        let mut prefs = Self {
            channel: default_channel,
            ..Self::default()
        };
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let val = v.trim();
            match k.trim() {
                "channel" => {
                    if let Some(ch) = ChannelId::from_slug(val) {
                        prefs.channel = ch;
                    }
                }
                "wifi_only" => prefs.wifi_only = val != "false" && val != "0",
                "auto_check" => prefs.auto_check = val != "false" && val != "0",
                "keep_generations" => {
                    prefs.keep_generations = KeepGenerations::from_config_str(val);
                }
                "cache_url" if val.starts_with("https://") || val.starts_with("http://") => {
                    prefs.cache_url = val.trim_end_matches('/').to_string();
                }
                _ => {}
            }
        }
        prefs
    }
}

/// Manifest JSON served at `https://cache.spectre.foo/channels/<channel>.json`
/// by `tools/nix-cache` (`spectre-nix-cache push --publish-channel <channel>`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelManifest {
    pub channel: String,
    pub app: String,
    pub version: String,
    pub arch: String,
    pub toplevel: String,
    pub root_store_hash: String,
    pub cache_url: String,
    pub updated_at: i64,
    pub updated_at_iso: String,
}

impl ChannelManifest {
    pub fn short_hash(&self) -> &str {
        if self.root_store_hash.len() >= 10 {
            &self.root_store_hash[..10]
        } else {
            &self.root_store_hash
        }
    }

    pub fn display_date(&self) -> &str {
        if self.updated_at_iso.len() >= 10 {
            &self.updated_at_iso[..10]
        } else if !self.updated_at_iso.is_empty() {
            &self.updated_at_iso
        } else {
            "Recent"
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenerationInfo {
    pub number: u32,
    pub date_label: String,
    pub label: String,
    pub store_path: String,
    pub current: bool,
    pub next_boot: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledApp {
    pub name: &'static str,
    pub version: String,
}

pub(crate) fn parse_app_versions(manifest: &str) -> Vec<InstalledApp> {
    [
        ("calendar", "Calendar"),
        ("files", "Files"),
        ("keyboard", "Keyboard"),
        ("polkit", "Authentication Preview"),
        ("settings", "Settings"),
        ("updater", "System Updater"),
        ("wallpaper", "Wallpaper"),
        ("wisp", "Wisp"),
    ]
    .into_iter()
    .filter_map(|(id, name)| {
        let version = manifest.lines().find_map(|line| {
            let (app, version) = line.split_once(' ')?;
            let version = version.trim();
            (app == id && !version.is_empty()).then_some(version)
        })?;
        Some(InstalledApp { name, version: version.into() })
    })
    .collect()
}

/// Sample inventory shared by the browser and native authentication previews.
pub fn demo_app_versions() -> Vec<InstalledApp> {
    parse_app_versions(
        "calendar 0.3.0\nfiles 0.3.0\nkeyboard 0.3.0\npolkit 0.1.0\n\
         settings 0.3.0\nupdater 0.2.0\nwallpaper 0.2.0\nwisp 0.3.0",
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemProbe {
    pub loaded: bool,
    pub device_name: String,
    pub os_version: String,
    pub kernel_release: String,
    pub arch: String,
    pub current_toplevel: String,
    pub current_generation: Option<u32>,
    pub generations: Vec<GenerationInfo>,
    pub apps: Vec<InstalledApp>,
    pub is_nixos: bool,
}

impl Default for SystemProbe {
    fn default() -> Self {
        Self {
            loaded: false,
            device_name: "SpectreOS Device".into(),
            os_version: "Loading…".into(),
            kernel_release: "Loading…".into(),
            arch: std::env::consts::ARCH.into(),
            current_toplevel: String::new(),
            current_generation: None,
            generations: Vec::new(),
            apps: Vec::new(),
            is_nixos: false,
        }
    }
}

impl SystemProbe {
    pub fn short_toplevel_hash(&self) -> &str {
        extract_store_hash(&self.current_toplevel)
            .map(|h| &h[..h.len().min(10)])
            .unwrap_or("—")
    }
}

pub fn extract_store_hash(store_path: &str) -> Option<&str> {
    let base = store_path.trim_end_matches('/').rsplit('/').next()?;
    let (hash, _) = base.split_once('-')?;
    if hash.len() == 32 { Some(hash) } else { None }
}

#[derive(Clone, Debug, PartialEq)]
pub enum UpdatePhase {
    Idle,
    Checking,
    UpToDate {
        checked_at: String,
        note: Option<String>,
    },
    UpdateAvailable {
        manifest: ChannelManifest,
        checked_at: String,
        delta_hint: String,
    },
    Downloading {
        target_version: String,
        progress: f32,
        stage_label: String,
        detail: String,
    },
    Applying {
        target_version: String,
        detail: String,
    },
    RebootRequired {
        target_version: String,
        toplevel: String,
    },
    Failed {
        message: String,
        detail: Option<String>,
    },
}

impl UpdatePhase {
    pub fn slug(&self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Checking => "checking",
            Self::UpToDate { .. } => "up_to_date",
            Self::UpdateAvailable { .. } => "update_available",
            Self::Downloading { .. } => "downloading",
            Self::Applying { .. } => "applying",
            Self::RebootRequired { .. } => "reboot_required",
            Self::Failed { .. } => "failed",
        }
    }

    pub fn is_busy(&self) -> bool {
        matches!(self, Self::Checking | Self::Downloading { .. } | Self::Applying { .. })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdaterPage {
    #[default]
    Home,
    Apps,
    Generations,
    Preferences,
}

impl UpdaterPage {
    pub fn slug(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Apps => "apps",
            Self::Generations => "generations",
            Self::Preferences => "preferences",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum CheckOutcome {
    AlreadyStaged {
        version: String,
        toplevel: String,
    },
    UpToDate {
        checked_at: String,
        note: Option<String>,
    },
    UpdateAvailable {
        manifest: ChannelManifest,
        checked_at: String,
        delta_hint: String,
    },
    Failed {
        message: String,
        detail: Option<String>,
    },
}

#[derive(Clone, Debug)]
pub enum UpdaterAction {
    None,
    CheckForUpdates {
        request_id: u64,
        channel: ChannelId,
        cache_url: String,
    },
    InstallUpdate {
        request_id: u64,
        manifest: ChannelManifest,
        cache_url: String,
    },
    CancelTransfer,
    RebootNow,
    RollbackGeneration {
        request_id: u64,
        generation: u32,
    },
    CleanOldGenerations {
        request_id: u64,
        keep: Option<usize>,
    },
    RefreshGenerations {
        request_id: u64,
    },
    SavePrefs(UpdaterPrefs),
    Notify {
        title: String,
        body: String,
    },
}

#[derive(Clone, Debug)]
pub enum WorkerEvent {
    RebootFailed(String),
    SystemProbed {
        probe: SystemProbe,
        loaded_prefs: Option<UpdaterPrefs>,
    },
    CheckFinished {
        request_id: u64,
        outcome: CheckOutcome,
    },
    DownloadProgress {
        request_id: u64,
        target_version: String,
        progress: f32,
        stage_label: String,
        detail: String,
    },
    ApplyingPhase {
        request_id: u64,
        target_version: String,
        detail: String,
    },
    InstallFinished {
        request_id: u64,
        result: Result<(String, String), String>,
    },
    RollbackFinished {
        request_id: u64,
        generation: u32,
        result: Result<(), String>,
    },
    GcFinished {
        request_id: u64,
        result: Result<String, String>,
    },
}

/// Zero-dependency parser for the flat JSON manifest emitted by `tools/nix-cache`.
pub fn parse_channel_manifest_json(json: &str) -> Result<ChannelManifest, String> {
    let toplevel = json_string_field(json, "toplevel")
        .filter(|s| s.starts_with("/nix/store/"))
        .ok_or_else(|| "Channel manifest missing valid /nix/store/ toplevel".to_string())?;
    let version = json_string_field(json, "version")
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Channel manifest missing version".to_string())?;
    let channel = json_string_field(json, "channel").unwrap_or_default();
    let app = json_string_field(json, "app").unwrap_or_else(|| "spectreos".into());
    let arch = json_string_field(json, "arch").unwrap_or_else(|| "aarch64-linux".into());
    let root_store_hash = json_string_field(json, "root_store_hash")
        .filter(|s| !s.is_empty())
        .or_else(|| extract_store_hash(&toplevel).map(str::to_string))
        .unwrap_or_default();
    let cache_url = json_string_field(json, "cache_url")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_CACHE_URL.into());
    let updated_at = json_i64_field(json, "updated_at").unwrap_or(0);
    let updated_at_iso = json_string_field(json, "updated_at_iso").unwrap_or_default();

    Ok(ChannelManifest {
        channel,
        app,
        version,
        arch,
        toplevel,
        root_store_hash,
        cache_url,
        updated_at,
        updated_at_iso,
    })
}

fn json_string_field(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let mut rest = json;
    while let Some(idx) = rest.find(&needle) {
        let after_key = &rest[idx + needle.len()..];
        let trimmed = after_key.trim_start();
        let Some(after_colon) = trimmed.strip_prefix(':') else {
            rest = after_key;
            continue;
        };
        let after_colon = after_colon.trim_start();
        let after_quote = after_colon.strip_prefix('"')?;
        let mut out = String::new();
        let mut chars = after_quote.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next()? {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    other => out.push(other),
                }
            } else if ch == '"' {
                return Some(out);
            } else {
                out.push(ch);
            }
        }
        return None;
    }
    None
}

fn json_i64_field(json: &str, key: &str) -> Option<i64> {
    let needle = format!("\"{key}\"");
    let idx = json.find(&needle)?;
    let after = json[idx + needle.len()..].trim_start().strip_prefix(':')?.trim_start();
    let num: String = after
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    num.parse().ok()
}

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_channel_manifest_from_nix_cache_schema() {
        let raw = r#"{
  "channel": "p4a-stable",
  "app": "spectre-p4a",
  "version": "0.2.3-nix-abc12345",
  "arch": "aarch64-linux",
  "toplevel": "/nix/store/00000000000000000000000000000006-nixos-system-spectre-p4a",
  "root_store_hash": "00000000000000000000000000000006",
  "cache_url": "https://cache.spectre.foo",
  "updated_at": 1795641200,
  "updated_at_iso": "2026-11-25T21:00:00Z"
}"#;
        let m = parse_channel_manifest_json(raw).expect("valid channel manifest");
        assert_eq!(m.channel, "p4a-stable");
        assert_eq!(m.app, "spectre-p4a");
        assert_eq!(m.version, "0.2.3-nix-abc12345");
        assert_eq!(m.root_store_hash, "00000000000000000000000000000006");
        assert_eq!(m.short_hash(), "0000000000");
        assert_eq!(m.display_date(), "2026-11-25");
        assert_eq!(m.updated_at, 1795641200);
    }

    #[test]
    fn rejects_manifest_without_store_toplevel() {
        let bad = r#"{"channel":"p4a-stable","version":"1.0","toplevel":"/tmp/evil"}"#;
        assert!(parse_channel_manifest_json(bad).is_err());
    }

    #[test]
    fn prefs_roundtrip() {
        let prefs = UpdaterPrefs {
            channel: ChannelId::F1Nightly,
            wifi_only: false,
            auto_check: true,
            keep_generations: KeepGenerations::Last5,
            cache_url: "https://cache.spectre.foo".into(),
        };
        let conf = prefs.serialize_conf();
        let parsed = UpdaterPrefs::parse_conf(&conf, ChannelId::P4aStable);
        assert_eq!(parsed, prefs);
    }
}
