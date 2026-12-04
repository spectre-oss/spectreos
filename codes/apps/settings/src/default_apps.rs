//! Freedesktop Default Applications support for SpectreOS Settings and Wisp.
//!
//! Implements:
//! - MIME Apps Specification v1.0.1 (`docs/freedesktop/mime-apps/index.md`):
//!   lookup order across `$XDG_CONFIG_HOME`, `$XDG_CONFIG_DIRS`, `$XDG_DATA_HOME/applications`,
//!   and `$XDG_DATA_DIRS/applications` (including `$desktop-mimeapps.list` for each component of
//!   `$XDG_CURRENT_DESKTOP`), `[Default Applications]`, `[Added Associations]`,
//!   `[Removed Associations]`, association verification, and atomic user overrides in
//!   `$XDG_CONFIG_HOME/mimeapps.list`.
//! - Application Intents Specification v0.1 (`docs/freedesktop/intent-apps/index.md`) and
//!   Terminal Intent (`docs/freedesktop/terminal-intent/index.md`):
//!   `intentapps.list` lookup and user overrides for `org.freedesktop.Terminal1`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use bhoo::SystemIcon;

/// Standard mobile / desktop default-app roles exposed in Settings -> Apps -> Default apps
/// and queried by Wisp when resolving built-in/dock apps and URI/MIME handlers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DefaultAppRole {
    Browser,
    Phone,
    Messaging,
    Email,
    Files,
    Calendar,
    Gallery,
    Music,
    Video,
    Terminal,
    ApkInstaller,
}

impl DefaultAppRole {
    pub const ALL: &'static [Self] = &[
        Self::Browser,
        Self::Phone,
        Self::Messaging,
        Self::Email,
        Self::Files,
        Self::Calendar,
        Self::Gallery,
        Self::Music,
        Self::Video,
        Self::Terminal,
        Self::ApkInstaller,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Browser => "Browser app",
            Self::Phone => "Phone app",
            Self::Messaging => "SMS app",
            Self::Email => "Email app",
            Self::Files => "File manager",
            Self::Calendar => "Calendar app",
            Self::Gallery => "Photos & images",
            Self::Music => "Music & audio",
            Self::Video => "Video player",
            Self::Terminal => "Terminal app",
            Self::ApkInstaller => "APK installer",
        }
    }

    pub fn icon(self) -> SystemIcon {
        match self {
            Self::Browser => SystemIcon::Language,
            Self::Phone => SystemIcon::Ring,
            Self::Messaging => SystemIcon::NotificationsActive,
            Self::Email => SystemIcon::NotificationsActive,
            Self::Files => SystemIcon::Storage,
            Self::Calendar => SystemIcon::History,
            Self::Gallery => SystemIcon::Camera,
            Self::Music => SystemIcon::MusicNote,
            Self::Video => SystemIcon::ScreenCast,
            Self::Terminal => SystemIcon::Widgets,
            Self::ApkInstaller => SystemIcon::AppsGrid,
        }
    }

    /// Canonical Freedesktop MIME types governed by this role (`mimeapps.list`).
    pub fn mime_types(self) -> &'static [&'static str] {
        match self {
            Self::Browser => &[
                "x-scheme-handler/http",
                "x-scheme-handler/https",
                "text/html",
                "application/xhtml+xml",
            ],
            Self::Phone => &["x-scheme-handler/tel", "x-scheme-handler/callto"],
            Self::Messaging => &["x-scheme-handler/sms", "x-scheme-handler/smsto"],
            Self::Email => &["x-scheme-handler/mailto", "message/rfc822"],
            Self::Files => &["inode/directory"],
            Self::Calendar => &["text/calendar"],
            Self::Gallery => &["image/jpeg", "image/png", "image/webp"],
            Self::Music => &["audio/mpeg", "audio/flac", "audio/ogg"],
            Self::Video => &["video/mp4", "video/webm", "video/x-matroska"],
            Self::Terminal => &[],
            Self::ApkInstaller => &["application/vnd.android.package-archive"],
        }
    }

    /// Freedesktop Application Intent ID when this role uses `intentapps.list`.
    pub fn intent_id(self) -> Option<&'static str> {
        match self {
            Self::Terminal => Some("org.freedesktop.Terminal1"),
            _ => None,
        }
    }

    /// Secondary desktop category match used to discover candidate apps when a `.desktop`
    /// entry does not yet declare `Implements=org.freedesktop.Terminal1;` or every MIME type.
    pub fn fallback_category(self) -> Option<&'static str> {
        match self {
            Self::Browser => Some("WebBrowser"),
            Self::Phone => Some("Telephony"),
            Self::Email => Some("Email"),
            Self::Files => Some("FileManager"),
            Self::Calendar => Some("Calendar"),
            Self::Terminal => Some("TerminalEmulator"),
            _ => None,
        }
    }
}

