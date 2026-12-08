//! Debug-only WebAssembly host for interactively debugging standalone `libbhoo` apps
//! (`files`, `settings`, `calendar`, `keyboard`, `notifications`) in a browser.
//!
//! Emits the exact `0x42484f4f` v1 binary render packet understood by
//! `codes/apps/bhoo-web/site/canvas-painter.js`.
//!
//! This crate lives under `tools/bhoo-web-debug/` and is never linked into native phone binaries.

use bhoo::*;
use std::cell::RefCell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AppKind {
    #[cfg(feature = "files")]
    Files,
    #[cfg(feature = "settings")]
    Settings,
    #[cfg(feature = "calendar")]
    Calendar,
    #[cfg(feature = "keyboard")]
    Keyboard,
    #[cfg(feature = "notifications")]
    Notifications,
    #[cfg(feature = "updater")]
    Updater,
    #[cfg(feature = "wallpaper")]
    Wallpaper,
}

impl AppKind {
    fn slug(self) -> &'static str {
        match self {
            #[cfg(feature = "files")]
            Self::Files => "files",
            #[cfg(feature = "settings")]
            Self::Settings => "settings",
            #[cfg(feature = "calendar")]
            Self::Calendar => "calendar",
            #[cfg(feature = "keyboard")]
            Self::Keyboard => "keyboard",
            #[cfg(feature = "notifications")]
            Self::Notifications => "notifications",
            #[cfg(feature = "updater")]
            Self::Updater => "updater",
            #[cfg(feature = "wallpaper")]
            Self::Wallpaper => "wallpaper",
        }
    }

    fn all() -> Vec<Self> {
        let mut out = Vec::new();
        #[cfg(feature = "files")]
        out.push(Self::Files);
        #[cfg(feature = "settings")]
        out.push(Self::Settings);
        #[cfg(feature = "calendar")]
        out.push(Self::Calendar);
        #[cfg(feature = "keyboard")]
        out.push(Self::Keyboard);
        #[cfg(feature = "notifications")]
        out.push(Self::Notifications);
        #[cfg(feature = "updater")]
        out.push(Self::Updater);
        #[cfg(feature = "wallpaper")]
        out.push(Self::Wallpaper);
        out
    }
}

#[cfg(feature = "notifications")]
mod mock_wifi;

#[cfg(feature = "notifications")]
#[path = "../../../codes/apps/bhoo-web/src/contacts_demo.rs"]
mod contacts_demo;

#[cfg(feature = "notifications")]
#[derive(Default)]
struct DebugEmbeddedApps {
    contacts: Box<contacts_demo::ContactsDemo>,
}

#[cfg(feature = "notifications")]
impl wisp::EmbeddedApps for DebugEmbeddedApps {
    fn render_contacts(&mut self, f: &mut Frame<'_>, bounds: Rect) {
        self.contacts.show_in(f, bounds);
    }

    fn open_new_contact(&mut self, f: &mut Frame<'_>) {
        self.contacts.open_new_contact(f);
    }

    fn edit_text_for(&self, id: u64) -> &str {
        self.contacts.edit_text_for(id)
    }

    fn set_edit_text(&mut self, id: u64, value: &str) -> bool {
        self.contacts.set_edit_text(id, value);
        false
    }
}


struct DebugHost {
    ui: Ui,
    commands: Vec<DrawCommand>,
    packet: Vec<u8>,
    apps: Vec<AppKind>,
    active_idx: usize,
    font_style: usize,
    edit_buf: [u8; 512],
    inject_buf: [u8; 2048],
    state_json: String,
    logs: Vec<String>,
    logs_json: String,
    bus_events: Vec<String>,
    bus_json: String,
    sys_notif_seq: u32,
    apps_json: String,
    focus_request: u64,
    last_time: f64,

    #[cfg(feature = "files")]
    files: spectre_files::Browser,

    #[cfg(feature = "settings")]
    settings_app: spectre_settings::SettingsApp,
    #[cfg(feature = "settings")]
    settings_sys: spectre_settings::SystemState,
    #[cfg(feature = "settings")]
    settings_device: spectre_settings::DeviceRuntimeInfo,
    #[cfg(feature = "settings")]
    settings_apps: Vec<spectre_settings::InstalledAppInfo>,
    #[cfg(feature = "settings")]
    settings_history: Vec<spectre_settings::NotificationHistoryEntry>,

    #[cfg(feature = "calendar")]
    calendar: spectre_calendar::CalendarApp,

    #[cfg(feature = "keyboard")]
    keyboard: spectre_keyboard::KeyboardEngine,
    #[cfg(feature = "keyboard")]
    keyboard_text: String,
    #[cfg(feature = "keyboard")]
    keyboard_pressed: bool,
    #[cfg(feature = "keyboard")]
    keyboard_overlay: bool,

    #[cfg(feature = "notifications")]
    notif_shell: Box<wisp::WispShell<DebugEmbeddedApps>>,
    #[cfg(feature = "notifications")]
    notif_mode: u32,
    #[cfg(feature = "notifications")]
    mock_wifi: mock_wifi::MockWifi,
    #[cfg(feature = "notifications")]
    notif_next_id: u32,
    #[cfg(feature = "notifications")]
    notif_push_queue: Vec<u32>,
    #[cfg(feature = "notifications")]
    notif_gmail_buf: String,

    #[cfg(feature = "updater")]
    updater: spectre_updater::UpdaterApp,
    #[cfg(all(feature = "updater", target_arch = "wasm32"))]
    updater_auth: Option<(u64, spectre_updater::ChannelManifest, spectre_polkit::Prompt, updater_keyboard::PasswordKeyboard)>,

    #[cfg(feature = "wallpaper")]
    wallpaper: spectre_wallpaper::WallpaperApp,
}

impl DebugHost {
    #[cfg(feature = "settings")]
    fn settings_system() -> spectre_settings::SystemState {
        #[allow(unused_mut)]
        let mut state = spectre_settings::SystemState::default();
        #[cfg(target_arch = "wasm32")]
        {
            state.wifi_available = true;
            state.wifi_enabled = true;
            state.wifi_simulated = true;
            state.wifi_networks = [("Spectre Home", 92, true), ("Coffee House", 73, false), ("Guest Wi-Fi", 58, true)]
                .into_iter().map(|(ssid, signal, secured)| spectre_settings::state::WifiNetwork {
                    ssid: ssid.into(), signal, secured, connected: false, profile: None,
                }).collect();
        }
        state
    }

    fn new() -> Self {
        let apps = AppKind::all();
        let apps_json = format!(
            "[{}]",
            apps.iter()
                .map(|a| format!("\"{}\"", a.slug()))
                .collect::<Vec<_>>()
                .join(",")
        );

        #[cfg(feature = "settings")]
        let settings_apps = vec![
            spectre_settings::InstalledAppInfo {
                id: "org.spectreos.Files.desktop".into(),
                name: "Files".into(),
                package: "org.spectreos.Files".into(),
                version: "0.1.0".into(),
                storage_mb: 14,
                builtin_idx: None,
                desktop_id: Some("org.spectreos.Files.desktop".into()),
                is_android: false,
            },
            spectre_settings::InstalledAppInfo {
                id: "org.spectreos.Settings.desktop".into(),
                name: "Settings".into(),
                package: "org.spectreos.Settings".into(),
                version: "0.1.0".into(),
                storage_mb: 12,
                builtin_idx: None,
                desktop_id: Some("org.spectreos.Settings.desktop".into()),
                is_android: false,
            },
            spectre_settings::InstalledAppInfo {
                id: "org.spectreos.Calendar.desktop".into(),
                name: "Calendar".into(),
                package: "org.spectreos.Calendar".into(),
                version: "0.1.0".into(),
                storage_mb: 10,
                builtin_idx: None,
                desktop_id: Some("org.spectreos.Calendar.desktop".into()),
                is_android: false,
            },
        ];

        Self {
            ui: Ui::default(),
            commands: Vec::with_capacity(512),
            packet: Vec::with_capacity(16 * 1024),
            apps,
            active_idx: 0,
            font_style: 0,
            edit_buf: [0; 512],
            inject_buf: [0; 2048],
            state_json: "{}".into(),
            logs: Vec::new(),
            logs_json: "[]".into(),
            bus_events: Vec::new(),
            bus_json: "[]".into(),
            sys_notif_seq: 500,
            apps_json,
            focus_request: 0,
            last_time: 0.0,

            #[cfg(feature = "files")]
            files: spectre_files::Browser::default(),

            #[cfg(feature = "settings")]
            settings_app: spectre_settings::SettingsApp::default(),
            #[cfg(feature = "settings")]
            settings_sys: Self::settings_system(),
            #[cfg(feature = "settings")]
            settings_device: spectre_settings::DeviceRuntimeInfo::probe(),
            #[cfg(feature = "settings")]
            settings_apps,
            #[cfg(feature = "settings")]
            settings_history: Vec::new(),

            #[cfg(feature = "calendar")]
            calendar: spectre_calendar::CalendarApp::default(),

            #[cfg(feature = "keyboard")]
            keyboard: spectre_keyboard::KeyboardEngine::new(spectre_keyboard::layout::LayoutId::Us),
            #[cfg(feature = "keyboard")]
            keyboard_text: String::new(),
            #[cfg(feature = "keyboard")]
            keyboard_pressed: false,
            #[cfg(feature = "keyboard")]
            keyboard_overlay: false,

            #[cfg(feature = "notifications")]
            notif_shell: Box::default(),
            #[cfg(feature = "notifications")]
            notif_mode: 0,
            #[cfg(feature = "notifications")]
            mock_wifi: mock_wifi::MockWifi::default(),
            #[cfg(feature = "notifications")]
            notif_next_id: 100,
            #[cfg(feature = "notifications")]
            notif_push_queue: vec![1],
            #[cfg(feature = "notifications")]
            notif_gmail_buf: String::new(),

            #[cfg(feature = "updater")]
            updater: spectre_updater::UpdaterApp::default(),
            #[cfg(all(feature = "updater", target_arch = "wasm32"))]
            updater_auth: None,

            #[cfg(feature = "wallpaper")]
            wallpaper: spectre_wallpaper::WallpaperApp::default(),
        }
    }

