//! Freedesktop Notifications v1.3 (`org.freedesktop.Notifications`) client helper.

use std::process::{Command, Stdio};

/// Standard Freedesktop notification urgency levels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Urgency {
    Low = 0,
    #[default]
    Normal = 1,
    Critical = 2,
}

/// Notification payload sent to Wisp's `org.freedesktop.Notifications` service.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notification {
    pub app_name: String,
    pub replaces_id: u32,
    pub app_icon: String,
    pub summary: String,
    pub body: String,
    pub desktop_entry: Option<String>,
    pub urgency: Urgency,
    /// Timeout in milliseconds (`-1` lets the server decide, `0` never expires).
    pub expire_timeout_ms: i32,
}

impl Notification {
    pub fn new(app_name: impl Into<String>, summary: impl Into<String>) -> Self {
        Self {
            app_name: app_name.into(),
            summary: summary.into(),
            expire_timeout_ms: -1,
            ..Self::default()
        }
    }

    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = body.into();
        self
    }

    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.app_icon = icon.into();
        self
    }

    pub fn desktop_entry(mut self, desktop_entry: impl Into<String>) -> Self {
        self.desktop_entry = Some(desktop_entry.into());
        self
    }

    pub fn urgency(mut self, urgency: Urgency) -> Self {
        self.urgency = urgency;
        self
    }

    pub fn timeout_ms(mut self, ms: i32) -> Self {
        self.expire_timeout_ms = ms;
        self
    }

    /// Format the GVariant hints dictionary passed to `gdbus`.
    pub fn hints_gvariant(&self) -> String {
        let mut pairs = vec![format!("'urgency': <byte {}>", self.urgency as u8)];
        if let Some(ref desktop) = self.desktop_entry {
            let escaped = desktop.replace('\\', "\\\\").replace('\'', "\\'");
            pairs.push(format!("'desktop-entry': <'{escaped}'>"));
        }
        format!("{{{}}}", pairs.join(", "))
    }
}

/// Dispatch a notification over the session D-Bus (`org.freedesktop.Notifications.Notify`).
pub fn send(notification: &Notification) -> std::io::Result<()> {
    Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.freedesktop.Notifications",
            "--object-path",
            "/org/freedesktop/Notifications",
            "--method",
            "org.freedesktop.Notifications.Notify",
            &notification.app_name,
            &notification.replaces_id.to_string(),
            &notification.app_icon,
            &notification.summary,
            &notification.body,
            "[]",
            &notification.hints_gvariant(),
            &notification.expire_timeout_ms.to_string(),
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
    fn builds_valid_gvariant_hints() {
        let n = Notification::new("Files", "Archive ready")
            .desktop_entry("org.spectreos.Files")
            .urgency(Urgency::Critical);
        assert_eq!(
            n.hints_gvariant(),
            "{'urgency': <byte 2>, 'desktop-entry': <'org.spectreos.Files'>}"
        );
    }
}