/// Candidate application discovered from XDG `.desktop` entries for a role.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefaultAppCandidate {
    /// Desktop File ID (e.g. `org.gnome.Epiphany.desktop`).
    pub desktop_id: String,
    /// Localized display name from `Name=`.
    pub name: String,
    /// Optional icon name from `Icon=`.
    pub icon: Option<String>,
}

/// Parsed representation of a single `mimeapps.list` or `intentapps.list` file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MimeAppsFile {
    pub defaults: BTreeMap<String, Vec<String>>,
    pub added: BTreeMap<String, Vec<String>>,
    pub removed: BTreeMap<String, Vec<String>>,
    /// Any additional INI groups preserved verbatim on write (e.g. intent scope groups).
    pub extra_groups: BTreeMap<String, BTreeMap<String, String>>,
}

impl MimeAppsFile {
    pub fn parse(content: &str) -> Self {
        let mut out = Self::default();
        let mut group = String::new();
        for raw_line in content.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                group = line[1..line.len() - 1].trim().to_string();
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim().to_string();
            if key.is_empty() {
                continue;
            }
            let val = v.trim();
            match group.as_str() {
                "Default Applications" => {
                    let ids = split_desktop_id_list(val);
                    if !ids.is_empty() {
                        out.defaults.insert(key, ids);
                    }
                }
                "Added Associations" => {
                    let ids = split_desktop_id_list(val);
                    if !ids.is_empty() {
                        out.added.insert(key, ids);
                    }
                }
                "Removed Associations" => {
                    let ids = split_desktop_id_list(val);
                    if !ids.is_empty() {
                        out.removed.insert(key, ids);
                    }
                }
                "" => {}
                other => {
                    out.extra_groups
                        .entry(other.to_string())
                        .or_default()
                        .insert(key, val.to_string());
                }
            }
        }
        out
    }

    pub fn serialize(&self, include_associations: bool) -> String {
        let mut out = String::new();
        if !self.defaults.is_empty() {
            out.push_str("[Default Applications]\n");
            for (mime, ids) in &self.defaults {
                if !ids.is_empty() {
                    out.push_str(mime);
                    out.push('=');
                    for id in ids {
                        out.push_str(id);
                        out.push(';');
                    }
                    out.push('\n');
                }
            }
        }
        if include_associations && !self.added.is_empty() {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str("[Added Associations]\n");
            for (mime, ids) in &self.added {
                if !ids.is_empty() {
                    out.push_str(mime);
                    out.push('=');
                    for id in ids {
                        out.push_str(id);
                        out.push(';');
                    }
                    out.push('\n');
                }
            }
        }
        if include_associations && !self.removed.is_empty() {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str("[Removed Associations]\n");
            for (mime, ids) in &self.removed {
                if !ids.is_empty() {
                    out.push_str(mime);
                    out.push('=');
                    for id in ids {
                        out.push_str(id);
                        out.push(';');
                    }
                    out.push('\n');
                }
            }
        }
        for (group, kv) in &self.extra_groups {
            if kv.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push('\n');
            }
            out.push('[');
            out.push_str(group);
            out.push_str("]\n");
            for (k, v) in kv {
                out.push_str(k);
                out.push('=');
                out.push_str(v);
                out.push('\n');
            }
        }
        out
    }

    /// Set `desktop_id` as the preferred default for `key`, preserving existing fallbacks.
    pub fn set_default_for_key(&mut self, key: &str, desktop_id: &str, ensure_added: bool) {
        let entry = self.defaults.entry(key.to_string()).or_default();
        entry.retain(|id| id != desktop_id);
        entry.insert(0, desktop_id.to_string());

        if let Some(rem) = self.removed.get_mut(key) {
            rem.retain(|id| id != desktop_id);
            if rem.is_empty() {
                self.removed.remove(key);
            }
        }
        if ensure_added {
            let added = self.added.entry(key.to_string()).or_default();
            if !added.iter().any(|id| id == desktop_id) {
                added.insert(0, desktop_id.to_string());
            }
        }
    }
}