    #[cfg(feature = "notifications")]
    fn configure_notif_mode(&mut self, mode: u32) {
        self.notif_shell = Box::default();
        self.notif_shell.set_font_style(self.font_style);
        self.notif_mode = mode;
        self.mock_wifi = mock_wifi::MockWifi::default();
        self.notif_push_queue.clear();
        match mode {
            0 => {
                // Heads-Up Banner (Pinned): immediately trigger entrance animation with an interactive sample alert
                self.notif_push_queue.push(1);
            }
            1 => {
                // Full Android 13 Material 3 Notification Shade populated with sample notifications
                self.notif_shell.set_capture_preset("shade");
            }
            2 => {
                // Unlocked Home Screen + live auto-expiring heads-up notification
                self.notif_push_queue.push(1);
            }
            3 => {
                // Lock Screen notification cards + swipe-to-dismiss
                self.notif_shell.set_capture_preset("lock");
            }
            #[cfg(target_arch = "wasm32")]
            4 => self.notif_shell.seed_recents_debug(),
            5 => self.notif_shell.open_wifi_debug_preview(),
            6 => self.notif_shell.set_capture_preset("lock_pin"),
            _ => {
                self.notif_mode = 0;
                self.notif_push_queue.push(1);
            }
        }
    }

    fn active_kind(&self) -> Option<AppKind> {
        self.apps.get(self.active_idx).copied()
    }

    fn push_log(&mut self, msg: impl Into<String>) {
        if self.logs.len() < 64 {
            self.logs.push(msg.into());
        }
    }

    fn push_bus_raw(&mut self, json_obj: String) {
        if self.bus_events.len() < 64 {
            self.bus_events.push(json_obj);
        }
    }

    fn next_sys_notif_id(&mut self) -> u32 {
        self.sys_notif_seq = self.sys_notif_seq.wrapping_add(1).max(500);
        self.sys_notif_seq
    }

    fn reset_active(&mut self) {
        let metrics = self.ui.text_metrics;
        self.ui = Ui::default();
        self.ui.text_metrics = metrics;
        self.focus_request = 1; // tell JS to blur any active editor
        match self.active_kind() {
            #[cfg(feature = "files")]
            Some(AppKind::Files) => {
                #[cfg(target_arch = "wasm32")]
                spectre_files::Browser::reset_wasm_demo_fs();
                self.files = spectre_files::Browser::default();
            }
            #[cfg(feature = "settings")]
            Some(AppKind::Settings) => {
                self.settings_app = spectre_settings::SettingsApp::default();
                self.settings_sys = Self::settings_system();
            }
            #[cfg(feature = "calendar")]
            Some(AppKind::Calendar) => {
                self.calendar = spectre_calendar::CalendarApp::default();
            }
            #[cfg(feature = "keyboard")]
            Some(AppKind::Keyboard) => {
                self.keyboard =
                    spectre_keyboard::KeyboardEngine::new(spectre_keyboard::layout::LayoutId::Us);
                self.keyboard_text = String::from("Salam / سلام ");
                self.keyboard_pressed = false;
            }
            #[cfg(feature = "notifications")]
            Some(AppKind::Notifications) => {
                let mode = self.notif_mode;
                self.configure_notif_mode(mode);
            }
            #[cfg(feature = "updater")]
            Some(AppKind::Updater) => {
                self.updater = spectre_updater::UpdaterApp::default();
                #[cfg(target_arch = "wasm32")]
                { self.updater_auth = None; }
            }
            #[cfg(feature = "wallpaper")]
            Some(AppKind::Wallpaper) => {
                self.wallpaper = spectre_wallpaper::WallpaperApp::default();
            }
            None => {}
        }
    }
}

