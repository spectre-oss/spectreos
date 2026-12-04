//! Freedesktop Desktop Entry v1.5 parser and application discovery.

use crate::xdg;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

/// Parsed `[Desktop Entry]` record.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DesktopEntry {
    pub id: String,
    pub path: Option<PathBuf>,
    pub entry_type: String,
    pub name: String,
    pub generic_name: Option<String>,
    pub comment: Option<String>,
    pub exec: String,
    pub icon: Option<String>,
    pub terminal: bool,
    pub no_display: bool,
    pub hidden: bool,
    pub categories: Vec<String>,
    pub keywords: Vec<String>,
    pub mime_types: Vec<String>,
    pub only_show_in: Vec<String>,
    pub startup_wm_class: Option<String>,
}

impl DesktopEntry {
    /// Returns true if this entry should appear in an application launcher / drawer.
    pub fn is_launchable(&self) -> bool {
        self.entry_type == "Application"
            && !self.name.is_empty()
            && !self.exec.is_empty()
            && !self.no_display
            && !self.hidden
    }

    /// Strip Freedesktop `%f/%F/%u/%U/...` field codes from `Exec=` and return argv tokens.
    pub fn exec_argv(&self) -> Vec<String> {
        self.exec
            .split_whitespace()
            .filter(|tok| !(tok.starts_with('%') && tok.len() == 2))
            .map(ToString::to_string)
            .collect()
    }
}

fn split_list(raw: &str) -> Vec<String> {
    raw.split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect()
}

/// Parse a Freedesktop `.desktop` file string.
pub fn parse_desktop_entry(id: impl Into<String>, text: &str) -> Option<DesktopEntry> {
    let mut in_entry = false;
    let mut entry = DesktopEntry {
        id: id.into(),
        ..DesktopEntry::default()
    };

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        match key {
            "Type" => entry.entry_type = value.to_string(),
            "Name" => entry.name = value.to_string(),
            "GenericName" => entry.generic_name = Some(value.to_string()),
            "Comment" => entry.comment = Some(value.to_string()),
            "Exec" => entry.exec = value.to_string(),
            "Icon" => entry.icon = Some(value.to_string()),
            "Terminal" => entry.terminal = value.eq_ignore_ascii_case("true"),
            "NoDisplay" => entry.no_display = value.eq_ignore_ascii_case("true"),
            "Hidden" => entry.hidden = value.eq_ignore_ascii_case("true"),
            "Categories" => entry.categories = split_list(value),
            "Keywords" => entry.keywords = split_list(value),
            "MimeType" => entry.mime_types = split_list(value),
            "OnlyShowIn" => entry.only_show_in = split_list(value),
            "StartupWMClass" => entry.startup_wm_class = Some(value.to_string()),
            _ => {}
        }
    }

    if entry.name.is_empty() && entry.exec.is_empty() {
        None
    } else {
        Some(entry)
    }
}

/// Parse a `.desktop` file from disk.
pub fn read_desktop_file(path: &Path) -> Option<DesktopEntry> {
    let id = path.file_name()?.to_string_lossy().into_owned();
    let text = fs::read_to_string(path).ok()?;
    let mut entry = parse_desktop_entry(id, &text)?;
    entry.path = Some(path.to_path_buf());
    Some(entry)
}

/// Discover installed applications across XDG `applications/` directories (first ID wins).
pub fn discover_applications() -> Vec<DesktopEntry> {
    let dirs: Vec<PathBuf> = xdg::data_dirs()
        .into_iter()
        .map(|d| d.join("applications"))
        .collect();
    discover_in_dirs(&dirs)
}

/// Discover applications inside explicit directories (first occurrence per desktop ID wins).
pub fn discover_in_dirs(dirs: &[PathBuf]) -> Vec<DesktopEntry> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for item in entries.flatten() {
            let path = item.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Some(entry) = read_desktop_file(&path) else {
                continue;
            };
            if seen.insert(entry.id.clone()) && entry.is_launchable() {
                out.push(entry);
            }
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_spectreos_desktop_entry_v15() {
        let raw = r#"
[Desktop Entry]
Type=Application
Version=1.5
Name=SpectreOS Settings
GenericName=System Settings
Comment=Configure device preferences
Exec=spectre-settings %U
Icon=org.spectreos.Settings
Terminal=false
Categories=Settings;System;
Keywords=wifi;display;
StartupWMClass=org.spectreos.Settings
"#;
        let entry = parse_desktop_entry("org.spectreos.Settings.desktop", raw).unwrap();
        assert!(entry.is_launchable());
        assert_eq!(entry.name, "SpectreOS Settings");
        assert_eq!(entry.exec_argv(), vec!["spectre-settings"]);
        assert_eq!(entry.categories, vec!["Settings", "System"]);
        assert_eq!(
            entry.startup_wm_class.as_deref(),
            Some("org.spectreos.Settings")
        );
    }

    #[test]
    fn hides_no_display_entries_from_launcher() {
        let raw = "[Desktop Entry]\nType=Application\nName=Keyboard\nExec=spectre-keyboard\nNoDisplay=true\n";
        let entry = parse_desktop_entry("org.spectreos.Keyboard.desktop", raw).unwrap();
        assert!(!entry.is_launchable());
    }
}