#[derive(Clone, Debug)]
struct ScannedDesktop {
    id: String,
    name: String,
    icon: Option<String>,
    mime_types: Vec<String>,
    implements: Vec<String>,
    categories: Vec<String>,
    dir_index: usize,
}

#[derive(Clone, Debug)]
struct LayeredList {
    file: MimeAppsFile,
    desktop_specific: bool,
    /// Matching index in `app_dirs` when this list lives in an `applications/` dir.
    app_dir_index: Option<usize>,
}

/// Live Freedesktop Default Applications resolver and editor.
#[derive(Clone, Debug, Default)]
pub struct DefaultAppsState {
    apps: HashMap<String, ScannedDesktop>,
    app_order: Vec<String>,
    mime_lists: Vec<LayeredList>,
    intent_lists: Vec<LayeredList>,
    candidates_by_role: HashMap<DefaultAppRole, Vec<DefaultAppCandidate>>,
    defaults_by_role: HashMap<DefaultAppRole, String>,
    config_home: Option<PathBuf>,
    last_stamp: u64,
}

impl DefaultAppsState {
    /// Discover installed `.desktop` entries, `mimeapps.list`, and `intentapps.list`
    /// according to XDG Base Directory v0.8, MIME Apps v1.0.1, and Application Intents v0.1.
    pub fn load() -> Self {
        #[cfg(target_arch = "wasm32")]
        {
            Self::demo_fallback()
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let env_dirs = XdgPaths::from_env();
            Self::load_from_paths(&env_dirs)
        }
    }

    /// Reload only if `$XDG_CONFIG_HOME/mimeapps.list` or `intentapps.list` mtime changed.
    pub fn reload_if_changed(&mut self) -> bool {
        #[cfg(target_arch = "wasm32")]
        {
            false
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let paths = XdgPaths::from_env();
            let stamp = paths.compute_stamp();
            if stamp == self.last_stamp && !self.apps.is_empty() {
                return false;
            }
            *self = Self::load_from_paths(&paths);
            true
        }
    }

    pub fn load_from_paths(paths: &XdgPaths) -> Self {
        let mut apps = HashMap::new();
        let mut app_order = Vec::new();
        for (dir_idx, dir) in paths.app_dirs.iter().enumerate() {
            scan_desktop_dir(dir, dir_idx, &mut apps, &mut app_order);
        }

        let mut mime_lists = Vec::new();
        for (path, desktop_specific, app_dir_index) in paths.mimeapps_search_order() {
            let file = std::fs::read_to_string(&path)
                .map(|s| MimeAppsFile::parse(&s))
                .unwrap_or_default();
            mime_lists.push(LayeredList {
                file,
                desktop_specific,
                app_dir_index,
            });
        }

        let mut intent_lists = Vec::new();
        for (path, desktop_specific, app_dir_index) in paths.intentapps_search_order() {
            let file = std::fs::read_to_string(&path)
                .map(|s| MimeAppsFile::parse(&s))
                .unwrap_or_default();
            intent_lists.push(LayeredList {
                file,
                desktop_specific,
                app_dir_index,
            });
        }

        let mut state = Self {
            apps,
            app_order,
            mime_lists,
            intent_lists,
            candidates_by_role: HashMap::new(),
            defaults_by_role: HashMap::new(),
            config_home: paths.config_home.clone(),
            last_stamp: paths.compute_stamp(),
        };
        state.recompute_roles();
        state
    }