thread_local! {
    static HOST: RefCell<DebugHost> = RefCell::new(DebugHost::new());
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_list_apps_ptr() -> u32 {
    HOST.with_borrow(|h| h.apps_json.as_ptr() as usize as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_list_apps_len() -> u32 {
    HOST.with_borrow(|h| h.apps_json.len() as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_select_app(index: u32) {
    HOST.with_borrow_mut(|h| {
        let idx = index as usize;
        if idx < h.apps.len() {
            h.active_idx = idx;
            let metrics = h.ui.text_metrics;
            h.ui = Ui::default();
            h.ui.text_metrics = metrics;
            h.focus_request = 1;
        }
    });
}

#[cfg(feature = "notifications")]
#[unsafe(no_mangle)]
pub extern "C" fn debug_status_notch(x: f32, width: f32, height: f32, compact_shade_minimal_status: u32) {
    let notch = (width > 0.0).then_some(bhoo::Rect { x, y: 0.0, width, height });
    HOST.with_borrow_mut(|h| h.notif_shell.set_status_notch(notch, compact_shade_minimal_status != 0));
}

#[cfg(feature = "notifications")]
#[unsafe(no_mangle)]
pub extern "C" fn debug_status_layout_set(index: u32, dx: f32, dy: f32, sx: f32, sy: f32, hidden: f32) {
    HOST.with_borrow_mut(|h| h.notif_shell.set_status_layout_preview(index as usize, [dx, dy, sx, sy, hidden]));
}

#[cfg(feature = "notifications")]
#[unsafe(no_mangle)]
pub extern "C" fn debug_status_layout_bound(index: u32, coord: u32) -> f32 {
    HOST.with_borrow(|h| {
        h.notif_shell.status_layout_bounds(index as usize)
            .map_or(f32::NAN, |r| [r.x, r.y, r.width, r.height][coord.min(3) as usize])
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_font_style() -> u32 {
    HOST.with_borrow(|h| h.font_style as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_set_font_style(index: u32) {
    HOST.with_borrow_mut(|h| {
        h.font_style = (index as usize).min(3);
        h.ui.text_metrics.system_font = bhoo::SystemFont::from_index(h.font_style);
        #[cfg(feature = "notifications")]
        h.notif_shell.set_font_style(h.font_style);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_reset() {
    HOST.with_borrow_mut(|h| h.reset_active());
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_back() -> u32 {
    HOST.with_borrow_mut(|h| {
        let handled = match h.active_kind() {
            #[cfg(feature = "files")]
            Some(AppKind::Files) => h.files.back(),
            #[cfg(feature = "settings")]
            Some(AppKind::Settings) => h.settings_app.go_back(h.last_time),
            #[cfg(feature = "calendar")]
            Some(AppKind::Calendar) => h.calendar.back(),
            #[cfg(feature = "keyboard")]
            Some(AppKind::Keyboard) => {
                if h.keyboard.emoji_open {
                    h.keyboard.emoji_open = false;
                    true
                } else {
                    false
                }
            }
            #[cfg(feature = "notifications")]
            Some(AppKind::Notifications) => {
                h.notif_shell.system_key(3, h.last_time);
                true
            }
            #[cfg(feature = "updater")]
            Some(AppKind::Updater) => h.updater.back(h.last_time),
            #[cfg(feature = "wallpaper")]
            Some(AppKind::Wallpaper) => h.wallpaper.back(h.last_time),
            None => false,
        };
        u32::from(handled)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_files_mode(mode: u32) {
    #[cfg(feature = "files")]
    HOST.with_borrow_mut(|h| {
        use spectre_files::{Browser, Filter, PickerRequest};
        h.files = match mode {
            1 => Browser::picker(PickerRequest::Open {
                filter: Filter::Any,
                multiple: false,
            }),
            2 => Browser::picker(PickerRequest::Open {
                filter: Filter::Images,
                multiple: true,
            }),
            3 => Browser::picker(PickerRequest::Folder),
            4 => Browser::picker(PickerRequest::Save {
                suggested_name: "notes.txt".into(),
            }),
            _ => Browser::default(),
        };
        h.focus_request = 1;
    });
    #[cfg(not(feature = "files"))]
    let _ = mode;
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_notif_mode(mode: u32) {
    #[cfg(feature = "notifications")]
    HOST.with_borrow_mut(|h| {
        h.configure_notif_mode(mode);
        h.focus_request = 1;
    });
    #[cfg(not(feature = "notifications"))]
    let _ = mode;
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_notif_push(kind: u32) {
    #[cfg(feature = "notifications")]
    HOST.with_borrow_mut(|h| {
        h.notif_push_queue.push(kind);
    });
    #[cfg(not(feature = "notifications"))]
    let _ = kind;
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_notif_clear() {
    #[cfg(feature = "notifications")]
    HOST.with_borrow_mut(|h| {
        h.notif_push_queue.clear();
        #[cfg(target_arch = "wasm32")]
        h.notif_shell.clear_all_debug_notifications(h.last_time);
        h.push_log("Notifications::ClearAll");
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_set_clock(unix_secs: f64, tz_offset_secs: i32) {
    #[cfg(all(feature = "calendar", target_arch = "wasm32"))]
    {
        if unix_secs.is_finite() && unix_secs > 0.0 {
            spectre_calendar::set_wasm_clock(unix_secs as i64, tz_offset_secs);
        }
    }
    #[cfg(all(feature = "notifications", target_arch = "wasm32"))]
    {
        if unix_secs.is_finite() && unix_secs > 0.0 {
            wisp::services::time::wisp_wall_time(unix_secs * 1000.0, tz_offset_secs);
        }
    }
    #[cfg(not(any(
        all(feature = "calendar", target_arch = "wasm32"),
        all(feature = "notifications", target_arch = "wasm32")
    )))]
    let _ = (unix_secs, tz_offset_secs);
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_font_family_advance(family: u32, code: u32, normal: f32, medium: f32) {
    HOST.with_borrow_mut(|host| {
        host.ui.text_metrics.set_family_advance(family, code, normal, medium);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_font_advance(code: u32, normal: f32, medium: f32) {
    debug_font_family_advance(0, code, normal, medium);
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_font_baseline(normal: f32, medium: f32) {
    if normal.is_finite()
        && medium.is_finite()
        && (-1.0..=1.0).contains(&normal)
        && (-1.0..=1.0).contains(&medium)
    {
        HOST.with_borrow_mut(|h| {
            h.ui.text_metrics.normal_baseline_offset = normal;
            h.ui.text_metrics.medium_baseline_offset = medium;
        });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_adapter_focus(id: u64, focused: u32) {
    HOST.with_borrow_mut(|h| {
        h.ui.adapter_focus(if focused != 0 { Some(id) } else { None });
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_edit_buffer() -> u32 {
    HOST.with_borrow_mut(|h| h.edit_buf.as_mut_ptr() as usize as u32)
}

/// Configure the embedded keyboard's text and purpose without opening a native input.
#[cfg(feature = "keyboard")]
#[unsafe(no_mangle)]
pub extern "C" fn debug_keyboard_set_text(length: u32, password: u32) {
    HOST.with_borrow_mut(|h| {
        let len = (length as usize).min(h.edit_buf.len());
        if let Ok(value) = std::str::from_utf8(&h.edit_buf[..len]) {
            h.keyboard_text = value.to_owned();
            let purpose = if password != 0 { spectre_keyboard::InputPurpose::Password } else { spectre_keyboard::InputPurpose::Normal };
            h.keyboard.set_input_context(Some(&h.keyboard_text), purpose);
        }
        h.edit_buf[..len].fill(0);
    });
}

#[cfg(feature = "keyboard")]
#[unsafe(no_mangle)]
pub extern "C" fn debug_keyboard_height(width: f32, height: f32) -> f32 {
    HOST.with_borrow(|h| h.keyboard.desired_height_for_viewport(width, height))
}

#[cfg(feature = "keyboard")]
#[unsafe(no_mangle)]
pub extern "C" fn debug_keyboard_overlay(enabled: u32) {
    HOST.with_borrow_mut(|h| {
        h.keyboard_overlay = enabled != 0;
        h.keyboard.popup_above_surface = enabled != 0;
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_edit_commit(id: u64, length: u32) {
    HOST.with_borrow_mut(|h| {
        let len = (length as usize).min(h.edit_buf.len());
        let Ok(text) = std::str::from_utf8(&h.edit_buf[..len]) else {
            return;
        };
        let value = text.to_owned();
        match h.active_kind() {
            #[cfg(feature = "files")]
            Some(AppKind::Files) => {
                h.files.set_edit_text(id, &value);
            }
            #[cfg(feature = "settings")]
            Some(AppKind::Settings) => {
                h.settings_app.set_edit_text(id, &value);
            }
            #[cfg(feature = "calendar")]
            Some(AppKind::Calendar) => {
                h.calendar.set_edit_text(id, &value);
            }
            #[cfg(feature = "notifications")]
            Some(AppKind::Notifications) => {
                h.notif_shell.set_edit_text(id, &value);
            }
            #[cfg(all(feature = "updater", target_arch = "wasm32"))]
            Some(AppKind::Updater) => {
                if let Some((_, _, prompt, _)) = &mut h.updater_auth {
                    prompt.set_demo_password(id, &value);
                }
                h.edit_buf[..len].fill(0);
            }
            _ => {}
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_text_ptr(id: u64) -> u32 {
    HOST.with_borrow(|h| {
        let s: &str = match h.active_kind() {
            #[cfg(feature = "files")]
            Some(AppKind::Files) => h.files.edit_text(id).unwrap_or(""),
            #[cfg(feature = "settings")]
            Some(AppKind::Settings) => h.settings_app.edit_text_for(id),
            #[cfg(feature = "calendar")]
            Some(AppKind::Calendar) => h.calendar.edit_text(id).unwrap_or(""),
            #[cfg(feature = "notifications")]
            Some(AppKind::Notifications) => h.notif_shell.edit_text_for(id),
            _ => "",
        };
        s.as_ptr() as usize as u32
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_text_len(id: u64) -> u32 {
    HOST.with_borrow(|h| {
        let s: &str = match h.active_kind() {
            #[cfg(feature = "files")]
            Some(AppKind::Files) => h.files.edit_text(id).unwrap_or(""),
            #[cfg(feature = "settings")]
            Some(AppKind::Settings) => h.settings_app.edit_text_for(id),
            #[cfg(feature = "calendar")]
            Some(AppKind::Calendar) => h.calendar.edit_text(id).unwrap_or(""),
            #[cfg(feature = "notifications")]
            Some(AppKind::Notifications) => h.notif_shell.edit_text_for(id),
            _ => "",
        };
        s.len() as u32
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_take_focus_request() -> u64 {
    HOST.with_borrow_mut(|h| std::mem::take(&mut h.focus_request))
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_state_ptr() -> u32 {
    HOST.with_borrow(|h| h.state_json.as_ptr() as usize as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_state_len() -> u32 {
    HOST.with_borrow(|h| h.state_json.len() as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_take_logs_ptr() -> u32 {
    HOST.with_borrow_mut(|h| {
        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        h.logs_json = format!(
            "[{}]",
            h.logs
                .drain(..)
                .map(|s| format!("\"{}\"", esc(&s)))
                .collect::<Vec<_>>()
                .join(",")
        );
        h.logs_json.as_ptr() as usize as u32
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_take_logs_len() -> u32 {
    HOST.with_borrow(|h| h.logs_json.len() as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_take_bus_ptr() -> u32 {
    HOST.with_borrow_mut(|h| {
        h.bus_json = format!("[{}]", h.bus_events.drain(..).collect::<Vec<_>>().join(","));
        h.bus_json.as_ptr() as usize as u32
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_take_bus_len() -> u32 {
    HOST.with_borrow(|h| h.bus_json.len() as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_inject_buffer() -> u32 {
    HOST.with_borrow_mut(|h| h.inject_buf.as_mut_ptr() as usize as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_keyboard_layout(layout: u32) {
    #[cfg(feature = "keyboard")]
    HOST.with_borrow_mut(|h| {
        let id = match layout {
            1 => spectre_keyboard::layout::LayoutId::Ir,
            2 => spectre_keyboard::layout::LayoutId::Terminal,
            _ => spectre_keyboard::layout::LayoutId::Us,
        };
        let _ = h.keyboard.set_layout(id);
        let slug = id.as_str();
        h.push_log(format!("D-Bus IN -> org.spectreos.OSK0.SetLayout(\"{slug}\")"));
        h.push_bus_raw(bus_event_json(
            "in",
            "dbus-call",
            "session",
            "org.spectreos.OSK0",
            "/org/spectreos/OSK0",
            "org.spectreos.OSK0",
            "SetLayout",
            &format!("{{\"layout\":\"{slug}\"}}"),
            None,
        ));
        h.push_bus_raw(bus_event_json(
            "out",
            "dbus-signal",
            "session",
            "org.spectreos.OSK0",
            "/org/spectreos/OSK0",
            "org.freedesktop.DBus.Properties",
            "PropertiesChanged",
            &format!("{{\"interface\":\"org.spectreos.OSK0\",\"changed\":{{\"Layout\":\"{slug}\"}}}}"),
            None,
        ));
    });
    #[cfg(not(feature = "keyboard"))]
    let _ = layout;
}

/// Inject a simulated D-Bus call or System Notification JSON payload into the active app.
/// Payload is written to `debug_inject_buffer()` as UTF-8 JSON with flat string/number fields:
/// `service`, `interface`, `member`, `path`, `app`, `title`, `body`, `urgency`, `layout`, `value`, `mode`, `id`.
#[unsafe(no_mangle)]
pub extern "C" fn debug_inject_dbus(length: u32) -> u32 {
    HOST.with_borrow_mut(|h| {
        let len = (length as usize).min(h.inject_buf.len());
        let Ok(raw) = std::str::from_utf8(&h.inject_buf[..len]) else {
            return 0;
        };
        let payload = raw.to_owned();
        let service = json_str(&payload, "service").unwrap_or_else(|| "org.freedesktop.Notifications".into());
        let interface = json_str(&payload, "interface").unwrap_or_else(|| service.clone());
        let member = json_str(&payload, "member").unwrap_or_else(|| "Notify".into());
        let path = json_str(&payload, "path").unwrap_or_else(|| {
            if service.contains("OSK0") {
                "/org/spectreos/OSK0".into()
            } else if service.contains("Notifications") {
                "/org/freedesktop/Notifications".into()
            } else if service.contains("NetworkManager") {
                "/org/freedesktop/NetworkManager".into()
            } else if service.contains("portal") {
                "/org/freedesktop/portal/desktop".into()
            } else {
                "/org/spectreos/Debug".into()
            }
        });

        // Dispatch known D-Bus / System Notification methods into the live apps.
        if interface == "org.freedesktop.Notifications" && member == "Notify" {
            let app = json_str(&payload, "app").unwrap_or_else(|| "SpectreOS".into());
            let title = json_str(&payload, "title").unwrap_or_else(|| "Debug Notification".into());
            let body = json_str(&payload, "body").unwrap_or_else(|| "Injected via org.freedesktop.Notifications.Notify".into());
            let urgency = json_u32(&payload, "urgency").unwrap_or(1).min(2) as u8;
            let nid = h.next_sys_notif_id();

            #[cfg(feature = "notifications")]
            if h.active_kind() == Some(AppKind::Notifications) {
                let t = h.last_time;
                h.notif_shell.push_freedesktop_notification(
                    wisp::notifications::IncomingNotification {
                        id: nid,
                        replaces_id: 0,
                        app_name: app.clone(),
                        app_icon: String::new(),
                        summary: title.clone(),
                        body: body.clone(),
                        actions: vec![
                            ("open".into(), "Open".into()),
                            ("dismiss".into(), "Dismiss".into()),
                        ],
                        urgency,
                        category: Some("x-spectre.debug".into()),
                        desktop_entry: None,
                        resident: false,
                        transient: false,
                        suppress_sound: urgency == 0,
                        image_data: if urgency >= 2 { Some(make_critical_badge_rgba()) } else { None },
                        image_path: None,
                        icon_data: None,
                        expire_timeout_ms: if urgency >= 2 { 0 } else { -1 },
                    },
                    t,
                );
            }

            #[cfg(feature = "settings")]
            {
                h.settings_history.insert(
                    0,
                    spectre_settings::NotificationHistoryEntry {
                        id: nid,
                        app: app.clone(),
                        title: title.clone(),
                        body: body.clone(),
                        time_label: "now".into(),
                        dismissed: false,
                        urgency,
                    },
                );
            }

            let notif_json = notif_payload_json(nid, &app, &title, &body, urgency, &["Open", "Dismiss"]);
            h.push_bus_raw(bus_event_json(
                "in",
                "notification",
                "session",
                "org.freedesktop.Notifications",
                "/org/freedesktop/Notifications",
                "org.freedesktop.Notifications",
                "Notify",
                &format!(
                    "{{\"id\":{nid},\"app\":\"{}\",\"summary\":\"{}\",\"body\":\"{}\",\"urgency\":{urgency}}}",
                    json_esc(&app),
                    json_esc(&title),
                    json_esc(&body)
                ),
                Some(&notif_json),
            ));
            h.push_log(format!("System Notification #{nid}: {app} — {title}"));
            return 1;
        }

        if interface == "org.freedesktop.Notifications" && member == "CloseNotification" {
            let id = json_u32(&payload, "id").unwrap_or(0);
            #[cfg(feature = "notifications")]
            if id != 0 {
                h.notif_shell.close_freedesktop_notification(id);
            }
            #[cfg(feature = "settings")]
            for e in &mut h.settings_history {
                if e.id == id {
                    e.dismissed = true;
                }
            }
            h.push_bus_raw(bus_event_json(
                "in",
                "dbus-call",
                "session",
                "org.freedesktop.Notifications",
                "/org/freedesktop/Notifications",
                "org.freedesktop.Notifications",
                "CloseNotification",
                &format!("{{\"id\":{id}}}"),
                None,
            ));
            h.push_bus_raw(bus_event_json(
                "out",
                "dbus-signal",
                "session",
                "org.freedesktop.Notifications",
                "/org/freedesktop/Notifications",
                "org.freedesktop.Notifications",
                "NotificationClosed",
                &format!("{{\"id\":{id},\"reason\":3}}"),
                None,
            ));
            h.push_log(format!("D-Bus: CloseNotification({id})"));
            return 1;
        }

        if interface.contains("OSK0") && member == "SetLayout" {
            let layout_str = json_str(&payload, "layout")
                .or_else(|| json_str(&payload, "value"))
                .unwrap_or_else(|| "ir".into());
            #[cfg(feature = "keyboard")]
            if let Some(lid) = spectre_keyboard::layout::LayoutId::parse(&layout_str) {
                let _ = h.keyboard.set_layout(lid);
            }
            h.push_bus_raw(bus_event_json(
                "in",
                "dbus-call",
                "session",
                &service,
                &path,
                &interface,
                "SetLayout",
                &format!("{{\"layout\":\"{}\"}}", json_esc(&layout_str)),
                None,
            ));
            h.push_bus_raw(bus_event_json(
                "out",
                "dbus-signal",
                "session",
                &service,
                &path,
                "org.freedesktop.DBus.Properties",
                "PropertiesChanged",
                &format!("{{\"Layout\":\"{}\"}}", json_esc(&layout_str)),
                None,
            ));
            h.push_log(format!("D-Bus: {interface}.SetLayout({layout_str})"));
            return 1;
        }

        if interface.contains("NetworkManager") && member == "SetWifi" {
            let enabled = json_str(&payload, "value")
                .map(|v| v != "false" && v != "0")
                .unwrap_or(true);
            #[cfg(feature = "settings")]
            {
                h.settings_sys.wifi_enabled = enabled;
            }
            h.push_bus_raw(bus_event_json(
                "in",
                "dbus-call",
                "system",
                "org.freedesktop.NetworkManager",
                "/org/freedesktop/NetworkManager",
                "org.freedesktop.NetworkManager",
                "SetWifi",
                &format!("{{\"enabled\":{enabled}}}"),
                None,
            ));
            h.push_log(format!("D-Bus: NetworkManager.SetWifi({enabled})"));
            return 1;
        }

        if interface.contains("FileChooser") {
            let mode = match member.as_str() {
                "SaveFile" => 4,
                "OpenDirectory" => 3,
                "OpenImages" => 2,
                _ => json_u32(&payload, "mode").unwrap_or(1),
            };
            #[cfg(feature = "files")]
            {
                use spectre_files::{Browser, Filter, PickerRequest};
                h.files = match mode {
                    2 => Browser::picker(PickerRequest::Open {
                        filter: Filter::Images,
                        multiple: true,
                    }),
                    3 => Browser::picker(PickerRequest::Folder),
                    4 => Browser::picker(PickerRequest::Save {
                        suggested_name: json_str(&payload, "value")
                            .unwrap_or_else(|| "export.txt".into()),
                    }),
                    _ => Browser::picker(PickerRequest::Open {
                        filter: Filter::Any,
                        multiple: false,
                    }),
                };
            }
            h.push_bus_raw(bus_event_json(
                "in",
                "dbus-call",
                "session",
                "org.freedesktop.portal.Desktop",
                "/org/freedesktop/portal/desktop",
                "org.freedesktop.portal.FileChooser",
                &member,
                &format!("{{\"mode\":{mode}}}"),
                None,
            ));
            h.push_log(format!("D-Bus: FileChooser.{member} (mode={mode})"));
            return 1;
        }

        // Generic D-Bus injection logged onto the session/system bus monitor.
        let bus = if service.contains("NetworkManager") || service.contains("bluez") || service.contains("login1") {
            "system"
        } else {
            "session"
        };
        h.push_bus_raw(bus_event_json(
            "in",
            "dbus-call",
            bus,
            &service,
            &path,
            &interface,
            &member,
            &format!("{{\"raw\":\"{}\"}}", json_esc(&payload)),
            None,
        ));
        h.push_log(format!("D-Bus IN: {interface}.{member}"));
        1
    })
}

fn json_esc(s: &str) -> String {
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

fn json_str(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let idx = json.find(&needle)?;
    let rest = &json[idx + needle.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    let after = after.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = after.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(esc) = chars.next() {
                match esc {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    other => out.push(other),
                }
            }
        } else if c == '"' {
            return Some(out);
        } else {
            out.push(c);
        }
    }
    None
}

fn json_u32(json: &str, key: &str) -> Option<u32> {
    let needle = format!("\"{key}\"");
    let idx = json.find(&needle)?;
    let rest = &json[idx + needle.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    let digits: String = after
        .trim_start_matches('"')
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn notif_payload_json(
    id: u32,
    app: &str,
    title: &str,
    body: &str,
    urgency: u8,
    actions: &[&str],
) -> String {
    let acts = actions
        .iter()
        .map(|a| format!("\"{}\"", json_esc(a)))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"id\":{id},\"app\":\"{}\",\"title\":\"{}\",\"body\":\"{}\",\"urgency\":{urgency},\"actions\":[{acts}]}}",
        json_esc(app),
        json_esc(title),
        json_esc(body),
    )
}

#[allow(clippy::too_many_arguments)]
fn bus_event_json(
    direction: &str,
    kind: &str,
    bus: &str,
    service: &str,
    path: &str,
    interface: &str,
    member: &str,
    args_json: &str,
    notif_json: Option<&str>,
) -> String {
    let notif_part = notif_json.unwrap_or("null");
    format!(
        "{{\"dir\":\"{direction}\",\"kind\":\"{kind}\",\"bus\":\"{bus}\",\"service\":\"{}\",\"path\":\"{}\",\"interface\":\"{}\",\"member\":\"{}\",\"args\":{args_json},\"notification\":{notif_part}}}",
        json_esc(service),
        json_esc(path),
        json_esc(interface),
        json_esc(member),
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn debug_packet_len() -> u32 {
    HOST.with_borrow(|h| h.packet.len() as u32)
}

fn decode_key(code: u32) -> Option<Key> {
    match code {
        1 => Some(Key::Tab),
        2 => Some(Key::Enter),
        3 => Some(Key::Space),
        4 => Some(Key::Left),
        5 => Some(Key::Right),
        6 => Some(Key::Up),
        7 => Some(Key::Down),
        8 => Some(Key::Home),
        9 => Some(Key::End),
        10 => Some(Key::Escape),
        11 => Some(Key::Menu),
        12 => Some(Key::PageUp),
        13 => Some(Key::PageDown),
        _ => None,
    }
}

#[cfg(feature = "files")]
fn files_appearance(dark: bool) -> spectre_files::Appearance {
    if dark {
        spectre_files::Appearance {
            background: Color(20, 22, 27, 255),
            surface: Color(30, 33, 41, 255),
            raised: Color(42, 46, 58, 255),
            text: Color(235, 238, 245, 255),
            muted: Color(156, 165, 184, 255),
            primary: Color(154, 186, 255, 255),
            selected: Color(46, 62, 96, 255),
            on_primary: Color(16, 28, 52, 255),
            outline: Color(64, 71, 88, 255),
        }
    } else {
        spectre_files::Appearance::default()
    }
}

#[cfg(feature = "calendar")]
fn calendar_appearance(dark: bool) -> spectre_calendar::Appearance {
    if dark {
        spectre_calendar::Appearance {
            background: Color(20, 22, 27, 255),
            surface: Color(30, 33, 41, 255),
            text: Color(235, 238, 245, 255),
            muted: Color(156, 165, 184, 255),
            primary: Color(154, 186, 255, 255),
            on_primary: Color(16, 28, 52, 255),
            accent_surface: Color(46, 62, 96, 255),
            on_accent_surface: Color(224, 234, 255, 255),
            divider: Color(58, 63, 76, 255),
        }
    } else {
        spectre_calendar::Appearance {
            background: Color(247, 248, 250, 255),
            surface: Color(255, 255, 255, 255),
            text: Color(28, 34, 44, 255),
            muted: Color(89, 100, 116, 255),
            primary: Color(43, 78, 144, 255),
            on_primary: Color(255, 255, 255, 255),
            accent_surface: Color(218, 229, 253, 255),
            on_accent_surface: Color(26, 48, 92, 255),
            divider: Color(210, 218, 230, 255),
        }
    }
}

#[cfg(feature = "notifications")]
fn make_critical_badge_rgba() -> wisp::notifications::RawImageData {
    let w = 48u32;
    let h = 48u32;
    let mut data = vec![0u8; (w * h * 4) as usize];
    let cx = 23.5f32;
    let cy = 23.5f32;
    for y in 0..h {
        for x in 0..w {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let dist = dx.hypot(dy);
            let idx = ((y * w + x) * 4) as usize;
            if dist <= 22.0 {
                let is_excl = (x >= 21 && x <= 26 && y >= 11 && y <= 28)
                    || (x >= 21 && x <= 26 && y >= 32 && y <= 37);
                if is_excl {
                    data[idx..idx + 4].copy_from_slice(&[255, 250, 250, 255]);
                } else {
                    let shade = (1.0 - (dist / 24.0) * 0.18).clamp(0.75, 1.0);
                    data[idx] = (217.0 * shade) as u8;
                    data[idx + 1] = (48.0 * shade) as u8;
                    data[idx + 2] = (37.0 * shade) as u8;
                    data[idx + 3] = 255;
                }
            }
        }
    }
    wisp::notifications::RawImageData {
        width: w,
        height: h,
        rowstride: (w * 4) as usize,
        has_alpha: true,
        bits_per_sample: 8,
        channels: 4,
        data,
    }
}

#[cfg(feature = "notifications")]
fn build_sample_notification(id: u32, kind: u32) -> wisp::notifications::IncomingNotification {
    match kind {
        0 => wisp::notifications::IncomingNotification {
            id,
            replaces_id: 0,
            app_name: "SpectreOS".into(),
            app_icon: String::new(),
            summary: format!("Build #{id} ready"),
            body: "libbhoo WASM bundle compiled cleanly in 0.3s.".into(),
            actions: Vec::new(),
            urgency: 1,
            category: Some("transfer.complete".into()),
            desktop_entry: None,
            resident: false,
            transient: false,
            suppress_sound: false,
            image_data: None,
            image_path: None,
            icon_data: None,
            expire_timeout_ms: -1,
        },
        2 => wisp::notifications::IncomingNotification {
            id,
            replaces_id: 0,
            app_name: "System Security".into(),
            app_icon: String::new(),
            summary: "Critical thermal alert".into(),
            body: "Device temperature reached 46 °C during stress benchmark. Tap Inspect or pause background sync to cool down immediately.".into(),
            actions: vec![
                ("inspect".into(), "Inspect".into()),
                ("throttle".into(), "Pause sync".into()),
            ],
            urgency: 2,
            category: Some("device.error".into()),
            desktop_entry: None,
            resident: false,
            transient: false,
            suppress_sound: false,
            image_data: Some(make_critical_badge_rgba()),
            image_path: None,
            icon_data: None,
            expire_timeout_ms: 0,
        },
        _ => wisp::notifications::IncomingNotification {
            id,
            replaces_id: 0,
            app_name: "ArcaneChat".into(),
            app_icon: String::new(),
            summary: "Maya Lin".into(),
            body: "Hey! Testing the heads-up notification entrance, chevron expand/collapse, and action pills live inside the WASM browser debugger.".into(),
            actions: vec![
                ("reply".into(), "Reply".into()),
                ("mark_read".into(), "Mark read".into()),
            ],
            urgency: 1,
            category: Some("im.received".into()),
            desktop_entry: None,
            resident: false,
            transient: false,
            suppress_sound: false,
            image_data: None,
            image_path: None,
            icon_data: None,
            expire_timeout_ms: -1,
        },
    }
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn debug_frame(
    width: f32,
    height: f32,
    time: f64,
    x: f32,
    y: f32,
    flags: u32,
    key: u32,
    scroll: f32,
    options: u32,
) -> u32 {
    HOST.with_borrow_mut(|h| {
        let dark = (options & 1) != 0;
        let reduced = (options & 2) != 0;
        h.last_time = time;
        h.ui.text_metrics.system_font = bhoo::SystemFont::from_index(h.font_style);
        h.ui.theme = if dark { Theme::default() } else { Theme::light() };
        h.ui.motion_preference = if reduced {
            MotionPreference::Reduced
        } else {
            MotionPreference::Full
        };
        let bounds = Rect {
            x: 0.0,
            y: 0.0,
            width: width.max(1.0),
            height: height.max(1.0),
        };
        h.ui.viewport = Some(bounds);

        let input = Input {
            pointer: if x.is_finite() && y.is_finite() {
                Some([x, y])
            } else {
                None
            },
            pointer_kind: if (flags & 128) != 0 {
                PointerKind::Touch
            } else if (flags & 256) != 0 {
                PointerKind::Pen
            } else {
                PointerKind::Mouse
            },
            pressed: (flags & 1) != 0,
            released: (flags & 2) != 0,
            cancelled: (flags & 4) != 0,
            blurred: (flags & 8) != 0,
            key: if (flags & 16) != 0 {
                decode_key(key).map(|k| KeyInput {
                    key: k,
                    pressed: true,
                    repeat: (flags & 32) != 0,
                    shift: (flags & 64) != 0,
                })
            } else {
                None
            },
            scroll: if (flags & 512) != 0 {
                [scroll, 0.0]
            } else {
                [0.0, scroll]
            },
            time,
            ..Input::default()
        };

        let active = h.active_kind();
        let mut focus_req: u64 = 0;
        let mut frame_logs: Vec<String> = Vec::new();
        let mut frame_bus: Vec<String> = Vec::new();
        let mut state_json = String::new();

        #[cfg(any(feature = "keyboard", all(feature = "updater", target_arch = "wasm32")))]
        let mut extra_kb_cmds: Vec<DrawCommand> = Vec::new();

        {
            let ui = &mut h.ui;
            let commands = &mut h.commands;
            let sys_notif_seq = &mut h.sys_notif_seq;
            let mut alloc_notif_id = || -> u32 {
                *sys_notif_seq = sys_notif_seq.wrapping_add(1).max(500);
                *sys_notif_seq
            };
            #[cfg(feature = "files")]
            let files = &mut h.files;
            #[cfg(feature = "settings")]
            let (settings_app, settings_sys, settings_device, settings_apps, settings_history) = (
                &mut h.settings_app,
                &mut h.settings_sys,
                &h.settings_device,
                &h.settings_apps,
                &mut h.settings_history,
            );
            #[cfg(feature = "calendar")]
            let calendar = &mut h.calendar;
            #[cfg(feature = "keyboard")]
            let (keyboard, keyboard_text, keyboard_pressed, keyboard_overlay) = (
                &mut h.keyboard,
                &mut h.keyboard_text,
                &mut h.keyboard_pressed,
                h.keyboard_overlay,
            );
            #[cfg(feature = "notifications")]
            let (notif_shell, notif_mode, notif_next_id, notif_push_queue, notif_gmail_buf, mock_wifi) = (
                &mut h.notif_shell,
                &mut h.notif_mode,
                &mut h.notif_next_id,
                &mut h.notif_push_queue,
                &mut h.notif_gmail_buf,
                &mut h.mock_wifi,
            );
            #[cfg(feature = "updater")]
            let updater = &mut h.updater;
            #[cfg(all(feature = "updater", target_arch = "wasm32"))]
            let updater_auth = &mut h.updater_auth;
            #[cfg(feature = "wallpaper")]
            let wallpaper = &mut h.wallpaper;

            ui.frame_into(input, bounds, 0.0, commands, |f| match active {
                #[cfg(feature = "files")]
                Some(AppKind::Files) => {
                    let act = files.show(f, bounds, files_appearance(dark));
                    match act {
                        spectre_files::Action::None => {}
                        spectre_files::Action::Focus(id) => {
                            focus_req = id;
                            frame_logs.push(format!("Files::Focus({id})"));
                        }
                        spectre_files::Action::Blur => {
                            focus_req = 1;
                            frame_logs.push("Files::Blur".into());
                        }
                        spectre_files::Action::Open(path) => {
                            let disp = path.display().to_string();
                            files.report(format!("Open requested: {disp}"));
                            frame_logs.push(format!("Files::Open({disp})"));
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-call",
                                "session",
                                "org.freedesktop.portal.Desktop",
                                "/org/freedesktop/portal/desktop",
                                "org.freedesktop.portal.OpenURI",
                                "OpenFile",
                                &format!("{{\"uri\":\"file://{}\"}}", json_esc(&disp)),
                                None,
                            ));
                        }
                        spectre_files::Action::Share(paths) => {
                            let count = paths.len();
                            files.report(format!("Shared {count} item(s) (debug)"));
                            frame_logs.push(format!("Files::Share({count} items)"));
                            let nid = alloc_notif_id();
                            let body = format!("Shared {count} item(s) via desktop portal.");
                            let notif_json = notif_payload_json(nid, "Files", "Items shared", &body, 1, &["View"]);
                            frame_bus.push(bus_event_json(
                                "out",
                                "notification",
                                "session",
                                "org.freedesktop.Notifications",
                                "/org/freedesktop/Notifications",
                                "org.freedesktop.Notifications",
                                "Notify",
                                &format!("{{\"id\":{nid},\"app\":\"Files\",\"count\":{count}}}"),
                                Some(&notif_json),
                            ));
                        }
                        spectre_files::Action::NewWindow(folder) => {
                            frame_logs.push(format!("Files::NewWindow({folder:?})"));
                            files.report("NewWindow requested (debug)");
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-call",
                                "session",
                                "org.spectreos.Files",
                                "/org/spectreos/Files",
                                "org.freedesktop.Application",
                                "Activate",
                                &format!("{{\"folder\":\"{}\"}}", json_esc(&format!("{folder:?}"))),
                                None,
                            ));
                        }
                        spectre_files::Action::Selected(paths) => {
                            let joined = paths
                                .iter()
                                .map(|p| p.display().to_string())
                                .collect::<Vec<_>>()
                                .join(", ");
                            let uris = paths
                                .iter()
                                .map(|p| format!("\"file://{}\"", json_esc(&p.display().to_string())))
                                .collect::<Vec<_>>()
                                .join(",");
                            frame_logs.push(format!("Files::Selected([{joined}])"));
                            files.report(format!("Selected: {joined}"));
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-signal",
                                "session",
                                "org.freedesktop.portal.Desktop",
                                "/org/freedesktop/portal/desktop",
                                "org.freedesktop.portal.Request",
                                "Response",
                                &format!("{{\"response\":0,\"uris\":[{uris}]}}"),
                                None,
                            ));
                        }
                        spectre_files::Action::Cancelled => {
                            frame_logs.push("Files::Cancelled".into());
                            files.report("Picker cancelled");
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-signal",
                                "session",
                                "org.freedesktop.portal.Desktop",
                                "/org/freedesktop/portal/desktop",
                                "org.freedesktop.portal.Request",
                                "Response",
                                "{\"response\":1,\"uris\":[]}",
                                None,
                            ));
                        }
                    }
                    #[cfg(target_arch = "wasm32")]
                    {
                        state_json = files.debug_state_json();
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        state_json = "{\"app\":\"files\"}".into();
                    }
                }

                #[cfg(feature = "settings")]
                Some(AppKind::Settings) => {
                    settings_sys.dark_theme = dark;
                    let act = {
                        let ctx = spectre_settings::SettingsHostContext {
                            clock: "12:00",
                            date: "Tue, Nov 24",
                            apps: settings_apps,
                            active_notif_count: settings_history.iter().filter(|n| !n.dismissed).count(),
                            history: settings_history,
                            device: settings_device,
                            paint_app_icon: None,
                            foreground: true,
                        };
                        settings_app.show(
                            f,
                            bounds,
                            0x4C04_0000_0000_0000,
                            settings_sys,
                            input.pointer,
                            &ctx,
                        )
                    };
                    match &act {
                        spectre_settings::SettingsAction::None => {}
                        spectre_settings::SettingsAction::FocusSearch => {
                            focus_req = spectre_settings::ID_SETTINGS_SEARCH;
                        }
                        spectre_settings::SettingsAction::PostTestNotification { app, title, body } => {
                            let nid = alloc_notif_id();
                            settings_history.insert(
                                0,
                                spectre_settings::NotificationHistoryEntry {
                                    id: nid,
                                    app: app.clone(),
                                    title: title.clone(),
                                    body: body.clone(),
                                    time_label: "now".into(),
                                    dismissed: false,
                                    urgency: 1,
                                },
                            );
                            let notif_json = notif_payload_json(nid, app, title, body, 1, &["Open", "Dismiss"]);
                            frame_bus.push(bus_event_json(
                                "out",
                                "notification",
                                "session",
                                "org.freedesktop.Notifications",
                                "/org/freedesktop/Notifications",
                                "org.freedesktop.Notifications",
                                "Notify",
                                &format!(
                                    "{{\"id\":{nid},\"app\":\"{}\",\"summary\":\"{}\",\"body\":\"{}\"}}",
                                    json_esc(app),
                                    json_esc(title),
                                    json_esc(body)
                                ),
                                Some(&notif_json),
                            ));
                        }
                        spectre_settings::SettingsAction::ClearNotificationHistory => {
                            settings_history.clear();
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-call",
                                "session",
                                "org.freedesktop.Notifications",
                                "/org/freedesktop/Notifications",
                                "org.spectreos.Notifications",
                                "ClearHistory",
                                "{}",
                                None,
                            ));
                        }
                        spectre_settings::SettingsAction::JoinWifi(net, _) => {
                            #[cfg(target_arch = "wasm32")]
                            {
                                for network in &mut settings_sys.wifi_networks {
                                    network.connected = network.ssid == net.ssid;
                                    if network.connected { network.profile = Some("simulated".into()); }
                                }
                                settings_sys.wifi_connected = true;
                                settings_sys.wifi_name = net.ssid.clone();
                                settings_sys.wifi_signal = net.signal;
                                settings_sys.wifi_error = None;
                            }
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-call",
                                "system",
                                "org.freedesktop.NetworkManager",
                                "/org/freedesktop/NetworkManager",
                                "org.freedesktop.NetworkManager",
                                "AddAndActivateConnection",
                                &format!("{{\"ssid\":\"{}\"}}", json_esc(&net.ssid)),
                                None,
                            ));
                        }
                        spectre_settings::SettingsAction::ConnectBluetooth(addr, connect) => {
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-call",
                                "system",
                                "org.bluez",
                                "/org/bluez/hci0",
                                "org.bluez.Device1",
                                if *connect { "Connect" } else { "Disconnect" },
                                &format!("{{\"device\":\"{}\"}}", json_esc(addr)),
                                None,
                            ));
                        }
                        spectre_settings::SettingsAction::LockNow => {
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-call",
                                "system",
                                "org.freedesktop.login1",
                                "/org/freedesktop/login1/session/self",
                                "org.freedesktop.login1.Session",
                                "Lock",
                                "{}",
                                None,
                            ));
                        }
                        spectre_settings::SettingsAction::ShirazLaunchPackage(pkg) => {
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-call",
                                "session",
                                "org.spectreos.Shiraz",
                                "/org/spectreos/Shiraz",
                                "org.spectreos.Shiraz1",
                                "LaunchPackage",
                                &format!("{{\"package\":\"{}\"}}", json_esc(pkg)),
                                None,
                            ));
                        }
                        spectre_settings::SettingsAction::ShirazStopPackage(pkg) => {
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-call",
                                "session",
                                "org.spectreos.Shiraz",
                                "/org/spectreos/Shiraz",
                                "org.spectreos.Shiraz1",
                                "StopPackage",
                                &format!("{{\"package\":\"{}\"}}", json_esc(pkg)),
                                None,
                            ));
                        }
                        spectre_settings::SettingsAction::ShirazStopAll => {
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-call",
                                "session",
                                "org.spectreos.Shiraz",
                                "/org/spectreos/Shiraz",
                                "org.spectreos.Shiraz1",
                                "StopAll",
                                "{}",
                                None,
                            ));
                        }
                        spectre_settings::SettingsAction::ShirazRefresh => {
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-call",
                                "session",
                                "org.spectreos.Shiraz",
                                "/org/spectreos/Shiraz",
                                "org.spectreos.Shiraz1",
                                "Refresh",
                                "{}",
                                None,
                            ));
                        }
                        spectre_settings::SettingsAction::OpenWallpaperStyle => {
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-call",
                                "session",
                                "org.spectreos.Wallpaper1",
                                "/org/spectreos/Wallpaper1",
                                "org.spectreos.Wallpaper1",
                                "LaunchPicker",
                                "{}",
                                None,
                            ));
                        }
                        spectre_settings::SettingsAction::ShowToast(msg) => {
                            let nid = alloc_notif_id();
                            let notif_json = notif_payload_json(nid, "Settings", "Status", msg, 0, &[]);
                            frame_bus.push(bus_event_json(
                                "out",
                                "notification",
                                "session",
                                "org.spectreos.Shell",
                                "/org/spectreos/Shell",
                                "org.spectreos.Shell",
                                "ShowToast",
                                &format!("{{\"message\":\"{}\"}}", json_esc(msg)),
                                Some(&notif_json),
                            ));
                        }
                        other => {
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-call",
                                "session",
                                "org.spectreos.Settings",
                                "/org/spectreos/Settings",
                                "org.spectreos.Settings",
                                "Action",
                                &format!("{{\"action\":\"{}\"}}", json_esc(&format!("{other:?}"))),
                                None,
                            ));
                        }
                    }
                    if !matches!(act, spectre_settings::SettingsAction::None) {
                        frame_logs.push(format!("Settings::{act:?}"));
                    }
                    state_json = format!(
                        "{{\"page\":\"{:?}\",\"darkTheme\":{},\"wifiEnabled\":{},\"shirazEnabled\":{},\"devUnlocked\":{},\"dialogOpen\":{},\"notifHistoryCount\":{}}}",
                        settings_app.current_page(),
                        settings_sys.dark_theme,
                        settings_sys.wifi_enabled,
                        settings_sys.shiraz_enabled,
                        settings_sys.dev_unlocked,
                        settings_app.is_dialog_open(),
                        settings_history.len(),
                    );
                }

                #[cfg(feature = "calendar")]
                Some(AppKind::Calendar) => {
                    let act = calendar.show(f, bounds, 0x4341_4C00_0000_0000, calendar_appearance(dark));
                    for (title, body) in calendar.due_reminders() {
                        let nid = alloc_notif_id();
                        let notif_json = notif_payload_json(nid, "Calendar", &title, &body, 1, &["Snooze", "Open"]);
                        frame_logs.push(format!("Calendar::Reminder({title})"));
                        frame_bus.push(bus_event_json(
                            "out",
                            "notification",
                            "session",
                            "org.freedesktop.Notifications",
                            "/org/freedesktop/Notifications",
                            "org.freedesktop.Notifications",
                            "Notify",
                            &format!(
                                "{{\"id\":{nid},\"app\":\"Calendar\",\"summary\":\"{}\",\"body\":\"{}\"}}",
                                json_esc(&title),
                                json_esc(&body)
                            ),
                            Some(&notif_json),
                        ));
                    }
                    match act {
                        spectre_calendar::Action::None => {}
                        spectre_calendar::Action::Focus(id) => {
                            focus_req = id;
                            frame_logs.push(format!("Calendar::Focus({id})"));
                        }
                        spectre_calendar::Action::Blur => {
                            focus_req = 1;
                            frame_logs.push("Calendar::Blur".into());
                        }
                    }
                    state_json = format!(
                        "{{\"app\":\"calendar\",\"choosingFile\":{}}}",
                        calendar.choosing_file()
                    );
                }

                #[cfg(feature = "keyboard")]
                Some(AppKind::Keyboard) => {
                    let kb_h = keyboard.desired_height_for_viewport(bounds.width, bounds.height);
                    let kb_y = (bounds.height - kb_h).max(64.0);
                    let kb_bounds = Rect {
                        x: 0.0,
                        y: kb_y,
                        width: bounds.width,
                        height: (bounds.height - kb_y).max(120.0),
                    };

                    let mut outs = keyboard.tick(time, kb_bounds.width, kb_bounds.height);
                    if let Some([px, py]) = input.pointer {
                        let lx = px - kb_bounds.x;
                        let ly = py - kb_bounds.y;
                        if input.pressed && py >= kb_y {
                            *keyboard_pressed = true;
                            outs.extend(keyboard.pointer_down(
                                lx,
                                ly,
                                kb_bounds.width,
                                kb_bounds.height,
                                time,
                            ));
                        } else if input.released && *keyboard_pressed {
                            *keyboard_pressed = false;
                            outs.extend(keyboard.pointer_up(
                                lx,
                                ly,
                                kb_bounds.width,
                                kb_bounds.height,
                                time,
                            ));
                        } else if *keyboard_pressed {
                            outs.extend(keyboard.pointer_move(
                                lx,
                                ly,
                                kb_bounds.width,
                                kb_bounds.height,
                                time,
                            ));
                        }
                    } else if input.cancelled && *keyboard_pressed {
                        *keyboard_pressed = false;
                        keyboard.cancel_press();
                    }

                    for ev in outs {
                        match ev {
                            spectre_keyboard::KeyboardOutput::CommitText { text, .. } => {
                                keyboard_text.push_str(&text);
                            }
                            spectre_keyboard::KeyboardOutput::SpecialKey {
                                key: spectre_keyboard::SpecialKey::Backspace,
                                ..
                            } => {
                                let (bytes, _) = spectre_keyboard::touch::erase_last_grapheme_bytes(
                                    keyboard_text,
                                    keyboard_text.len(),
                                );
                                let next_len = keyboard_text.len().saturating_sub(bytes);
                                keyboard_text.truncate(next_len);
                            }
                            spectre_keyboard::KeyboardOutput::SpecialKey {
                                key: spectre_keyboard::SpecialKey::Enter,
                                ..
                            } => keyboard_text.push('\n'),
                            spectre_keyboard::KeyboardOutput::LayoutChanged(layout_id) => {
                                let slug = layout_id.as_str();
                                frame_bus.push(bus_event_json(
                                    "out",
                                    "dbus-signal",
                                    "session",
                                    "org.spectreos.OSK0",
                                    "/org/spectreos/OSK0",
                                    "org.freedesktop.DBus.Properties",
                                    "PropertiesChanged",
                                    &format!("{{\"interface\":\"org.spectreos.OSK0\",\"changed\":{{\"Layout\":\"{slug}\"}}}}"),
                                    None,
                                ));
                            }
                            spectre_keyboard::KeyboardOutput::HideRequested => {
                                frame_bus.push(bus_event_json(
                                    "out",
                                    "dbus-signal",
                                    "session",
                                    "org.spectreos.OSK0",
                                    "/org/spectreos/OSK0",
                                    "org.freedesktop.DBus.Properties",
                                    "PropertiesChanged",
                                    "{\"interface\":\"org.spectreos.OSK0\",\"changed\":{\"Visible\":false}}",
                                    None,
                                ));
                            }
                            _ => {}
                        }
                    }

                    if !keyboard_overlay {
                    f.clear(Color(22, 23, 28, 255));
                    f.paint_rect(
                        Rect {
                            x: 12.0,
                            y: 12.0,
                            width: (bounds.width - 24.0).max(40.0),
                            height: (kb_y - 24.0).max(48.0),
                        },
                        12.0,
                        Color(35, 37, 45, 255),
                    );
                    f.styled_text(
                        Rect {
                            x: 24.0,
                            y: 20.0,
                            width: (bounds.width - 48.0).max(40.0),
                            height: (kb_y - 40.0).max(32.0),
                        },
                        &format!("{keyboard_text}|"),
                        Color(240, 242, 248, 255),
                        TextStyle {
                            size: 18.0,
                            weight: 400,
                            align: 0,
                            ..TextStyle::default()
                        },
                    );
                    }
                    keyboard.render(kb_bounds, &mut extra_kb_cmds);
                    if let Some(deadline) = keyboard.next_timer_deadline() {
                        f.wake_at(deadline);
                    }
                    state_json = format!(
                        "{{\"layout\":\"{}\",\"level\":{},\"shift\":\"{:?}\",\"emojiOpen\":{},\"persianFont\":\"Shabnam\",\"prefix\":\"{}\",\"textLen\":{},\"text\":\"{}\"}}",
                        keyboard.layout_id.as_str(),
                        keyboard.level_idx,
                        keyboard.shift_state,
                        keyboard.emoji_open,
                        json_esc(&keyboard.typing_prefix),
                        keyboard_text.chars().count(),
                        json_esc(keyboard_text),
                    );
                }

                #[cfg(feature = "notifications")]
                Some(AppKind::Notifications) => {
                    for kind in notif_push_queue.drain(..) {
                        let id = *notif_next_id;
                        *notif_next_id = notif_next_id.wrapping_add(1).max(100);
                        let incoming = build_sample_notification(id, kind);
                        let summary = incoming.summary.clone();
                        let app_name = incoming.app_name.clone();
                        let body = incoming.body.clone();
                        let urgency = incoming.urgency;
                        notif_shell.push_freedesktop_notification(incoming, time);
                        frame_logs.push(format!("Notifications::Push(#{id} {app_name}: {summary})"));
                        frame_bus.push(bus_event_json(
                            "in",
                            "notification",
                            "session",
                            "org.freedesktop.Notifications",
                            "/org/freedesktop/Notifications",
                            "org.freedesktop.Notifications",
                            "Notify",
                            &format!(
                                "{{\"id\":{id},\"app\":\"{}\",\"summary\":\"{}\",\"body\":\"{}\",\"urgency\":{urgency}}}",
                                json_esc(&app_name),
                                json_esc(&summary),
                                json_esc(&body)
                            ),
                            None,
                        ));
                    }
                    notif_shell.tick_notifications(time);
                    #[cfg(target_arch = "wasm32")]
                    notif_shell.set_dark_theme(dark);

                    #[cfg(target_arch = "wasm32")]
                    if *notif_mode == 0 {
                        notif_shell.pin_heads_up_debug(time);
                    }
                    mock_wifi.advance(notif_shell.wifi_preview_state(), time);
                    notif_shell.show(f, bounds.width, bounds.height, input, notif_gmail_buf);
                    let sys = notif_shell.wifi_preview_state();
                    let previous = mock_wifi.phase(sys);
                    mock_wifi.advance(sys, time);
                    if mock_wifi.phase(sys) != previous {
                        f.continuous(bounds);
                    }

                    for cmd in notif_shell.take_host_commands() {
                        frame_logs.push(format!("Wisp::{cmd:?}"));
                        match cmd {
                            wisp::HostCommand::JoinWifi(network, _) => {
                                mock_wifi.join(notif_shell.wifi_preview_state(), network.ssid, time);
                                f.continuous(bounds);
                            }
                            wisp::HostCommand::NotifyClosed { id, reason } => {
                                frame_bus.push(bus_event_json(
                                    "out",
                                    "dbus-signal",
                                    "session",
                                    "org.freedesktop.Notifications",
                                    "/org/freedesktop/Notifications",
                                    "org.freedesktop.Notifications",
                                    "NotificationClosed",
                                    &format!("{{\"id\":{id},\"reason\":{reason}}}"),
                                    None,
                                ));
                            }
                            wisp::HostCommand::NotifyActionInvoked { id, action_key } => {
                                frame_bus.push(bus_event_json(
                                    "out",
                                    "dbus-signal",
                                    "session",
                                    "org.freedesktop.Notifications",
                                    "/org/freedesktop/Notifications",
                                    "org.freedesktop.Notifications",
                                    "ActionInvoked",
                                    &format!("{{\"id\":{id},\"action_key\":\"{}\"}}", json_esc(&action_key)),
                                    None,
                                ));
                            }
                            other => {
                                frame_bus.push(bus_event_json(
                                    "out",
                                    "dbus-call",
                                    "session",
                                    "org.spectreos.Wisp",
                                    "/org/spectreos/Wisp",
                                    "org.spectreos.Wisp",
                                    "HostCommand",
                                    &format!("{{\"command\":\"{}\"}}", json_esc(&format!("{other:?}"))),
                                    None,
                                ));
                            }
                        }
                    }
                    if let Some(deadline) = mock_wifi.deadline() {
                        f.wake_at(deadline);
                    }
                    if *notif_mode == 5 {
                        let sys = notif_shell.wifi_preview_state();
                        state_json = format!(
                            "{{\"mode\":\"wifi-demo\",\"wifiPhase\":\"{}\",\"wifiEnabled\":{},\"wifiConnected\":{},\"wifiName\":\"{}\"}}",
                            mock_wifi.phase(sys), sys.wifi_enabled, sys.wifi_connected, json_esc(&sys.wifi_name),
                        );
                    } else {
                        #[cfg(target_arch = "wasm32")]
                        {
                            state_json = notif_shell.debug_notifications_state_json(*notif_mode, time);
                        }
                        #[cfg(not(target_arch = "wasm32"))]
                        {
                            state_json = "{\"app\":\"notifications\"}".into();
                        }
                    }
                    for hap in notif_shell.drain_haptics() {
                        frame_logs.push(format!("Haptic::{hap:?}"));
                    }
                }

                #[cfg(feature = "updater")]
                Some(AppKind::Updater) => {
                    #[cfg(target_arch = "wasm32")]
                    if let Some((_, _, prompt, keyboard)) = updater_auth {
                        let decision = keyboard.show(f, bounds, prompt, &mut extra_kb_cmds);
                        let auth_phase = if prompt.rejected() { "auth_retry" } else { "auth_required" };
                        if decision != spectre_polkit::Decision::Pending {
                            let (request_id, manifest, _, _) = updater_auth.take().unwrap();
                            updater.finish_demo_auth(
                                request_id,
                                manifest,
                                decision == spectre_polkit::Decision::Approved,
                                f.time(),
                            );
                            f.wake_at(f.time() + 0.01);
                        }
                        state_json = format!(r#"{{"app":"updater","phase":"{auth_phase}"}}"#);
                        return;
                    }
                    let act = updater.show(f, bounds, dark);
                    #[cfg(target_arch = "wasm32")]
                    if let spectre_updater::UpdaterAction::InstallUpdate { request_id, manifest, .. } = &act {
                        *updater_auth = Some((*request_id, manifest.clone(), spectre_polkit::Prompt::default(), updater_keyboard::PasswordKeyboard::default()));
                        f.wake_at(f.time() + 0.01);
                    }
                    match &act {
                        spectre_updater::UpdaterAction::None => {}
                        spectre_updater::UpdaterAction::Notify { title, body } => {
                            let nid = alloc_notif_id();
                            let notif_json = notif_payload_json(
                                nid,
                                "System Update",
                                title,
                                body,
                                1,
                                &["Open Updater"],
                            );
                            frame_bus.push(bus_event_json(
                                "out",
                                "notification",
                                "session",
                                "org.freedesktop.Notifications",
                                "/org/freedesktop/Notifications",
                                "org.freedesktop.Notifications",
                                "Notify",
                                &format!(
                                    "{{\"id\":{nid},\"app\":\"System Update\",\"summary\":\"{}\",\"body\":\"{}\"}}",
                                    json_esc(title),
                                    json_esc(body)
                                ),
                                Some(&notif_json),
                            ));
                        }
                        spectre_updater::UpdaterAction::RebootNow => {
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-call",
                                "system",
                                "org.freedesktop.login1",
                                "/org/freedesktop/login1",
                                "org.freedesktop.login1.Manager",
                                "Reboot",
                                "{\"interactive\":false}",
                                None,
                            ));
                        }
                        other => {
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-call",
                                "session",
                                "org.spectreos.Updater",
                                "/org/spectreos/Updater",
                                "org.spectreos.Updater",
                                "Action",
                                &format!("{{\"action\":\"{}\"}}", json_esc(&format!("{other:?}"))),
                                None,
                            ));
                        }
                    }
                    if !matches!(act, spectre_updater::UpdaterAction::None) {
                        frame_logs.push(format!("Updater::{act:?}"));
                    }
                    #[cfg(target_arch = "wasm32")]
                    {
                        state_json = updater.debug_state_json();
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        state_json = "{\"app\":\"updater\"}".into();
                    }
                }

                #[cfg(feature = "wallpaper")]
                Some(AppKind::Wallpaper) => {
                    let act = wallpaper.show(f, bounds);
                    match &act {
                        spectre_wallpaper::WallpaperAction::None => {}
                        spectre_wallpaper::WallpaperAction::ApplyPreset {
                            request_id,
                            index,
                            destination,
                        } => {
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-call",
                                "session",
                                "org.spectreos.Wallpaper1",
                                "/org/spectreos/Wallpaper1",
                                "org.spectreos.Wallpaper1",
                                "SetPreset",
                                &format!("{{\"index\":{index},\"destination\":\"{destination:?}\"}}"),
                                None,
                            ));
                            wallpaper.apply_event(
                                spectre_wallpaper::WorkerEvent::ApplySucceeded {
                                    request_id: *request_id,
                                    destination: *destination,
                                    summary: format!("Preset #{index} applied"),
                                },
                                time,
                            );
                        }
                        spectre_wallpaper::WallpaperAction::ApplyPhoto {
                            request_id,
                            path,
                            destination,
                            ..
                        } => {
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-call",
                                "session",
                                "org.spectreos.Wallpaper1",
                                "/org/spectreos/Wallpaper1",
                                "org.spectreos.Wallpaper1",
                                "SetImage",
                                &format!(
                                    "{{\"path\":\"{}\",\"destination\":\"{destination:?}\"}}",
                                    json_esc(path)
                                ),
                                None,
                            ));
                            wallpaper.apply_event(
                                spectre_wallpaper::WorkerEvent::ApplySucceeded {
                                    request_id: *request_id,
                                    destination: *destination,
                                    summary: "Photo applied".into(),
                                },
                                time,
                            );
                        }
                        spectre_wallpaper::WallpaperAction::ApplyLive {
                            request_id,
                            id,
                            destination,
                        } => {
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-call",
                                "session",
                                "org.spectreos.Wallpaper1",
                                "/org/spectreos/Wallpaper1",
                                "org.spectreos.Wallpaper1",
                                "SetLiveWallpaper",
                                &format!(
                                    "{{\"id\":\"{}\",\"destination\":\"{destination:?}\"}}",
                                    json_esc(id)
                                ),
                                None,
                            ));
                            wallpaper.apply_event(
                                spectre_wallpaper::WorkerEvent::ApplySucceeded {
                                    request_id: *request_id,
                                    destination: *destination,
                                    summary: format!("Live wallpaper {id} active"),
                                },
                                time,
                            );
                        }
                        spectre_wallpaper::WallpaperAction::SavePrefs(_) => {
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-signal",
                                "session",
                                "org.spectreos.Wallpaper1",
                                "/org/spectreos/Wallpaper1",
                                "org.spectreos.Wallpaper1",
                                "ColorsChanged",
                                "{\"source\":\"prefs\"}",
                                None,
                            ));
                        }
                        spectre_wallpaper::WallpaperAction::LoadPhoto { path, .. } => {
                            frame_bus.push(bus_event_json(
                                "out",
                                "dbus-call",
                                "session",
                                "org.freedesktop.portal.Desktop",
                                "/org/freedesktop/portal/desktop",
                                "org.freedesktop.portal.FileChooser",
                                "OpenFile",
                                &format!("{{\"path\":\"{}\"}}", json_esc(path)),
                                None,
                            ));
                        }
                    }
                    if !matches!(act, spectre_wallpaper::WallpaperAction::None) {
                        frame_logs.push(format!("Wallpaper::{act:?}"));
                    }
                    #[cfg(target_arch = "wasm32")]
                    {
                        state_json = wallpaper.debug_state_json();
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        state_json = "{\"app\":\"wallpaper\"}".into();
                    }
                }

                None => {
                    f.label("No apps enabled in bhoo-web-debug Cargo features.");
                }
            });
        }

        #[cfg(any(feature = "keyboard", all(feature = "updater", target_arch = "wasm32")))]
        if !extra_kb_cmds.is_empty() {
            h.ui.text_metrics.system_font.resolve_commands(&mut extra_kb_cmds);
            h.commands.extend(extra_kb_cmds);
        }

        if focus_req != 0 {
            h.focus_request = focus_req;
        }
        for log in frame_logs {
            h.push_log(log);
        }
        for bus_ev in frame_bus {
            h.push_bus_raw(bus_ev);
        }
        h.state_json = state_json;
        #[cfg(feature = "notifications")]
        if matches!(h.active_kind(), Some(AppKind::Notifications)) {
            h.font_style = h.notif_shell.font_style();
        }

        encode_packet(&h.ui, &h.commands, h.active_idx as u32, &mut h.packet);
        h.packet.as_ptr() as usize as u32
    })
}

#[cfg(all(feature = "updater", target_arch = "wasm32"))]
mod updater_keyboard;
mod packet;
use packet::encode_packet;
