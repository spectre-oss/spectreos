//! SpectreOS On-Screen Keyboard (`org.spectreos.OSK0`) session D-Bus client.

use std::process::{Command, Stdio};

/// Built-in SpectreOS keyboard layouts supported by `spectre-keyboard`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OskLayout {
    English,
    Persian,
    Terminal,
}

impl OskLayout {
    pub const fn as_str(self) -> &'static str {
        match self {
            OskLayout::English => "us",
            OskLayout::Persian => "ir",
            OskLayout::Terminal => "terminal",
        }
    }
}

/// Request `spectre-keyboard` to show or hide via `org.spectreos.OSK0.SetVisible`.
pub fn set_visible(visible: bool) -> std::io::Result<()> {
    Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.spectreos.OSK0",
            "--object-path",
            "/org/spectreos/OSK0",
            "--method",
            "org.spectreos.OSK0.SetVisible",
            if visible { "true" } else { "false" },
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}

/// Switch `spectre-keyboard` active layout via `org.spectreos.OSK0.SetLayout`.
pub fn set_layout(layout: OskLayout) -> std::io::Result<()> {
    Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.spectreos.OSK0",
            "--object-path",
            "/org/spectreos/OSK0",
            "--method",
            "org.spectreos.OSK0.SetLayout",
            layout.as_str(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_strings_match_osk_dbus_contract() {
        assert_eq!(OskLayout::English.as_str(), "us");
        assert_eq!(OskLayout::Persian.as_str(), "ir");
        assert_eq!(OskLayout::Terminal.as_str(), "terminal");
    }
}
