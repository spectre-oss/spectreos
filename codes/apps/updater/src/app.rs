//! Core `libbhoo` UI and state machine for SpectreOS System Updater (`org.spectreos.Updater`).
//!
//! Renders immediately on frame 1 from in-memory state; all network, Nix, and system calls
//! execute off-thread and arrive via [`UpdaterApp::apply_event`].

use crate::model::{
    ChannelId, ChannelManifest, CheckOutcome, KeepGenerations, SystemProbe, TRUSTED_PUBLIC_KEY, UpdatePhase,
    UpdaterAction, UpdaterPage, UpdaterPrefs, WorkerEvent,
};
#[cfg(target_arch = "wasm32")]
use crate::model::json_escape;
use crate::theme::{Palette, emphasized_decelerate, mono_style, text_style};
use bhoo::{Color, Frame, Rect, Role, SystemIcon};

#[cfg(target_arch = "wasm32")]
use crate::wasm_demo::WasmDemoBackend;

const BASE_ID: u64 = 0x5550_4454_0000_0000;
const ID_TOP_BACK: u64 = BASE_ID + 1;
const ID_TOP_HISTORY: u64 = BASE_ID + 2;
const ID_TOP_PREFS: u64 = BASE_ID + 3;
const ID_SCROLL_HOME: u64 = BASE_ID + 10;
const ID_SCROLL_GENS: u64 = BASE_ID + 11;
const ID_SCROLL_PREFS: u64 = BASE_ID + 12;
const ID_SCROLL_APPS: u64 = BASE_ID + 13;
const ID_PRIMARY_CTA: u64 = BASE_ID + 20;
const ID_SECONDARY_CTA: u64 = BASE_ID + 21;
const ID_ROW_GENS: u64 = BASE_ID + 30;
const ID_ROW_PREFS: u64 = BASE_ID + 31;
const ID_ROW_APPS: u64 = BASE_ID + 32;
const ID_GC_BUTTON: u64 = BASE_ID + 40;
const ID_GEN_BASE: u64 = BASE_ID + 100;
const ID_CHAN_BASE: u64 = BASE_ID + 400;
const ID_PREF_WIFI: u64 = BASE_ID + 500;
const ID_PREF_AUTO: u64 = BASE_ID + 501;
const ID_KEEP_BASE: u64 = BASE_ID + 520;

#[derive(Clone, Debug)]
struct PageTransition {
    from: UpdaterPage,
    is_push: bool,
    start_time: f64,
}

pub struct UpdaterApp {
    pub page: UpdaterPage,
    pub prefs: UpdaterPrefs,
    pub system: SystemProbe,
    pub phase: UpdatePhase,
    next_request_id: u64,
    active_check_id: Option<u64>,
    active_install_id: Option<u64>,
    active_gen_op_id: Option<u64>,
    pending_rollback_confirm: Option<u32>,
    home_scroll: f32,
    apps_scroll: f32,
    gens_scroll: f32,
    prefs_scroll: f32,
    transition: Option<PageTransition>,
    toast: Option<(String, f64)>,
    auto_check_dispatched: bool,
    last_time: f64,
    #[cfg(target_arch = "wasm32")]
    wasm_demo: WasmDemoBackend,
}

impl Default for UpdaterApp {
    fn default() -> Self {
        #[cfg(target_arch = "wasm32")]
        let system = WasmDemoBackend::initial_probe();
        #[cfg(not(target_arch = "wasm32"))]
        let system = SystemProbe::default();

        Self {
            page: UpdaterPage::Home,
            prefs: UpdaterPrefs::default(),
            system,
            phase: UpdatePhase::Idle,
            next_request_id: 1,
            active_check_id: None,
            active_install_id: None,
            active_gen_op_id: None,
            pending_rollback_confirm: None,
            home_scroll: 0.0,
            apps_scroll: 0.0,
            gens_scroll: 0.0,
            prefs_scroll: 0.0,
            transition: None,
            toast: None,
            auto_check_dispatched: false,
            last_time: 0.0,
            #[cfg(target_arch = "wasm32")]
            wasm_demo: WasmDemoBackend::default(),
        }
    }
}

impl UpdaterApp {
    pub fn with_channel(mut self, channel: ChannelId) -> Self {
        self.prefs.channel = channel;
        self
    }

    pub fn navigate(&mut self, next: UpdaterPage, now: f64) {
        if self.page == next {
            return;
        }
        let is_push = matches!(self.page, UpdaterPage::Home) && !matches!(next, UpdaterPage::Home);
        self.transition = Some(PageTransition {
            from: self.page,
            is_push,
            start_time: now,
        });
        self.page = next;
        self.pending_rollback_confirm = None;
    }

    pub fn back(&mut self, now: f64) -> bool {
        if self.pending_rollback_confirm.is_some() {
            self.pending_rollback_confirm = None;
            return true;
        }
        if self.page != UpdaterPage::Home {
            self.navigate(UpdaterPage::Home, now);
            return true;
        }
        false
    }

    pub fn show_toast(&mut self, msg: impl Into<String>, now: f64) {
        self.toast = Some((msg.into(), now + 2.8));
    }

    fn alloc_request_id(&mut self) -> u64 {
        let id = self.next_request_id;
        self.next_request_id = self.next_request_id.saturating_add(1).max(1);
        id
    }