    #[cfg(target_arch = "wasm32")]
    fn demo_fallback() -> Self {
        let mut state = Self::default();
        let demo = [
            (DefaultAppRole::Browser, "org.gnome.Epiphany.desktop", "Web"),
            (DefaultAppRole::Phone, "org.gnome.Calls.desktop", "Calls"),
            (DefaultAppRole::Files, "org.spectreos.Files.desktop", "Files"),
            (DefaultAppRole::Terminal, "org.gnome.Console.desktop", "Console"),
            (
                DefaultAppRole::ApkInstaller,
                "org.spectreos.ShirazInstaller.desktop",
                "Shiraz APK Installer",
            ),
        ];
        for (role, id, name) in demo {
            state.candidates_by_role.insert(
                role,
                vec![DefaultAppCandidate {
                    desktop_id: id.into(),
                    name: name.into(),
                    icon: None,
                }],
            );
            state.defaults_by_role.insert(role, id.into());
        }
        state
    }

    fn recompute_roles(&mut self) {
        self.candidates_by_role.clear();
        self.defaults_by_role.clear();

        for &role in DefaultAppRole::ALL {
            let mut seen = HashSet::new();
            let mut candidates = Vec::new();

            if let Some(intent) = role.intent_id() {
                for id in self.associated_apps_for_intent(intent, role.fallback_category()) {
                    if seen.insert(id.clone())
                        && let Some(app) = self.apps.get(&id)
                    {
                        candidates.push(DefaultAppCandidate {
                            desktop_id: app.id.clone(),
                            name: app.name.clone(),
                            icon: app.icon.clone(),
                        });
                    }
                }
                if let Some(def) = self.resolve_intent_default(intent, role.fallback_category()) {
                    self.defaults_by_role.insert(role, def);
                }
            } else {
                for &mime in role.mime_types() {
                    for id in self.associated_apps_for_mime(mime) {
                        if seen.insert(id.clone())
                            && let Some(app) = self.apps.get(&id)
                        {
                            candidates.push(DefaultAppCandidate {
                                desktop_id: app.id.clone(),
                                name: app.name.clone(),
                                icon: app.icon.clone(),
                            });
                        }
                    }
                }
                if let Some(cat) = role.fallback_category() {
                    for id in &self.app_order {
                        if let Some(app) = self.apps.get(id)
                            && app.categories.iter().any(|c| c.eq_ignore_ascii_case(cat))
                            && seen.insert(app.id.clone())
                        {
                            candidates.push(DefaultAppCandidate {
                                desktop_id: app.id.clone(),
                                name: app.name.clone(),
                                icon: app.icon.clone(),
                            });
                        }
                    }
                }
                let default_id = role
                    .mime_types()
                    .iter()
                    .find_map(|&mime| self.resolve_mime_default(mime))
                    .or_else(|| candidates.first().map(|c| c.desktop_id.clone()));
                if let Some(def) = default_id {
                    self.defaults_by_role.insert(role, def);
                }
            }

            candidates.sort_by(|a, b| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
                    .then_with(|| a.desktop_id.cmp(&b.desktop_id))
            });
            self.candidates_by_role.insert(role, candidates);
        }
    }

    /// MIME Apps Spec §3 algorithm: list associated Desktop File IDs for `mime_type`
    /// in preference order, honoring `[Added Associations]`, `[Removed Associations]`,
    /// and `.desktop` `MimeType=` declarations.
    pub fn associated_apps_for_mime(&self, mime_type: &str) -> Vec<String> {
        let mut results: Vec<String> = Vec::new();
        let mut blacklist: HashSet<String> = HashSet::new();

        for layer in &self.mime_lists {
            if !layer.desktop_specific {
                if let Some(added) = layer.file.added.get(mime_type) {
                    for id in added {
                        if !blacklist.contains(id)
                            && self.apps.contains_key(id)
                            && !results.iter().any(|r| r == id)
                        {
                            results.push(id.clone());
                        }
                    }
                }
                if let Some(removed) = layer.file.removed.get(mime_type) {
                    for id in removed {
                        blacklist.insert(id.clone());
                    }
                }
            }

            if let Some(dir_idx) = layer.app_dir_index {
                for id in &self.app_order {
                    let Some(app) = self.apps.get(id) else {
                        continue;
                    };
                    if app.dir_index != dir_idx {
                        continue;
                    }
                    if !blacklist.contains(id)
                        && app.mime_types.iter().any(|m| m.eq_ignore_ascii_case(mime_type))
                        && !results.iter().any(|r| r == id)
                    {
                        results.push(id.clone());
                    }
                    blacklist.insert(id.clone());
                }
            }
        }

        // Also include any remaining desktop dirs that had no mimeapps.list layer entry.
        for id in &self.app_order {
            if blacklist.contains(id) {
                continue;
            }
            if let Some(app) = self.apps.get(id)
                && app.mime_types.iter().any(|m| m.eq_ignore_ascii_case(mime_type))
                && !results.iter().any(|r| r == id)
            {
                results.push(id.clone());
            }
        }

        results
    }

    /// MIME Apps Spec §4 algorithm: determine the default Desktop File ID for `mime_type`.
    pub fn resolve_mime_default(&self, mime_type: &str) -> Option<String> {
        let associated = self.associated_apps_for_mime(mime_type);
        let assoc_set: HashSet<&str> = associated.iter().map(String::as_str).collect();

        for layer in &self.mime_lists {
            if let Some(ids) = layer.file.defaults.get(mime_type) {
                for id in ids {
                    if self.apps.contains_key(id) && assoc_set.contains(id.as_str()) {
                        return Some(id.clone());
                    }
                }
            }
        }

        associated.into_iter().next()
    }

    /// Resolve the default Desktop File ID for a URI string (e.g. `https://...`, `tel:...`).
    pub fn resolve_uri_default(&self, uri: &str) -> Option<String> {
        let scheme = uri.split_once(':')?.0.trim().to_ascii_lowercase();
        if scheme.is_empty() {
            return None;
        }
        let mime = format!("x-scheme-handler/{scheme}");
        self.resolve_mime_default(&mime)
    }

    fn associated_apps_for_intent(
        &self,
        intent: &str,
        fallback_category: Option<&str>,
    ) -> Vec<String> {
        let mut results = Vec::new();
        for id in &self.app_order {
            if let Some(app) = self.apps.get(id)
                && (app.implements.iter().any(|i| i == intent)
                    || fallback_category.is_some_and(|cat| {
                        app.categories.iter().any(|c| c.eq_ignore_ascii_case(cat))
                    }))
            {
                results.push(id.clone());
            }
        }
        results
    }

    /// Application Intents Spec §3 algorithm: determine the default Desktop File ID for `intent`.
    pub fn resolve_intent_default(
        &self,
        intent: &str,
        fallback_category: Option<&str>,
    ) -> Option<String> {
        let associated = self.associated_apps_for_intent(intent, fallback_category);
        let assoc_set: HashSet<&str> = associated.iter().map(String::as_str).collect();

        for layer in &self.intent_lists {
            if let Some(ids) = layer.file.defaults.get(intent) {
                for id in ids {
                    if self.apps.contains_key(id) && assoc_set.contains(id.as_str()) {
                        return Some(id.clone());
                    }
                }
            }
        }

        associated.into_iter().next()
    }

    pub fn default_desktop_id(&self, role: DefaultAppRole) -> Option<&str> {
        self.defaults_by_role.get(&role).map(String::as_str)
    }

    pub fn default_app(&self, role: DefaultAppRole) -> Option<&DefaultAppCandidate> {
        let id = self.default_desktop_id(role)?;
        self.candidates_for_role(role)
            .iter()
            .find(|c| c.desktop_id == id)
    }

    pub fn candidates_for_role(&self, role: DefaultAppRole) -> &[DefaultAppCandidate] {
        self.candidates_by_role
            .get(&role)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Persist a new default application for `role` into `$XDG_CONFIG_HOME/mimeapps.list`
    /// (or `$XDG_CONFIG_HOME/intentapps.list` for intent-backed roles like Terminal)
    /// and update in-memory state immediately.
    pub fn set_default(&mut self, role: DefaultAppRole, desktop_id: &str) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        {
            self.defaults_by_role.insert(role, desktop_id.to_string());
            Ok(())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let cfg_dir = self
                .config_home
                .clone()
                .or_else(crate::xdg_config_home)
                .ok_or_else(|| "XDG_CONFIG_HOME is not available".to_string())?;
            std::fs::create_dir_all(&cfg_dir)
                .map_err(|e| format!("create {}: {e}", cfg_dir.display()))?;

            if let Some(intent) = role.intent_id() {
                let target = cfg_dir.join("intentapps.list");
                let mut parsed = std::fs::read_to_string(&target)
                    .map(|s| MimeAppsFile::parse(&s))
                    .unwrap_or_default();
                parsed.set_default_for_key(intent, desktop_id, false);
                atomic_write(&target, &parsed.serialize(false))?;
            } else {
                let target = cfg_dir.join("mimeapps.list");
                let mut parsed = std::fs::read_to_string(&target)
                    .map(|s| MimeAppsFile::parse(&s))
                    .unwrap_or_default();
                let app_mimes = self
                    .apps
                    .get(desktop_id)
                    .map(|a| a.mime_types.as_slice())
                    .unwrap_or(&[]);
                for &mime in role.mime_types() {
                    let declared = app_mimes.iter().any(|m| m.eq_ignore_ascii_case(mime));
                    parsed.set_default_for_key(mime, desktop_id, !declared);
                }
                atomic_write(&target, &parsed.serialize(true))?;
            }

            let paths = XdgPaths::from_env_with_config_home(cfg_dir);
            *self = Self::load_from_paths(&paths);
            Ok(())
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn atomic_write(path: &Path, body: &str) -> Result<(), String> {
    let tmp = path.with_extension("list.tmp");
    std::fs::write(&tmp, body).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("rename {}: {e}", path.display()))
}

/// XDG search paths for MIME Apps v1.0.1 and Application Intents v0.1.
#[derive(Clone, Debug)]
pub struct XdgPaths {
    pub config_home: Option<PathBuf>,
    pub config_dirs: Vec<PathBuf>,
    pub data_home: Option<PathBuf>,
    pub app_dirs: Vec<PathBuf>,
    pub desktops: Vec<String>,
}

impl XdgPaths {
    pub fn from_env() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let config_home = crate::xdg_config_home();
        #[cfg(target_arch = "wasm32")]
        let config_home = None;
        Self::from_env_with_config_home_opt(config_home)
    }

    pub fn from_env_with_config_home(config_home: PathBuf) -> Self {
        Self::from_env_with_config_home_opt(Some(config_home))
    }

    fn from_env_with_config_home_opt(config_home: Option<PathBuf>) -> Self {
        let config_dirs: Vec<PathBuf> = std::env::var("XDG_CONFIG_DIRS")
            .ok()
            .filter(|s| !s.is_empty())
            .map(|s| s.split(':').filter(|p| !p.is_empty()).map(PathBuf::from).collect())
            .unwrap_or_else(|| vec![PathBuf::from("/etc/xdg")]);

        let data_home = std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));

        let mut app_dirs = Vec::new();
        if let Some(ref dh) = data_home {
            app_dirs.push(dh.join("applications"));
        }
        let data_dirs = std::env::var("XDG_DATA_DIRS")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                "/run/current-system/sw/share:/usr/local/share:/usr/share".to_string()
            });
        for d in data_dirs.split(':').filter(|p| !p.is_empty()) {
            let candidate = PathBuf::from(d).join("applications");
            if !app_dirs.contains(&candidate) {
                app_dirs.push(candidate);
            }
        }

        let desktops: Vec<String> = std::env::var("XDG_CURRENT_DESKTOP")
            .unwrap_or_default()
            .split(':')
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        Self {
            config_home,
            config_dirs,
            data_home,
            app_dirs,
            desktops,
        }
    }

    /// Returns `(path, desktop_specific, app_dir_index)` in exact MIME Apps Spec §2 order.
    pub fn mimeapps_search_order(&self) -> Vec<(PathBuf, bool, Option<usize>)> {
        let mut out = Vec::new();
        if let Some(ref ch) = self.config_home {
            for d in &self.desktops {
                out.push((ch.join(format!("{d}-mimeapps.list")), true, None));
            }
            out.push((ch.join("mimeapps.list"), false, None));
        }
        for cd in &self.config_dirs {
            for d in &self.desktops {
                out.push((cd.join(format!("{d}-mimeapps.list")), true, None));
            }
            out.push((cd.join("mimeapps.list"), false, None));
        }
        for (idx, ad) in self.app_dirs.iter().enumerate() {
            for d in &self.desktops {
                out.push((ad.join(format!("{d}-mimeapps.list")), true, Some(idx)));
            }
            out.push((ad.join("mimeapps.list"), false, Some(idx)));
        }
        out
    }

    /// Returns `(path, desktop_specific, app_dir_index)` in exact Application Intents Spec §2 order.
    pub fn intentapps_search_order(&self) -> Vec<(PathBuf, bool, Option<usize>)> {
        let mut out = Vec::new();
        if let Some(ref ch) = self.config_home {
            for d in &self.desktops {
                out.push((ch.join(format!("{d}-intentapps.list")), true, None));
            }
            out.push((ch.join("intentapps.list"), false, None));
        }
        for cd in &self.config_dirs {
            for d in &self.desktops {
                out.push((cd.join(format!("{d}-intentapps.list")), true, None));
            }
            out.push((cd.join("intentapps.list"), false, None));
        }
        for (idx, ad) in self.app_dirs.iter().enumerate() {
            // Intent Apps spec §2 skips $XDG_DATA_HOME/applications; only system data dirs apply.
            if self
                .data_home
                .as_ref()
                .is_some_and(|dh| ad == &dh.join("applications"))
            {
                continue;
            }
            for d in &self.desktops {
                out.push((ad.join(format!("{d}-intentapps.list")), true, Some(idx)));
            }
            out.push((ad.join("intentapps.list"), false, Some(idx)));
        }
        out
    }

    fn compute_stamp(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        let mix = |h: &mut u64, v: u64| {
            *h ^= v;
            *h = h.wrapping_mul(0x0000_0100_0000_01b3);
        };
        if let Some(ref ch) = self.config_home {
            for name in ["mimeapps.list", "intentapps.list"] {
                if let Ok(meta) = std::fs::metadata(ch.join(name))
                    && let Ok(mt) = meta.modified()
                    && let Ok(dur) = mt.duration_since(std::time::UNIX_EPOCH)
                {
                    mix(&mut h, dur.as_secs());
                    mix(&mut h, dur.subsec_nanos() as u64);
                }
            }
        }
        for dir in &self.app_dirs {
            if let Ok(meta) = std::fs::metadata(dir)
                && let Ok(mt) = meta.modified()
                && let Ok(dur) = mt.duration_since(std::time::UNIX_EPOCH)
            {
                mix(&mut h, dur.as_secs());
            }
        }
        h
    }
}

