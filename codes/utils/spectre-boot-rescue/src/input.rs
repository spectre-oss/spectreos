// SPDX-License-Identifier: GPL-3.0-only
//! Non-blocking `/dev/input/event*` hardware button listener for Volume Up/Down and Power keys.

use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;

use crate::os_ffi;

pub const EV_KEY: u16 = 0x01;
pub const KEY_VOLUMEDOWN: u16 = 114;
pub const KEY_VOLUMEUP: u16 = 115;
pub const KEY_POWER: u16 = 116;

/// Physical button press event decoded from Linux `input_event`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonEvent {
    VolumeDown,
    VolumeUp,
    Power,
}

/// Decodes one 24-byte 64-bit Linux `struct input_event` record.
pub fn parse_input_event(raw: &[u8]) -> Option<ButtonEvent> {
    if raw.len() < 24 {
        return None;
    }
    let ev_type = u16::from_le_bytes([raw[16], raw[17]]);
    let code = u16::from_le_bytes([raw[18], raw[19]]);
    let value = i32::from_le_bytes([raw[20], raw[21], raw[22], raw[23]]);
    if ev_type != EV_KEY || value != 1 {
        return None;
    }
    match code {
        KEY_VOLUMEDOWN => Some(ButtonEvent::VolumeDown),
        KEY_VOLUMEUP => Some(ButtonEvent::VolumeUp),
        KEY_POWER => Some(ButtonEvent::Power),
        _ => None,
    }
}

/// Non-blocking aggregator across all `/dev/input/event*` devices.
pub struct InputListener {
    devices: Vec<File>,
}

fn is_hardware_button_event_node(dev_path: &std::path::Path) -> bool {
    let Some(base) = dev_path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let name_path = format!("/sys/class/input/{}/device/name", base);
    if let Ok(name) = fs::read_to_string(&name_path) {
        let lower = name.trim().to_ascii_lowercase();
        if lower.contains("stmfts") || lower.contains("touch") {
            return false;
        }
    }
    let ev_path = format!("/sys/class/input/{}/device/capabilities/ev", base);
    if let Ok(raw) = fs::read_to_string(&ev_path) {
        if let Ok(mask) = u64::from_str_radix(raw.trim(), 16) {
            // Bit 1 (0x2) = EV_KEY
            if (mask & 0x2) == 0 {
                return false;
            }
        }
    }
    true
}

impl InputListener {
    pub fn open_all() -> Self {
        let mut devices = Vec::new();
        if let Ok(entries) = fs::read_dir("/dev/input") {
            let mut paths: Vec<_> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("event"))
                })
                .collect();
            paths.sort();
            for p in paths {
                if !is_hardware_button_event_node(&p) {
                    continue;
                }
                if let Ok(f) = OpenOptions::new()
                    .read(true)
                    .custom_flags(os_ffi::O_NONBLOCK)
                    .open(&p)
                {
                    devices.push(f);
                }
            }
        }
        Self { devices }
    }

    pub fn poll_events(&mut self) -> Vec<ButtonEvent> {
        let mut events = Vec::new();
        let mut buf = [0u8; 24 * 8];
        for dev in &mut self.devices {
            loop {
                match dev.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        for chunk in buf[..n].chunks_exact(24) {
                            if let Some(ev) = parse_input_event(chunk) {
                                events.push(ev);
                            }
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(_) => break,
                }
            }
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_input_event_volume_and_power() {
        let mut raw = [0u8; 24];
        raw[16..18].copy_from_slice(&EV_KEY.to_le_bytes());
        raw[18..20].copy_from_slice(&KEY_VOLUMEDOWN.to_le_bytes());
        raw[20..24].copy_from_slice(&1i32.to_le_bytes());
        assert_eq!(parse_input_event(&raw), Some(ButtonEvent::VolumeDown));

        raw[18..20].copy_from_slice(&KEY_VOLUMEUP.to_le_bytes());
        assert_eq!(parse_input_event(&raw), Some(ButtonEvent::VolumeUp));

        raw[18..20].copy_from_slice(&KEY_POWER.to_le_bytes());
        assert_eq!(parse_input_event(&raw), Some(ButtonEvent::Power));

        // Key release (value=0) is ignored
        raw[20..24].copy_from_slice(&0i32.to_le_bytes());
        assert_eq!(parse_input_event(&raw), None);
    }
}