    /// Starts an asynchronous update check and returns the action for the native host.
    pub fn trigger_check(&mut self, now: f64) -> UpdaterAction {
        let req_id = self.alloc_request_id();
        self.active_check_id = Some(req_id);
        self.phase = UpdatePhase::Checking;
        #[cfg(target_arch = "wasm32")]
        {
            self.wasm_demo.start_check(req_id, self.prefs.channel, now);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = now;
        UpdaterAction::CheckForUpdates {
            request_id: req_id,
            channel: self.prefs.channel,
            cache_url: self.prefs.cache_url.clone(),
        }
    }

    pub fn begin_install(&mut self, manifest: ChannelManifest) -> UpdaterAction {
        let request_id = self.alloc_request_id();
        self.active_install_id = Some(request_id);
        self.phase = UpdatePhase::Downloading {
            target_version: manifest.version.clone(),
            progress: 0.04,
            stage_label: "1/3 · Starting delta transfer".into(),
            detail: "Preparing signed Nix update…".into(),
        };
        UpdaterAction::InstallUpdate {
            request_id,
            manifest,
            cache_url: self.prefs.cache_url.clone(),
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn finish_demo_auth(
        &mut self,
        request_id: u64,
        manifest: ChannelManifest,
        approved: bool,
        now: f64,
    ) {
        if approved {
            self.wasm_demo.start_install(request_id, manifest, now);
        } else {
            self.active_install_id = None;
            self.phase = UpdatePhase::UpdateAvailable {
                manifest,
                checked_at: "Demo".into(),
                delta_hint: "Simulated update".into(),
            };
            self.show_toast("Authentication cancelled", now);
        }
    }

    /// Consumes a worker event and returns an optional follow-up action (e.g. D-Bus notification).
    pub fn apply_event(&mut self, event: WorkerEvent, now: f64) -> UpdaterAction {
        match event {
            WorkerEvent::SystemProbed {
                probe,
                loaded_prefs,
            } => {
                if let Some(prefs) = loaded_prefs {
                    self.prefs = prefs;
                } else if !self.system.loaded {
                    self.prefs.channel = ChannelId::detect_for_hostname(&probe.device_name);
                }
                self.system = probe;
                if !self.auto_check_dispatched && self.prefs.auto_check && matches!(self.phase, UpdatePhase::Idle) {
                    self.auto_check_dispatched = true;
                    return self.trigger_check(now);
                }
                UpdaterAction::None
            }
            WorkerEvent::CheckFinished {
                request_id,
                outcome,
            } => {
                // Discard stale results from a superseded channel or earlier check.
                if self.active_check_id != Some(request_id) {
                    return UpdaterAction::None;
                }
                self.active_check_id = None;
                match outcome {
                    CheckOutcome::AlreadyStaged { version, toplevel } => {
                        self.phase = UpdatePhase::RebootRequired {
                            target_version: version,
                            toplevel,
                        };
                        UpdaterAction::None
                    }
                    CheckOutcome::UpToDate { checked_at, note } => {
                        self.phase = UpdatePhase::UpToDate { checked_at, note };
                        UpdaterAction::None
                    }
                    CheckOutcome::UpdateAvailable {
                        manifest,
                        checked_at,
                        delta_hint,
                    } => {
                        let ver = manifest.version.clone();
                        let ch = manifest.channel.clone();
                        self.phase = UpdatePhase::UpdateAvailable {
                            manifest,
                            checked_at,
                            delta_hint,
                        };
                        UpdaterAction::Notify {
                            title: format!("SpectreOS {ver} available"),
                            body: format!("Signed delta update ready on {ch} via cache.spectre.foo"),
                        }
                    }
                    CheckOutcome::Failed { message, detail } => {
                        self.phase = UpdatePhase::Failed { message, detail };
                        UpdaterAction::None
                    }
                }
            }
            WorkerEvent::DownloadProgress {
                request_id,
                target_version,
                progress,
                stage_label,
                detail,
            } => {
                if self.active_install_id != Some(request_id) {
                    return UpdaterAction::None;
                }
                self.phase = UpdatePhase::Downloading {
                    target_version,
                    progress: progress.clamp(0.0, 1.0),
                    stage_label,
                    detail,
                };
                UpdaterAction::None
            }
            WorkerEvent::ApplyingPhase {
                request_id,
                target_version,
                detail,
            } => {
                if self.active_install_id != Some(request_id) {
                    return UpdaterAction::None;
                }
                self.phase = UpdatePhase::Applying {
                    target_version,
                    detail,
                };
                UpdaterAction::None
            }
            WorkerEvent::InstallFinished { request_id, result } => {
                if self.active_install_id != Some(request_id) {
                    return UpdaterAction::None;
                }
                self.active_install_id = None;
                match result {
                    Ok((version, toplevel)) => {
                        self.phase = UpdatePhase::RebootRequired {
                            target_version: version.clone(),
                            toplevel,
                        };
                        self.show_toast(format!("SpectreOS {version} staged for restart"), now);
                        UpdaterAction::Notify {
                            title: "System update ready".into(),
                            body: format!("Restart to complete installing SpectreOS {version}."),
                        }
                    }
                    Err(err) => {
                        self.phase = UpdatePhase::Failed {
                            message: "Update did not complete".into(),
                            detail: Some(err),
                        };
                        UpdaterAction::None
                    }
                }
            }
            WorkerEvent::RollbackFinished {
                request_id,
                generation,
                result,
            } => {
                if self.active_gen_op_id != Some(request_id) {
                    return UpdaterAction::None;
                }
                self.active_gen_op_id = None;
                self.pending_rollback_confirm = None;
                match result {
                    Ok(()) => {
                        self.phase = UpdatePhase::RebootRequired {
                            target_version: format!("Generation #{generation}"),
                            toplevel: self
                                .system
                                .generations
                                .iter()
                                .find(|g| g.number == generation)
                                .map(|g| g.store_path.clone())
                                .unwrap_or_default(),
                        };
                        self.show_toast(
                            format!("Generation #{generation} selected — restart to apply"),
                            now,
                        );
                        UpdaterAction::Notify {
                            title: format!("Generation #{generation} selected for next boot"),
                            body: "Restart your device to boot the selected NixOS generation.".into(),
                        }
                    }
                    Err(err) => {
                        self.show_toast(format!("Rollback failed: {err}"), now);
                        UpdaterAction::None
                    }
                }
            }
            WorkerEvent::RebootFailed(error) => {
                self.show_toast(format!("Reboot failed: {error}"), now);
                UpdaterAction::None
            }
            WorkerEvent::GcFinished { request_id, result } => {
                if self.active_gen_op_id != Some(request_id) {
                    return UpdaterAction::None;
                }
                self.active_gen_op_id = None;
                match result {
                    Ok(summary) => self.show_toast(summary, now),
                    Err(err) => self.show_toast(format!("Cleanup failed: {err}"), now),
                }
                UpdaterAction::None
            }
        }
    }

    pub fn is_busy(&self) -> bool {
        self.phase.is_busy() || self.active_gen_op_id.is_some()
    }

    #[cfg(target_arch = "wasm32")]
    pub fn debug_state_json(&self) -> String {
        let target_ver = match &self.phase {
            UpdatePhase::UpdateAvailable { manifest, .. } => manifest.version.as_str(),
            UpdatePhase::Downloading { target_version, .. }
            | UpdatePhase::Applying { target_version, .. }
            | UpdatePhase::RebootRequired { target_version, .. } => target_version.as_str(),
            _ => "",
        };
        format!(
            "{{\"app\":\"updater\",\"page\":\"{}\",\"phase\":\"{}\",\"channel\":\"{}\",\"wifiOnly\":{},\"autoCheck\":{},\"generationCount\":{},\"appCount\":{},\"currentGeneration\":{},\"targetVersion\":\"{}\",\"busy\":{}}}",
            self.page.slug(),
            self.phase.slug(),
            self.prefs.channel.slug(),
            self.prefs.wifi_only,
            self.prefs.auto_check,
            self.system.generations.len(),
            self.system.apps.len(),
            self.system.current_generation.unwrap_or(0),
            json_escape(target_ver),
            self.is_busy(),
        )
    }

    /// Render the current frame and return any requested host action.
    pub fn show(&mut self, f: &mut Frame<'_>, bounds: Rect, dark: bool) -> UpdaterAction {
        let now = f.time();
        self.last_time = now;
        let p = Palette::for_dark(dark);

        let mut action = UpdaterAction::None;

        #[cfg(target_arch = "wasm32")]
        {
            let events = self.wasm_demo.poll(now);
            for ev in events {
                let next = self.apply_event(ev, now);
                if !matches!(next, UpdaterAction::None) {
                    action = next;
                }
            }
            if self.wasm_demo.has_pending() {
                f.wake_at(now + 0.05);
            }
        }

        // Clear background cleanly on frame 1.
        f.clear(p.background);

        let top_h = 60.0;
        let top_rect = Rect {
            x: bounds.x,
            y: bounds.y,
            width: bounds.width,
            height: top_h,
        };
        let body_rect = Rect {
            x: bounds.x,
            y: bounds.y + top_h,
            width: bounds.width,
            height: (bounds.height - top_h).max(1.0),
        };

        // Top app bar
        if let Some(bar_act) = self.paint_top_bar(f, top_rect, &p, now) {
            action = bar_act;
        }

        // Subtle slide/fade transition between Home and subpages (Android 13 emphasized decelerate).
        let mut slide_x = 0.0_f32;
        if let Some(tr) = &self.transition {
            let dur = 0.24_f64;
            let raw = ((now - tr.start_time) / dur).clamp(0.0, 1.0) as f32;
            if raw >= 1.0 || f.reduced_motion() {
                self.transition = None;
            } else {
                let eased = emphasized_decelerate(raw);
                let dir = if tr.is_push { 1.0 } else { -1.0 };
                slide_x = (1.0 - eased) * 28.0 * dir;
                f.wake_at(now + 1.0 / 60.0);
            }
        }

        let shifted_body = Rect {
            x: body_rect.x + slide_x,
            ..body_rect
        };

        let page_act = match self.page {
            UpdaterPage::Home => self.paint_home_page(f, shifted_body, &p, now),
            UpdaterPage::Apps => self.paint_apps_page(f, shifted_body, &p, now),
            UpdaterPage::Generations => self.paint_generations_page(f, shifted_body, &p, now),
            UpdaterPage::Preferences => self.paint_preferences_page(f, shifted_body, &p, now),
        };
        if !matches!(page_act, UpdaterAction::None) {
            action = page_act;
        }

        // Schedule continuous animation frames only while busy (spinner/progress) or toast active.
        if self.is_busy() {
            f.continuous(body_rect);
            f.wake_at(now + 1.0 / 30.0);
        }

        // Toast pill overlay
        if let Some((ref msg, until)) = self.toast {
            if now < until {
                let tw = (bounds.width - 40.0).min(320.0);
                let tr = Rect {
                    x: bounds.x + (bounds.width - tw) * 0.5,
                    y: bounds.y + bounds.height - 58.0,
                    width: tw,
                    height: 40.0,
                };
                f.paint_rect(tr, 20.0, Color(28, 33, 44, 242));
                f.styled_text(
                    tr.inset(6.0),
                    msg,
                    Color(242, 246, 255, 255),
                    text_style(12.5, 500, 1),
                );
                f.wake_at(until);
            } else {
                self.toast = None;
            }
        }

        // Keep unused field warning quiet on native builds.
        let _ = self.transition.as_ref().map(|t| t.from);
        action
    }

    fn paint_top_bar(
        &mut self,
        f: &mut Frame<'_>,
        rect: Rect,
        p: &Palette,
        now: f64,
    ) -> Option<UpdaterAction> {
        f.paint_rect(rect, 0.0, p.background);
        f.paint_line(
            [rect.x, rect.y + rect.height - 1.0],
            [rect.x + rect.width, rect.y + rect.height - 1.0],
            1.0,
            p.divider.opacity(0.6),
        );

        let mut title_x = rect.x + 20.0;
        if self.page != UpdaterPage::Home {
            let back_rect = Rect {
                x: rect.x + 8.0,
                y: rect.y + (rect.height - 44.0) * 0.5,
                width: 44.0,
                height: 44.0,
            };
            let r = f.target(ID_TOP_BACK, back_rect, "Back", true, Role::Button);
            f.state_layer(r, 22.0, p.on_surface);
            f.paint_system_icon(back_rect.inset(10.0), SystemIcon::Back, p.on_surface);
            if r.clicked {
                self.back(now);
            }
            title_x = rect.x + 56.0;
        }

        let title = match self.page {
            UpdaterPage::Home => "System update",
            UpdaterPage::Apps => "Apps",
            UpdaterPage::Generations => "System generations",
            UpdaterPage::Preferences => "Update preferences",
        };
        let right_reserve = if self.page == UpdaterPage::Home { 104.0 } else { 20.0 };
        f.styled_text(
            Rect {
                x: title_x,
                y: rect.y,
                width: (rect.width - (title_x - rect.x) - right_reserve).max(40.0),
                height: rect.height,
            },
            title,
            p.on_surface,
            text_style(20.0, 600, 0),
        );

        if self.page == UpdaterPage::Home {
            let prefs_rect = Rect {
                x: rect.x + rect.width - 52.0,
                y: rect.y + (rect.height - 44.0) * 0.5,
                width: 44.0,
                height: 44.0,
            };
            let r_prefs = f.target(
                ID_TOP_PREFS,
                prefs_rect,
                "Preferences",
                true,
                Role::Button,
            );
            f.state_layer(r_prefs, 22.0, p.on_surface);
            f.paint_system_icon(prefs_rect.inset(10.0), SystemIcon::Settings, p.on_surface_variant);
            if r_prefs.clicked {
                self.navigate(UpdaterPage::Preferences, now);
            }

            let hist_rect = Rect {
                x: rect.x + rect.width - 98.0,
                y: rect.y + (rect.height - 44.0) * 0.5,
                width: 44.0,
                height: 44.0,
            };
            let r_hist = f.target(ID_TOP_HISTORY, hist_rect, "Generations", true, Role::Button);
            f.state_layer(r_hist, 22.0, p.on_surface);
            f.paint_system_icon(hist_rect.inset(10.0), SystemIcon::History, p.on_surface_variant);
            if r_hist.clicked {
                self.navigate(UpdaterPage::Generations, now);
            }
        }

        None
    }

    fn paint_home_page(
        &mut self,
        f: &mut Frame<'_>,
        area: Rect,
        p: &Palette,
        now: f64,
    ) -> UpdaterAction {
        let pad = 16.0;
        let card_w = (area.width - pad * 2.0).max(180.0);
        let hero_h = match &self.phase {
            UpdatePhase::UpdateAvailable { .. } => 316.0,
            UpdatePhase::Downloading { .. } | UpdatePhase::Applying { .. } => 286.0,
            UpdatePhase::RebootRequired { .. } | UpdatePhase::Failed { .. } => 270.0,
            _ => 244.0,
        };
        let apps_row_h = 68.0;
        let total_content_h = 14.0 + hero_h + 14.0 + 146.0 + 14.0 + apps_row_h + 14.0 + 132.0 + 14.0 + 134.0 + 28.0;
        let max_scroll = (total_content_h - area.height).max(0.0);
        self.home_scroll = self.home_scroll.clamp(0.0, max_scroll);
        f.scroll_viewport(ID_SCROLL_HOME, area, &mut self.home_scroll, max_scroll);

        let mut action = UpdaterAction::None;
        let scroll = self.home_scroll;

        f.within(area, |f| {
            let mut y = area.y + 14.0 - scroll;

            // 1. Hero status card
            let hero = Rect {
                x: area.x + pad,
                y,
                width: card_w,
                height: hero_h,
            };
            f.paint_rect(hero, 24.0, p.surface);
            action = self.paint_hero_card(f, hero, p, now);
            y += hero_h + 14.0;

            // 2. Installed system card
            let sys_card = Rect {
                x: area.x + pad,
                y,
                width: card_w,
                height: 146.0,
            };
            f.paint_rect(sys_card, 20.0, p.surface);
            paint_section_title(f, sys_card, "Installed system", SystemIcon::PhoneInfo, p);
            let gen_label = self
                .system
                .current_generation
                .map(|g| format!("Generation #{g}"))
                .unwrap_or_else(|| "Non-NixOS host".into());
            paint_kv_row(f, sys_card.x + 16.0, sys_card.y + 46.0, card_w - 32.0, "Device", &self.system.device_name, p, false);
            paint_kv_row(f, sys_card.x + 16.0, sys_card.y + 72.0, card_w - 32.0, "Version", &self.system.os_version, p, false);
            paint_kv_row(f, sys_card.x + 16.0, sys_card.y + 98.0, card_w - 32.0, "Profile", &gen_label, p, false);
            paint_kv_row(
                f,
                sys_card.x + 16.0,
                sys_card.y + 120.0,
                card_w - 32.0,
                "Store hash",
                self.system.short_toplevel_hash(),
                p,
                true,
            );
            y += 146.0 + 14.0;

            let apps_row = Rect {
                x: area.x + pad,
                y,
                width: card_w,
                height: apps_row_h,
            };
            f.paint_rect(apps_row, 20.0, p.surface);
            let app_summary = if self.system.apps.is_empty() {
                "Installed versions and updates".into()
            } else {
                format!("{} bundled apps · Versions and updates", self.system.apps.len())
            };
            if paint_nav_row(f, ID_ROW_APPS, apps_row, "Apps", &app_summary, SystemIcon::AppsGrid, p) {
                self.navigate(UpdaterPage::Apps, now);
            }
            y += apps_row_h + 14.0;

            // 3. Binary cache & trust card
            let cache_card = Rect {
                x: area.x + pad,
                y,
                width: card_w,
                height: 132.0,
            };
            f.paint_rect(cache_card, 20.0, p.surface);
            paint_section_title(f, cache_card, "Signed delta source", SystemIcon::Security, p);
            paint_kv_row(
                f,
                cache_card.x + 16.0,
                cache_card.y + 46.0,
                card_w - 32.0,
                "Channel",
                self.prefs.channel.slug(),
                p,
                true,
            );
            paint_kv_row(
                f,
                cache_card.x + 16.0,
                cache_card.y + 72.0,
                card_w - 32.0,
                "Mirror",
                self.prefs.cache_url.trim_start_matches("https://"),
                p,
                true,
            );
            paint_kv_row(
                f,
                cache_card.x + 16.0,
                cache_card.y + 98.0,
                card_w - 32.0,
                "Signing key",
                "cache.spectre.foo-1 (Ed25519)",
                p,
                false,
            );
            y += 132.0 + 14.0;

            // 4. Navigation rows card (System generations + Update preferences)
            let nav_card = Rect {
                x: area.x + pad,
                y,
                width: card_w,
                height: 134.0,
            };
            f.paint_rect(nav_card, 20.0, p.surface);
            let gens_sub = if !self.system.loaded {
                "Loading installed generations…".into()
            } else if self.system.generations.is_empty() {
                "No NixOS generations detected on this host".into()
            } else {
                format!(
                    "{} generation(s) available for instant rollback",
                    self.system.generations.len()
                )
            };
            let row1 = Rect {
                x: nav_card.x,
                y: nav_card.y,
                width: nav_card.width,
                height: 67.0,
            };
            if paint_nav_row(
                f,
                ID_ROW_GENS,
                row1,
                "System generations",
                &gens_sub,
                SystemIcon::History,
                p,
            ) {
                self.navigate(UpdaterPage::Generations, now);
            }
            f.paint_line(
                [nav_card.x + 56.0, nav_card.y + 67.0],
                [nav_card.x + nav_card.width - 16.0, nav_card.y + 67.0],
                1.0,
                p.divider,
            );
            let prefs_sub = format!(
                "{} · {}",
                self.prefs.channel.label(),
                if self.prefs.wifi_only { "Wi-Fi only" } else { "Any network" }
            );
            let row2 = Rect {
                x: nav_card.x,
                y: nav_card.y + 67.0,
                width: nav_card.width,
                height: 67.0,
            };
            if paint_nav_row(
                f,
                ID_ROW_PREFS,
                row2,
                "Update preferences",
                &prefs_sub,
                SystemIcon::Tune,
                p,
            ) {
                self.navigate(UpdaterPage::Preferences, now);
            }
        });

        action
    }

    fn paint_hero_card(
        &mut self,
        f: &mut Frame<'_>,
        hero: Rect,
        p: &Palette,
        now: f64,
    ) -> UpdaterAction {
        let cx = hero.x + hero.width * 0.5;
        let badge_sz = 64.0;
        let badge = Rect {
            x: cx - badge_sz * 0.5,
            y: hero.y + 20.0,
            width: badge_sz,
            height: badge_sz,
        };

        let (badge_bg, badge_fg, icon, headline, subline) = match &self.phase {
            UpdatePhase::Idle => (
                p.primary_container,
                p.primary,
                SystemIcon::System,
                "Ready to check for updates".to_string(),
                format!("Channel: {} · Signed Nix deltas", self.prefs.channel.slug()),
            ),
            UpdatePhase::Checking => (
                p.primary_container,
                p.primary,
                SystemIcon::System,
                "Checking for update…".to_string(),
                format!("Querying {}/channels/{}.json", self.prefs.cache_url, self.prefs.channel.slug()),
            ),
            UpdatePhase::UpToDate { checked_at, note } => (
                p.success_container,
                p.success,
                SystemIcon::CheckCircle,
                "Your system is up to date".to_string(),
                note.as_deref()
                    .map(|n| format!("{n} · Checked {checked_at}"))
                    .unwrap_or_else(|| format!("Last checked: {checked_at}")),
            ),
            UpdatePhase::UpdateAvailable {
                manifest,
                checked_at,
                ..
            } => (
                p.primary_container,
                p.primary,
                SystemIcon::System,
                format!("SpectreOS {} available", manifest.version),
                format!("Published {} · Checked {checked_at}", manifest.display_date()),
            ),
            UpdatePhase::Downloading {
                target_version,
                stage_label,
                ..
            } => (
                p.primary_container,
                p.primary,
                SystemIcon::System,
                format!("Updating to {target_version}"),
                stage_label.clone(),
            ),
            UpdatePhase::Applying {
                target_version,
                detail,
            } => (
                p.primary_container,
                p.primary,
                SystemIcon::System,
                format!("Activating {target_version}"),
                detail.clone(),
            ),
            UpdatePhase::RebootRequired { target_version, .. } => (
                p.success_container,
                p.success,
                SystemIcon::Restart,
                "Restart to finish update".to_string(),
                format!("{target_version} is verified and ready for next boot"),
            ),
            UpdatePhase::Failed { message, detail } => (
                p.error_container,
                p.error,
                SystemIcon::Info,
                message.clone(),
                detail
                    .clone()
                    .unwrap_or_else(|| "Check network connection and try again".into()),
            ),
        };

        f.paint_rect(badge, badge_sz * 0.5, badge_bg);
        if self.phase.is_busy() {
            let spin = ((now * 4.2) % std::f64::consts::TAU) as f32;
            f.paint_arc(badge.inset(4.0), spin, 2.2, 3.5, badge_fg);
        }
        f.paint_system_icon(badge.inset(16.0), icon, badge_fg);

        f.styled_text(
            Rect {
                x: hero.x + 16.0,
                y: hero.y + 96.0,
                width: hero.width - 32.0,
                height: 28.0,
            },
            &headline,
            p.on_surface,
            text_style(19.0, 600, 1),
        );
        f.styled_text(
            Rect {
                x: hero.x + 16.0,
                y: hero.y + 126.0,
                width: hero.width - 32.0,
                height: 22.0,
            },
            &subline,
            p.on_surface_variant,
            text_style(12.5, 400, 1),
        );

        // Middle contextual detail block
        match &self.phase {
            UpdatePhase::UpdateAvailable {
                manifest,
                delta_hint,
                ..
            } => {
                let info_box = Rect {
                    x: hero.x + 16.0,
                    y: hero.y + 158.0,
                    width: hero.width - 32.0,
                    height: 82.0,
                };
                f.paint_rect(info_box, 14.0, p.surface_high);
                f.styled_text(
                    Rect {
                        x: info_box.x + 14.0,
                        y: info_box.y + 10.0,
                        width: info_box.width - 28.0,
                        height: 20.0,
                    },
                    delta_hint,
                    p.on_surface,
                    text_style(13.0, 600, 0),
                );
                f.styled_text(
                    Rect {
                        x: info_box.x + 14.0,
                        y: info_box.y + 33.0,
                        width: info_box.width - 28.0,
                        height: 18.0,
                    },
                    &format!("Closure: {} · {}", manifest.short_hash(), manifest.arch),
                    p.on_surface_variant,
                    mono_style(11.5, 400, 0),
                );
                f.styled_text(
                    Rect {
                        x: info_box.x + 14.0,
                        y: info_box.y + 54.0,
                        width: info_box.width - 28.0,
                        height: 18.0,
                    },
                    "Atomic rollback preserved · Verified with cache.spectre.foo-1",
                    p.success,
                    text_style(11.5, 500, 0),
                );
            }
            UpdatePhase::Downloading {
                progress, detail, ..
            } => {
                let bar_bg = Rect {
                    x: hero.x + 24.0,
                    y: hero.y + 166.0,
                    width: hero.width - 48.0,
                    height: 8.0,
                };
                f.paint_rect(bar_bg, 4.0, p.surface_high);
                f.paint_rect(
                    Rect {
                        width: (bar_bg.width * progress.clamp(0.04, 1.0)).max(8.0),
                        ..bar_bg
                    },
                    4.0,
                    p.primary,
                );
                let pct = format!("{}% · {detail}", (progress * 100.0).round() as u32);
                f.styled_text(
                    Rect {
                        x: hero.x + 20.0,
                        y: hero.y + 182.0,
                        width: hero.width - 40.0,
                        height: 20.0,
                    },
                    &pct,
                    p.on_surface_variant,
                    mono_style(11.5, 400, 1),
                );
            }
            UpdatePhase::Applying { .. } => {
                let bar_bg = Rect {
                    x: hero.x + 24.0,
                    y: hero.y + 166.0,
                    width: hero.width - 48.0,
                    height: 8.0,
                };
                f.paint_rect(bar_bg, 4.0, p.surface_high);
                let pulse = ((now * 0.9) % 1.0) as f32;
                let seg_w = bar_bg.width * 0.35;
                let seg_x = bar_bg.x + (bar_bg.width - seg_w) * pulse;
                f.paint_rect(
                    Rect {
                        x: seg_x,
                        width: seg_w,
                        ..bar_bg
                    },
                    4.0,
                    p.primary,
                );
                f.styled_text(
                    Rect {
                        x: hero.x + 20.0,
                        y: hero.y + 182.0,
                        width: hero.width - 40.0,
                        height: 20.0,
                    },
                    "Do not power off while switching NixOS profile",
                    p.warning,
                    text_style(12.0, 500, 1),
                );
            }
            UpdatePhase::RebootRequired { toplevel, .. } => {
                let short = crate::model::extract_store_hash(toplevel)
                    .map(|h| &h[..10])
                    .unwrap_or("ready");
                f.styled_text(
                    Rect {
                        x: hero.x + 20.0,
                        y: hero.y + 162.0,
                        width: hero.width - 40.0,
                        height: 20.0,
                    },
                    &format!("Next boot profile: {short}"),
                    p.on_surface_variant,
                    mono_style(12.0, 400, 1),
                );
            }
            _ => {}
        }

        // Primary CTA pill
        let btn_h = 46.0;
        let btn_y = hero.y + hero.height - btn_h - 18.0;
        let btn_rect = Rect {
            x: hero.x + 20.0,
            y: btn_y,
            width: hero.width - 40.0,
            height: btn_h,
        };

        self.paint_update_actions(f, btn_rect, p, now)
    }

    fn paint_update_actions(
        &mut self,
        f: &mut Frame<'_>,
        btn_rect: Rect,
        p: &Palette,
        now: f64,
    ) -> UpdaterAction {
        let phase_snapshot = self.phase.clone();
        match phase_snapshot {
            UpdatePhase::Idle | UpdatePhase::UpToDate { .. } => {
                if paint_pill_button(f, ID_PRIMARY_CTA, btn_rect, "Check for update", true, true, p) {
                    return self.trigger_check(now);
                }
            }
            UpdatePhase::Checking => {
                let _ = paint_pill_button(f, ID_PRIMARY_CTA, btn_rect, "Checking…", false, false, p);
            }
            UpdatePhase::UpdateAvailable { manifest, .. } => {
                if self.page == UpdaterPage::Apps {
                    return if paint_pill_button(f, ID_PRIMARY_CTA, btn_rect, "Update system", true, true, p) {
                        self.begin_install(manifest)
                    } else {
                        UpdaterAction::None
                    };
                }
                let half_w = (btn_rect.width - 10.0) * 0.5;
                let left_btn = Rect {
                    width: half_w * 0.72,
                    ..btn_rect
                };
                let right_btn = Rect {
                    x: left_btn.x + left_btn.width + 10.0,
                    width: btn_rect.width - left_btn.width - 10.0,
                    ..btn_rect
                };
                if paint_pill_button(f, ID_SECONDARY_CTA, left_btn, "Recheck", false, true, p) {
                    return self.trigger_check(now);
                }
                if paint_pill_button(
                    f,
                    ID_PRIMARY_CTA,
                    right_btn,
                    "Download & install",
                    true,
                    true,
                    p,
                ) {
                    return self.begin_install(manifest);
                }
            }
            UpdatePhase::Downloading { .. } => {
                if paint_pill_button(f, ID_PRIMARY_CTA, btn_rect, "Cancel", false, true, p) {
                    self.active_install_id = None;
                    self.phase = UpdatePhase::Idle;
                    #[cfg(target_arch = "wasm32")]
                    self.wasm_demo.cancel();
                    self.show_toast("Download cancelled", now);
                    return UpdaterAction::CancelTransfer;
                }
            }
            UpdatePhase::Applying { .. } => {
                let _ = paint_pill_button(
                    f,
                    ID_PRIMARY_CTA,
                    btn_rect,
                    "Activating profile…",
                    false,
                    false,
                    p,
                );
            }
            UpdatePhase::RebootRequired { .. } => {
                if paint_pill_button(f, ID_PRIMARY_CTA, btn_rect, "Restart now", true, true, p) {
                    self.show_toast("Restarting SpectreOS…", now);
                    return UpdaterAction::RebootNow;
                }
            }
            UpdatePhase::Failed { .. } => {
                if paint_pill_button(f, ID_PRIMARY_CTA, btn_rect, "Try again", true, true, p) {
                    return self.trigger_check(now);
                }
            }
        }

        UpdaterAction::None
    }

    fn paint_apps_page(
        &mut self,
        f: &mut Frame<'_>,
        area: Rect,
        p: &Palette,
        now: f64,
    ) -> UpdaterAction {
        let row_height = 54.0;
        let list_height = row_height * self.system.apps.len().max(1) as f32;
        let max_scroll = (14.0 + 146.0 + 14.0 + list_height + 14.0 - area.height).max(0.0);
        self.apps_scroll = self.apps_scroll.clamp(0.0, max_scroll);
        f.scroll_viewport(ID_SCROLL_APPS, area, &mut self.apps_scroll, max_scroll);
        let mut action = UpdaterAction::None;

        f.within(area, |f| {
            let card = Rect {
                x: area.x + 16.0,
                y: area.y + 14.0 - self.apps_scroll,
                width: (area.width - 32.0).max(1.0),
                height: 146.0,
            };
            f.paint_rect(card, 20.0, p.surface);
            let (title, subtitle) = match &self.phase {
                UpdatePhase::UpdateAvailable { manifest, .. } => (
                    format!("SpectreOS {} available", manifest.version),
                    "Bundled apps update with SpectreOS",
                ),
                UpdatePhase::Downloading { stage_label, .. } => {
                    ("Downloading system update".into(), stage_label.as_str())
                }
                UpdatePhase::Applying { detail, .. } => {
                    ("Preparing the next boot".into(), detail.as_str())
                }
                UpdatePhase::RebootRequired { .. } => (
                    "Restart to finish updating".into(),
                    "Installed versions change after restart",
                ),
                UpdatePhase::Failed { message, .. } => {
                    (message.clone(), "Check for the update again")
                }
                UpdatePhase::Checking => (
                    "Checking for updates".into(),
                    "Bundled apps update with SpectreOS",
                ),
                UpdatePhase::UpToDate { .. } => (
                    "System is up to date".into(),
                    "Bundled apps update with SpectreOS",
                ),
                UpdatePhase::Idle => ("App updates".into(), "Bundled apps update with SpectreOS"),
            };
            paint_section_title(f, card, &title, SystemIcon::AppsGrid, p);
            f.styled_text(
                Rect {
                    x: card.x + 16.0,
                    y: card.y + 48.0,
                    width: card.width - 32.0,
                    height: 22.0,
                },
                subtitle,
                p.on_surface_variant,
                text_style(13.0, 400, 0),
            );
            action = self.paint_update_actions(
                f,
                Rect {
                    x: card.x + 16.0,
                    y: card.y + 84.0,
                    width: card.width - 32.0,
                    height: 44.0,
                },
                p,
                now,
            );

            let list = Rect {
                y: card.y + card.height + 14.0,
                height: list_height,
                ..card
            };
            f.paint_rect(list, 20.0, p.surface);
            if self.system.apps.is_empty() {
                let message = if self.system.loaded {
                    "App versions unavailable on this system"
                } else {
                    "Loading installed app versions…"
                };
                f.styled_text(
                    list,
                    message,
                    p.on_surface_variant,
                    text_style(13.0, 500, 1),
                );
            }
            for (index, app) in self.system.apps.iter().enumerate() {
                let y = list.y + index as f32 * row_height;
                let version_width = (list.width * 0.36).min(130.0);
                if index > 0 {
                    f.paint_line(
                        [list.x + 16.0, y],
                        [list.x + list.width - 16.0, y],
                        1.0,
                        p.divider,
                    );
                }
                f.styled_text(
                    Rect {
                        x: list.x + 16.0,
                        y,
                        width: list.width - version_width - 42.0,
                        height: row_height,
                    },
                    app.name,
                    p.on_surface,
                    text_style(15.0, 550, 0),
                );
                f.styled_text(
                    Rect {
                        x: list.x + list.width - version_width - 16.0,
                        y,
                        width: version_width,
                        height: row_height,
                    },
                    &app.version,
                    p.on_surface_variant,
                    mono_style(13.0, 500, 2),
                );
            }
        });
        action
    }

    fn paint_generations_page(
        &mut self,
        f: &mut Frame<'_>,
        area: Rect,
        p: &Palette,
        now: f64,
    ) -> UpdaterAction {
        let pad = 16.0;
        let card_w = (area.width - pad * 2.0).max(180.0);
        let row_h = 84.0;
        let gens_count = self.system.generations.len();
        let list_h = if gens_count == 0 {
            110.0
        } else {
            gens_count as f32 * (row_h + 10.0)
        };
        let total_h = 16.0 + 76.0 + list_h + 68.0 + 28.0;
        let max_scroll = (total_h - area.height).max(0.0);
        self.gens_scroll = self.gens_scroll.clamp(0.0, max_scroll);
        f.scroll_viewport(ID_SCROLL_GENS, area, &mut self.gens_scroll, max_scroll);

        let mut action = UpdaterAction::None;
        let scroll = self.gens_scroll;
        let gens_snapshot = self.system.generations.clone();
        let busy = self.is_busy();

        f.within(area, |f| {
            let mut y = area.y + 14.0 - scroll;

            // Header summary banner
            let banner = Rect {
                x: area.x + pad,
                y,
                width: card_w,
                height: 64.0,
            };
            f.paint_rect(banner, 18.0, p.primary_container.opacity(0.65));
            f.styled_text(
                Rect {
                    x: banner.x + 16.0,
                    y: banner.y + 10.0,
                    width: banner.width - 32.0,
                    height: 20.0,
                },
                "Atomic NixOS rollback",
                p.on_primary_container,
                text_style(14.5, 600, 0),
            );
            f.styled_text(
                Rect {
                    x: banner.x + 16.0,
                    y: banner.y + 33.0,
                    width: banner.width - 32.0,
                    height: 20.0,
                },
                "Switch to any previous generation without losing personal data",
                p.on_primary_container.opacity(0.85),
                text_style(12.0, 400, 0),
            );
            y += 76.0;

            if !self.system.loaded {
                let empty = Rect {
                    x: area.x + pad,
                    y,
                    width: card_w,
                    height: 92.0,
                };
                f.paint_rect(empty, 18.0, p.surface);
                f.styled_text(
                    empty,
                    "Loading system generations…",
                    p.on_surface_variant,
                    text_style(14.0, 500, 1),
                );
                y += 106.0;
            } else if gens_snapshot.is_empty() {
                let empty = Rect {
                    x: area.x + pad,
                    y,
                    width: card_w,
                    height: 96.0,
                };
                f.paint_rect(empty, 18.0, p.surface);
                f.styled_text(
                    empty.inset(14.0),
                    "No NixOS profile generations found under /nix/var/nix/profiles",
                    p.on_surface_variant,
                    text_style(13.5, 500, 1),
                );
                y += 110.0;
            } else {
                for (idx, g) in gens_snapshot.iter().enumerate() {
                    let card = Rect {
                        x: area.x + pad,
                        y,
                        width: card_w,
                        height: row_h,
                    };
                    f.paint_rect(card, 18.0, p.surface);

                    let pending = match &self.phase {
                        UpdatePhase::RebootRequired { toplevel, .. } if !toplevel.is_empty() => {
                            *toplevel == g.store_path
                        }
                        _ => g.next_boot,
                    };
                    let badge_text = if g.current {
                        format!("#{} · Current", g.number)
                    } else if pending {
                        format!("#{} · Next boot", g.number)
                    } else {
                        format!("#{} · {}", g.number, g.date_label)
                    };
                    f.styled_text(
                        Rect {
                            x: card.x + 16.0,
                            y: card.y + 12.0,
                            width: card.width - 132.0,
                            height: 22.0,
                        },
                        &badge_text,
                        if g.current { p.success } else { p.on_surface },
                        text_style(15.0, 600, 0),
                    );
                    f.styled_text(
                        Rect {
                            x: card.x + 16.0,
                            y: card.y + 36.0,
                            width: card.width - 132.0,
                            height: 18.0,
                        },
                        &g.label,
                        p.on_surface_variant,
                        text_style(12.5, 400, 0),
                    );
                    let hash = crate::model::extract_store_hash(&g.store_path)
                        .map(|h| &h[..10])
                        .unwrap_or("—");
                    f.styled_text(
                        Rect {
                            x: card.x + 16.0,
                            y: card.y + 56.0,
                            width: card.width - 132.0,
                            height: 16.0,
                        },
                        &format!("{} · {hash}", g.date_label),
                        p.on_surface_variant.opacity(0.8),
                        mono_style(11.0, 400, 0),
                    );

                    if !g.current && !pending {
                        let confirming = self.pending_rollback_confirm == Some(g.number);
                        let btn_label = if confirming { "Confirm" } else { "Roll back" };
                        let btn = Rect {
                            x: card.x + card.width - 108.0,
                            y: card.y + (card.height - 36.0) * 0.5,
                            width: 94.0,
                            height: 36.0,
                        };
                        if paint_pill_button(
                            f,
                            ID_GEN_BASE + idx as u64,
                            btn,
                            btn_label,
                            confirming,
                            !busy,
                            p,
                        ) {
                            if confirming {
                                let req_id = self.alloc_request_id();
                                self.active_gen_op_id = Some(req_id);
                                self.pending_rollback_confirm = None;
                                #[cfg(target_arch = "wasm32")]
                                self.wasm_demo.start_rollback(req_id, g.number, now);
                                action = UpdaterAction::RollbackGeneration {
                                    request_id: req_id,
                                    generation: g.number,
                                };
                            } else {
                                self.pending_rollback_confirm = Some(g.number);
                                self.show_toast(
                                    format!("Tap Confirm to roll back to generation #{}", g.number),
                                    now,
                                );
                            }
                        }
                    }
                    y += row_h + 10.0;
                }
            }

            // Garbage-collect old generations button
            let gc_btn = Rect {
                x: area.x + pad,
                y: y + 8.0,
                width: card_w,
                height: 46.0,
            };
            let gc_label = format!("Clean old generations ({})", self.prefs.keep_generations.label());
            if paint_pill_button(f, ID_GC_BUTTON, gc_btn, &gc_label, false, !busy, p) {
                let req_id = self.alloc_request_id();
                self.active_gen_op_id = Some(req_id);
                let keep = self.prefs.keep_generations.keep_count();
                #[cfg(target_arch = "wasm32")]
                self.wasm_demo.start_gc(req_id, keep, now);
                action = UpdaterAction::CleanOldGenerations {
                    request_id: req_id,
                    keep,
                };
            }
        });

        action
    }

    fn paint_preferences_page(
        &mut self,
        f: &mut Frame<'_>,
        area: Rect,
        p: &Palette,
        now: f64,
    ) -> UpdaterAction {
        let pad = 16.0;
        let card_w = (area.width - pad * 2.0).max(180.0);
        let chan_card_h = 46.0 + ChannelId::ALL.len() as f32 * 64.0;
        let total_h = 14.0 + chan_card_h + 14.0 + 186.0 + 14.0 + 142.0 + 14.0 + 110.0 + 28.0;
        let max_scroll = (total_h - area.height).max(0.0);
        self.prefs_scroll = self.prefs_scroll.clamp(0.0, max_scroll);
        f.scroll_viewport(ID_SCROLL_PREFS, area, &mut self.prefs_scroll, max_scroll);

        let mut changed = false;
        let mut channel_changed = false;
        let scroll = self.prefs_scroll;

        f.within(area, |f| {
            let mut y = area.y + 14.0 - scroll;

            // 1. Release channel selector
            let chan_card = Rect {
                x: area.x + pad,
                y,
                width: card_w,
                height: chan_card_h,
            };
            f.paint_rect(chan_card, 20.0, p.surface);
            paint_section_title(f, chan_card, "Release channel", SystemIcon::Devices, p);

            for (i, ch) in ChannelId::ALL.iter().copied().enumerate() {
                let row = Rect {
                    x: chan_card.x,
                    y: chan_card.y + 42.0 + i as f32 * 64.0,
                    width: chan_card.width,
                    height: 64.0,
                };
                if i > 0 {
                    f.paint_line(
                        [row.x + 52.0, row.y],
                        [row.x + row.width - 16.0, row.y],
                        1.0,
                        p.divider,
                    );
                }
                let selected = self.prefs.channel == ch;
                if paint_radio_row(
                    f,
                    ID_CHAN_BASE + i as u64,
                    row,
                    ch.label(),
                    ch.summary(),
                    selected,
                    p,
                ) && !selected
                {
                    self.prefs.channel = ch;
                    changed = true;
                    channel_changed = true;
                }
            }
            y += chan_card_h + 14.0;

            // 2. Download & schedule switches
            let sw_card = Rect {
                x: area.x + pad,
                y,
                width: card_w,
                height: 186.0,
            };
            f.paint_rect(sw_card, 20.0, p.surface);
            paint_section_title(f, sw_card, "Download behavior", SystemIcon::Wifi, p);

            let sw1 = Rect {
                x: sw_card.x,
                y: sw_card.y + 44.0,
                width: sw_card.width,
                height: 68.0,
            };
            if paint_switch_row(
                f,
                ID_PREF_WIFI,
                sw1,
                "Check on Wi-Fi only",
                "Avoid cellular data when checking cache.spectre.foo",
                &mut self.prefs.wifi_only,
                p,
            ) {
                changed = true;
            }
            f.paint_line(
                [sw_card.x + 16.0, sw_card.y + 112.0],
                [sw_card.x + sw_card.width - 16.0, sw_card.y + 112.0],
                1.0,
                p.divider,
            );
            let sw2 = Rect {
                x: sw_card.x,
                y: sw_card.y + 114.0,
                width: sw_card.width,
                height: 68.0,
            };
            if paint_switch_row(
                f,
                ID_PREF_AUTO,
                sw2,
                "Check on startup",
                "Query active channel automatically when opening Updater",
                &mut self.prefs.auto_check,
                p,
            ) {
                changed = true;
            }
            y += 186.0 + 14.0;

            // 3. Generation retention segmented pills
            let keep_card = Rect {
                x: area.x + pad,
                y,
                width: card_w,
                height: 132.0,
            };
            f.paint_rect(keep_card, 20.0, p.surface);
            paint_section_title(f, keep_card, "Generation retention", SystemIcon::Storage, p);
            f.styled_text(
                Rect {
                    x: keep_card.x + 16.0,
                    y: keep_card.y + 44.0,
                    width: keep_card.width - 32.0,
                    height: 18.0,
                },
                "How many rollback generations to keep during cleanup",
                p.on_surface_variant,
                text_style(12.5, 400, 0),
            );
            let pill_gap = 8.0;
            let pill_w = (keep_card.width - 32.0 - pill_gap * 2.0) / 3.0;
            for (i, opt) in KeepGenerations::ALL.iter().copied().enumerate() {
                let pr = Rect {
                    x: keep_card.x + 16.0 + i as f32 * (pill_w + pill_gap),
                    y: keep_card.y + 74.0,
                    width: pill_w,
                    height: 40.0,
                };
                let active = self.prefs.keep_generations == opt;
                if paint_pill_button(f, ID_KEEP_BASE + i as u64, pr, opt.label(), active, true, p)
                    && !active
                {
                    self.prefs.keep_generations = opt;
                    changed = true;
                }
            }
            y += 132.0 + 14.0;

            // 4. Trusted public key info card
            let key_card = Rect {
                x: area.x + pad,
                y,
                width: card_w,
                height: 108.0,
            };
            f.paint_rect(key_card, 20.0, p.surface);
            paint_section_title(f, key_card, "Signature verification", SystemIcon::Security, p);
            f.styled_text(
                Rect {
                    x: key_card.x + 16.0,
                    y: key_card.y + 44.0,
                    width: key_card.width - 32.0,
                    height: 18.0,
                },
                "All downloads strictly require Ed25519 verification:",
                p.on_surface_variant,
                text_style(12.0, 400, 0),
            );
            f.styled_text(
                Rect {
                    x: key_card.x + 16.0,
                    y: key_card.y + 68.0,
                    width: key_card.width - 32.0,
                    height: 22.0,
                },
                TRUSTED_PUBLIC_KEY,
                p.primary,
                mono_style(10.5, 500, 0),
            );
        });

        if channel_changed {
            // Invalidate any in-flight check from the old channel and reset phase cleanly.
            self.active_check_id = None;
            if !matches!(self.phase, UpdatePhase::Downloading { .. } | UpdatePhase::Applying { .. }) {
                self.phase = UpdatePhase::Idle;
            }
            self.show_toast(format!("Switched channel to {}", self.prefs.channel.slug()), now);
        }
        if changed {
            UpdaterAction::SavePrefs(self.prefs.clone())
        } else {
            UpdaterAction::None
        }
    }
}

fn paint_section_title(
    f: &mut Frame<'_>,
    card: Rect,
    title: &str,
    icon: SystemIcon,
    p: &Palette,
) {
    f.paint_system_icon(
        Rect {
            x: card.x + 16.0,
            y: card.y + 13.0,
            width: 18.0,
            height: 18.0,
        },
        icon,
        p.primary,
    );
    f.styled_text(
        Rect {
            x: card.x + 42.0,
            y: card.y + 10.0,
            width: (card.width - 58.0).max(40.0),
            height: 24.0,
        },
        title,
        p.primary,
        text_style(13.0, 600, 0),
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_kv_row(
    f: &mut Frame<'_>,
    x: f32,
    y: f32,
    width: f32,
    key: &str,
    value: &str,
    p: &Palette,
    mono: bool,
) {
    let key_w = 96.0_f32.min(width * 0.35);
    f.styled_text(
        Rect {
            x,
            y,
            width: key_w,
            height: 20.0,
        },
        key,
        p.on_surface_variant,
        text_style(12.5, 500, 0),
    );
    let val_style = if mono {
        mono_style(12.0, 500, 2)
    } else {
        text_style(12.5, 500, 2)
    };
    f.styled_text(
        Rect {
            x: x + key_w + 8.0,
            y,
            width: (width - key_w - 8.0).max(40.0),
            height: 20.0,
        },
        value,
        p.on_surface,
        val_style,
    );
}

fn paint_nav_row(
    f: &mut Frame<'_>,
    id: u64,
    rect: Rect,
    title: &str,
    subtitle: &str,
    icon: SystemIcon,
    p: &Palette,
) -> bool {
    let r = f.target(id, rect, title, true, Role::Button);
    f.state_layer(r, 14.0, p.on_surface);
    f.paint_system_icon(
        Rect {
            x: rect.x + 16.0,
            y: rect.y + (rect.height - 22.0) * 0.5,
            width: 22.0,
            height: 22.0,
        },
        icon,
        p.primary,
    );
    let text_w = (rect.width - 96.0).max(40.0);
    f.styled_text(
        Rect {
            x: rect.x + 52.0,
            y: rect.y + 13.0,
            width: text_w,
            height: 22.0,
        },
        title,
        p.on_surface,
        text_style(15.0, 500, 0),
    );
    f.styled_text(
        Rect {
            x: rect.x + 52.0,
            y: rect.y + 37.0,
            width: text_w,
            height: 18.0,
        },
        subtitle,
        p.on_surface_variant,
        text_style(12.0, 400, 0),
    );
    f.paint_system_icon(
        Rect {
            x: rect.x + rect.width - 34.0,
            y: rect.y + (rect.height - 20.0) * 0.5,
            width: 20.0,
            height: 20.0,
        },
        SystemIcon::ChevronRight,
        p.on_surface_variant,
    );
    r.clicked
}

fn paint_pill_button(
    f: &mut Frame<'_>,
    id: u64,
    rect: Rect,
    label: &str,
    primary: bool,
    enabled: bool,
    p: &Palette,
) -> bool {
    let r = f.target(id, rect, label, enabled, Role::Button);
    let (bg, fg) = if !enabled {
        (p.surface_high, p.on_surface_variant.opacity(0.6))
    } else if primary {
        (p.primary, p.on_primary)
    } else {
        (p.primary_container, p.on_primary_container)
    };
    let radius = rect.height * 0.5;
    f.paint_rect(rect, radius, bg);
    if enabled {
        f.state_layer(r, radius, fg);
    }
    f.styled_text(rect, label, fg, text_style(13.5, 600, 1));
    r.clicked && enabled
}

fn paint_radio_row(
    f: &mut Frame<'_>,
    id: u64,
    rect: Rect,
    title: &str,
    subtitle: &str,
    selected: bool,
    p: &Palette,
) -> bool {
    let r = f.target(id, rect, title, true, Role::Radio);
    f.state_layer(r, 12.0, p.on_surface);

    let outer = Rect {
        x: rect.x + 16.0,
        y: rect.y + (rect.height - 20.0) * 0.5,
        width: 20.0,
        height: 20.0,
    };
    f.paint_rect(
        outer,
        10.0,
        if selected { p.primary } else { p.outline },
    );
    f.paint_rect(outer.inset(2.0), 8.0, p.surface);
    if selected {
        f.paint_rect(outer.inset(5.0), 5.0, p.primary);
    }

    let text_w = (rect.width - 66.0).max(40.0);
    f.styled_text(
        Rect {
            x: rect.x + 50.0,
            y: rect.y + 12.0,
            width: text_w,
            height: 22.0,
        },
        title,
        p.on_surface,
        text_style(14.5, 500, 0),
    );
    f.styled_text(
        Rect {
            x: rect.x + 50.0,
            y: rect.y + 35.0,
            width: text_w,
            height: 18.0,
        },
        subtitle,
        p.on_surface_variant,
        text_style(12.0, 400, 0),
    );
    r.clicked
}

fn paint_switch_row(
    f: &mut Frame<'_>,
    id: u64,
    rect: Rect,
    title: &str,
    subtitle: &str,
    on: &mut bool,
    p: &Palette,
) -> bool {
    let r = f.target(id, rect, title, true, Role::Switch);
    f.state_layer(r, 12.0, p.on_surface);
    let mut changed = false;
    if r.clicked {
        *on = !*on;
        changed = true;
    }

    let text_w = (rect.width - 88.0).max(40.0);
    f.styled_text(
        Rect {
            x: rect.x + 16.0,
            y: rect.y + 12.0,
            width: text_w,
            height: 22.0,
        },
        title,
        p.on_surface,
        text_style(14.5, 500, 0),
    );
    f.styled_text(
        Rect {
            x: rect.x + 16.0,
            y: rect.y + 36.0,
            width: text_w,
            height: 18.0,
        },
        subtitle,
        p.on_surface_variant,
        text_style(11.5, 400, 0),
    );

    let pill = Rect {
        x: rect.x + rect.width - 66.0,
        y: rect.y + (rect.height - 28.0) * 0.5,
        width: 50.0,
        height: 28.0,
    };
    let track = if *on { p.primary } else { p.outline };
    f.paint_rect(pill, 14.0, track);
    let thumb_sz = if *on { 22.0 } else { 18.0 };
    let thumb_x = if *on {
        pill.x + pill.width - thumb_sz - 3.0
    } else {
        pill.x + 5.0
    };
    let thumb_col = if *on {
        p.primary_container
    } else {
        Color(235, 238, 246, 255)
    };
    f.paint_rect(
        Rect {
            x: thumb_x,
            y: pill.y + (pill.height - thumb_sz) * 0.5,
            width: thumb_sz,
            height: thumb_sz,
        },
        thumb_sz * 0.5,
        thumb_col,
    );
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ChannelManifest, DEFAULT_CACHE_URL};
    use bhoo::{Input, Ui};

    #[test]
    fn renders_first_frame_immediately_without_blocking() {
        let mut ui = Ui::default();
        let mut app = UpdaterApp::default();
        let bounds = Rect {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 832.0,
        };
        let mut cmds = Vec::new();
        ui.frame_into(Input::default(), bounds, 0.0, &mut cmds, |f| {
            let _ = app.show(f, bounds, true);
        });
        assert!(!cmds.is_empty(), "expected draw commands on first frame");
        assert!(
            ui.semantics().iter().any(|n| n.label.as_ref() == "Check for update"),
            "expected primary Check for update target"
        );
    }

    #[test]
    fn discards_stale_check_results_after_channel_switch() {
        let mut app = UpdaterApp::default();
        let act = app.trigger_check(1.0);
        let old_id = match act {
            UpdaterAction::CheckForUpdates { request_id, .. } => request_id,
            other => panic!("expected CheckForUpdates, got {other:?}"),
        };
        // User starts a newer check (or switches channels).
        let _ = app.trigger_check(2.0);
        assert_eq!(app.phase.slug(), "checking");

        // Late reply for `old_id` must be ignored!
        let _ = app.apply_event(
            WorkerEvent::CheckFinished {
                request_id: old_id,
                outcome: CheckOutcome::Failed {
                    message: "stale failure".into(),
                    detail: None,
                },
            },
            2.5,
        );
        assert_eq!(app.phase.slug(), "checking");
    }

    #[test]
    fn reopened_staged_update_restores_restart_without_new_notification() {
        let mut app = UpdaterApp::default();
        let UpdaterAction::CheckForUpdates { request_id, .. } = app.trigger_check(1.0) else {
            unreachable!()
        };
        let action = app.apply_event(
            WorkerEvent::CheckFinished {
                request_id,
                outcome: CheckOutcome::AlreadyStaged {
                    version: "1.2.3".into(),
                    toplevel: "/nix/store/00000000000000000000000000000001-nixos-system-f1".into(),
                },
            },
            2.0,
        );
        assert!(matches!(action, UpdaterAction::None));
        assert_eq!(app.phase.slug(), "reboot_required");
    }

    #[test]
    fn transitions_through_update_available_and_reboot_required() {
        let mut app = UpdaterApp::default();
        let req_id = match app.trigger_check(0.0) {
            UpdaterAction::CheckForUpdates { request_id, .. } => request_id,
            _ => unreachable!(),
        };
        let manifest = ChannelManifest {
            channel: "p4a-stable".into(),
            app: "spectre-p4a".into(),
            version: "0.2.3".into(),
            arch: "aarch64-linux".into(),
            toplevel: "/nix/store/00000000000000000000000000000009-nixos-system-spectre-p4a".into(),
            root_store_hash: "00000000000000000000000000000009".into(),
            cache_url: DEFAULT_CACHE_URL.into(),
            updated_at: 100,
            updated_at_iso: "2026-11-25T21:00:00Z".into(),
        };
        let notif = app.apply_event(
            WorkerEvent::CheckFinished {
                request_id: req_id,
                outcome: CheckOutcome::UpdateAvailable {
                    manifest: manifest.clone(),
                    checked_at: "now".into(),
                    delta_hint: "12 MB delta".into(),
                },
            },
            1.0,
        );
        assert!(matches!(notif, UpdaterAction::Notify { .. }));
        assert_eq!(app.phase.slug(), "update_available");

        // Simulate install start and finish
        let install_id = app.alloc_request_id();
        app.active_install_id = Some(install_id);
        let done_act = app.apply_event(
            WorkerEvent::InstallFinished {
                request_id: install_id,
                result: Ok((manifest.version, manifest.toplevel)),
            },
            2.0,
        );
        assert!(matches!(done_act, UpdaterAction::Notify { .. }));
        assert_eq!(app.phase.slug(), "reboot_required");
    }
}