fn split_desktop_id_list(raw: &str) -> Vec<String> {
    raw.split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect()
}

fn scan_desktop_dir(
    dir: &Path,
    dir_index: usize,
    apps: &mut HashMap<String, ScannedDesktop>,
    order: &mut Vec<String>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "desktop"))
        .collect();
    files.sort();

    for path in files {
        let Some(id) = path.file_name().and_then(|s| s.to_str()).map(ToString::to_string) else {
            continue;
        };
        if apps.contains_key(&id) {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        if let Some(parsed) = parse_desktop_for_defaults(&id, &content, dir_index) {
            order.push(id.clone());
            apps.insert(id, parsed);
        }
    }
}

fn parse_desktop_for_defaults(
    id: &str,
    content: &str,
    dir_index: usize,
) -> Option<ScannedDesktop> {
    let mut in_main = false;
    let mut is_app = false;
    let mut hidden = false;
    let mut name: Option<String> = None;
    let mut icon: Option<String> = None;
    let mut mime_types = Vec::new();
    let mut implements = Vec::new();
    let mut categories = Vec::new();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "Type" => is_app = val == "Application",
            "Hidden" => hidden = val.eq_ignore_ascii_case("true"),
            "Name" if name.is_none() => name = Some(val.to_string()),
            "Icon" if icon.is_none() && !val.is_empty() => icon = Some(val.to_string()),
            "MimeType" => mime_types = split_desktop_id_list(val),
            "Implements" => implements = split_desktop_id_list(val),
            "Categories" => categories = split_desktop_id_list(val),
            _ => {}
        }
    }

    if !is_app || hidden {
        return None;
    }
    let name = name.filter(|s| !s.is_empty())?;
    Some(ScannedDesktop {
        id: id.to_string(),
        name,
        icon,
        mime_types,
        implements,
        categories,
        dir_index,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "spectre-default-apps-test-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn mimeapps_precedence_added_removed_and_write() {
        let root = temp_dir("mime");
        let cfg_home = root.join("config");
        let sys_apps = root.join("sys/applications");
        std::fs::create_dir_all(&cfg_home).unwrap();
        std::fs::create_dir_all(&sys_apps).unwrap();

        std::fs::write(
            sys_apps.join("epiphany.desktop"),
            "[Desktop Entry]\nType=Application\nName=Web\nMimeType=x-scheme-handler/http;x-scheme-handler/https;text/html;\n",
        )
        .unwrap();
        std::fs::write(
            sys_apps.join("firefox.desktop"),
            "[Desktop Entry]\nType=Application\nName=Firefox\nMimeType=x-scheme-handler/http;x-scheme-handler/https;text/html;\n",
        )
        .unwrap();
        std::fs::write(
            sys_apps.join("mimeapps.list"),
            "[Default Applications]\nx-scheme-handler/http=epiphany.desktop;\nx-scheme-handler/https=epiphany.desktop;\n",
        )
        .unwrap();

        let paths = XdgPaths {
            config_home: Some(cfg_home.clone()),
            config_dirs: vec![],
            data_home: Some(root.join("data")),
            app_dirs: vec![sys_apps],
            desktops: vec!["wisp".into(), "spectreos".into()],
        };

        let mut state = DefaultAppsState::load_from_paths(&paths);
        assert_eq!(
            state.default_desktop_id(DefaultAppRole::Browser),
            Some("epiphany.desktop")
        );
        assert_eq!(state.candidates_for_role(DefaultAppRole::Browser).len(), 2);

        // User selects Firefox as default browser -> writes $XDG_CONFIG_HOME/mimeapps.list
        let target = cfg_home.join("mimeapps.list");
        let mut file = MimeAppsFile::default();
        for &mime in DefaultAppRole::Browser.mime_types() {
            file.set_default_for_key(mime, "firefox.desktop", false);
        }
        std::fs::write(&target, file.serialize(true)).unwrap();

        state = DefaultAppsState::load_from_paths(&paths);
        assert_eq!(
            state.default_desktop_id(DefaultAppRole::Browser),
            Some("firefox.desktop")
        );
        assert_eq!(
            state.resolve_uri_default("https://spectreos.org").as_deref(),
            Some("firefox.desktop")
        );

        // Desktop-specific override beats generic user mimeapps.list (Spec §2)
        std::fs::write(
            cfg_home.join("wisp-mimeapps.list"),
            "[Default Applications]\nx-scheme-handler/http=epiphany.desktop;\n",
        )
        .unwrap();
        state = DefaultAppsState::load_from_paths(&paths);
        assert_eq!(
            state.resolve_mime_default("x-scheme-handler/http").as_deref(),
            Some("epiphany.desktop")
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn intentapps_resolves_terminal_intent() {
        let root = temp_dir("intent");
        let cfg_home = root.join("config");
        let sys_apps = root.join("sys/applications");
        std::fs::create_dir_all(&cfg_home).unwrap();
        std::fs::create_dir_all(&sys_apps).unwrap();

        std::fs::write(
            sys_apps.join("org.gnome.Console.desktop"),
            "[Desktop Entry]\nType=Application\nName=Console\nImplements=org.freedesktop.Terminal1;\nCategories=System;TerminalEmulator;\n",
        )
        .unwrap();
        std::fs::write(
            sys_apps.join("foot.desktop"),
            "[Desktop Entry]\nType=Application\nName=Foot\nImplements=org.freedesktop.Terminal1;\nCategories=System;TerminalEmulator;\n",
        )
        .unwrap();
        std::fs::write(
            cfg_home.join("intentapps.list"),
            "[Default Applications]\norg.freedesktop.Terminal1=foot.desktop;\n",
        )
        .unwrap();

        let paths = XdgPaths {
            config_home: Some(cfg_home),
            config_dirs: vec![],
            data_home: Some(root.join("data")),
            app_dirs: vec![sys_apps],
            desktops: vec!["wisp".into()],
        };

        let state = DefaultAppsState::load_from_paths(&paths);
        assert_eq!(
            state.default_desktop_id(DefaultAppRole::Terminal),
            Some("foot.desktop")
        );
        assert_eq!(state.candidates_for_role(DefaultAppRole::Terminal).len(), 2);

        let _ = std::fs::remove_dir_all(&root);
    }
}
