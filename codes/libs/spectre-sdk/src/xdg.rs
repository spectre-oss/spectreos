//! XDG Base Directory Specification helpers for SpectreOS apps and daemons.

use std::{env, path::PathBuf};

fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn env_path(key: &str) -> Option<PathBuf> {
    env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

/// `$XDG_CONFIG_HOME` or `$HOME/.config`.
pub fn config_home() -> Option<PathBuf> {
    env_path("XDG_CONFIG_HOME").or_else(|| home_dir().map(|h| h.join(".config")))
}

/// `$XDG_DATA_HOME` or `$HOME/.local/share`.
pub fn data_home() -> Option<PathBuf> {
    env_path("XDG_DATA_HOME").or_else(|| home_dir().map(|h| h.join(".local/share")))
}

/// `$XDG_CACHE_HOME` or `$HOME/.cache`.
pub fn cache_home() -> Option<PathBuf> {
    env_path("XDG_CACHE_HOME").or_else(|| home_dir().map(|h| h.join(".cache")))
}

/// `$XDG_STATE_HOME` or `$HOME/.local/state`.
pub fn state_home() -> Option<PathBuf> {
    env_path("XDG_STATE_HOME").or_else(|| home_dir().map(|h| h.join(".local/state")))
}

/// `$XDG_RUNTIME_DIR` (only returned when set to an absolute path).
pub fn runtime_dir() -> Option<PathBuf> {
    env_path("XDG_RUNTIME_DIR")
}

/// Ordered XDG data directories (`$XDG_DATA_HOME` followed by `$XDG_DATA_DIRS`).
pub fn data_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = data_home() {
        dirs.push(home);
    }
    let raw = env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    for part in raw.split(':') {
        let p = PathBuf::from(part);
        if p.is_absolute() && !dirs.contains(&p) {
            dirs.push(p);
        }
    }
    dirs
}

/// Shared Wisp / SpectreOS shell configuration directory (`$XDG_CONFIG_HOME/wisp`).
pub fn wisp_config_dir() -> Option<PathBuf> {
    config_home().map(|c| c.join("wisp"))
}

/// Per-app SpectreOS configuration directory (`$XDG_CONFIG_HOME/spectreos/<app_slug>`).
pub fn app_config_dir(app_slug: &str) -> Option<PathBuf> {
    config_home().map(|c| c.join("spectreos").join(app_slug))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dirs_always_includes_standard_fallback() {
        let dirs = data_dirs();
        assert!(!dirs.is_empty());
        assert!(dirs.iter().all(|p| p.is_absolute()));
    }
}
