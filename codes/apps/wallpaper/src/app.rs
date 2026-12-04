//! Android 13 `WallpaperPicker2` + `ThemePicker` + `LivePicker` UI and motion engine.

use crate::catalog::{
    ON_DEVICE_WALLPAPERS, SOLID_COLOR_INDICES, builtin_live_wallpapers, paint_preset_wallpaper,
    solid_color_for_preset, wallpaper_colors_for_live, wallpaper_colors_for_preset, wallpaper_item,
};
use crate::live_art::{LiveArtState, paint_live_wallpaper};
use crate::model::{
    AOSP_PICKER_STYLES, ActiveTargetSnapshot, CategoryId, ColorTab, CropSpec, DestinationChoice,
    FONT_STYLES, GRIDS, ICON_SHAPES, ICON_STYLES, LiveWallpaperEntry, SHORTCUTS, StyleKind,
    StylePrefs, WallpaperAction, WallpaperPage, WallpaperSource, WorkerEvent, customize_font,
    monet_style_label, shortcut_system_icon,
};
use bhoo::crop::CropViewportState;
use bhoo::monet::{BASIC_COLOR_SEEDS, GOOGLE_BLUE, MonetScheme, MonetStyle};
use bhoo::timing::Easing;
use bhoo::{
    Color, Frame, ImageFit, MaterialIcon, MotionPreference, OverlayKind, OverlayState, Rect, Role,
    SystemIcon, TextStyle, Theme, container_transform_rect,
};
use spectre_files::{Action as FilesAction, Appearance as FilesAppearance, Browser, Filter, PickerRequest};

const ID_HUB: u64 = 0x5741_4C4C_0010_0000;
const ID_CATS: u64 = 0x5741_4C4C_0020_0000;
const ID_GRID: u64 = 0x5741_4C4C_0030_0000;
const ID_PREVIEW: u64 = 0x5741_4C4C_0050_0000;
const ID_APPGRID: u64 = 0x5741_4C4C_0060_0000;
const ID_SHORTCUTS: u64 = 0x5741_4C4C_0070_0000;
const ID_STYLE: u64 = 0x5741_4C4C_0080_0000;
const ID_OUTGOING_SALT: u64 = 1 << 44;

const ROUTE_PUSH_DURATION: f64 = 0.30;
const ROUTE_POP_DURATION: f64 = 0.22;
const CONTAINER_OPEN_DURATION: f64 = 0.30;
const CONTAINER_CLOSE_DURATION: f64 = 0.24;
const THEME_MORPH_DURATION: f64 = 0.22;
const CHROME_FADE_DURATION: f64 = 0.20;
const TAB_CROSSFADE_DURATION: f64 = 0.22;
const DIALOG_DURATION: f64 = 0.20;
const TOAST_DURATION: f64 = 2.60;

#[derive(Clone, Copy, Debug)]
struct PaletteChoice {
    seed: Color,
    style: MonetStyle,
    seed_slot: Option<usize>,
    basic_index: Option<usize>,
}

#[derive(Clone, Copy, Debug)]
enum RouteAnimKind {
    SharedAxisPush,
    SharedAxisPop,
    ContainerOpen { origin: Rect },
    ContainerClose { target: Rect },
}

#[derive(Clone, Copy, Debug)]
struct RouteAnim {
    from_page: WallpaperPage,
    kind: RouteAnimKind,
    start: f64,
    duration: f64,
}

#[derive(Clone, Debug)]
struct ToastState {
    message: String,
    start: f64,
    until: f64,
}

#[derive(Clone)]
struct PreviewSession {
    source: Option<WallpaperSource>,
    loading_path: Option<String>,
    loading_name: Option<String>,
    error: Option<String>,
    origin_rect: Rect,
    lock_tab: bool,
    lock_blend: f32,
    lock_blend_from: f32,
    lock_blend_start: f64,
    chrome_visible: bool,
    chrome_alpha: f32,
    chrome_from: f32,
    chrome_start: f64,
    crop: CropViewportState,
    parallax: bool,
    parallax_preview_x: f32,
    live_state: LiveArtState,
    live_dragging: bool,
    live_drag_origin: [f32; 2],
    live_drag_start_x: f32,
    live_moved: bool,
    info_sheet: OverlayState,
    show_apply_dialog: bool,
    dialog_open_t: f32,
    dialog_from: f32,
    dialog_start: f64,
    applying: bool,
    preferred_destination: Option<DestinationChoice>,
}

impl PreviewSession {
    fn new(
        source: Option<WallpaperSource>,
        origin_rect: Rect,
        lock_tab: bool,
        now: f64,
    ) -> Self {
        let mut info_sheet = OverlayState::default();
        info_sheet.kind = OverlayKind::BottomSheet;
        info_sheet.drag_to_dismiss = true;
        let lock_val = if lock_tab { 1.0 } else { 0.0 };
        Self {
            source,
            loading_path: None,
            loading_name: None,
            error: None,
            origin_rect,
            lock_tab,
            lock_blend: lock_val,
            lock_blend_from: lock_val,
            lock_blend_start: now,
            chrome_visible: true,
            chrome_alpha: 1.0,
            chrome_from: 1.0,
            chrome_start: now,
            crop: CropViewportState::new(),
            parallax: true,
            parallax_preview_x: 0.5,
            live_state: LiveArtState::default(),
            live_dragging: false,
            live_drag_origin: [0.0, 0.0],
            live_drag_start_x: 0.5,
            live_moved: false,
            info_sheet,
            show_apply_dialog: false,
            dialog_open_t: 0.0,
            dialog_from: 0.0,
            dialog_start: now,
            applying: false,
            preferred_destination: None,
        }
    }
}

/// Complete Android 13 Wallpaper & Style UI state machine.
pub struct WallpaperApp {
    pub page: WallpaperPage,
    back_stack: Vec<WallpaperPage>,
    route_anim: Option<RouteAnim>,

    pub prefs: StylePrefs,
    pub home_wallpaper: WallpaperSource,
    pub lock_wallpaper: WallpaperSource,
    pub home_seeds: Vec<Color>,
    pub lock_seeds: Vec<Color>,
    pub live_wallpapers: Vec<LiveWallpaperEntry>,
    pub device_dimensions: [u32; 2],

    // Palette picker UI state
    pub color_tab: ColorTab,
    color_pager: bhoo::CarouselState,

    // Live Theme::mix morph (220ms)
    theme_from: Theme,
    theme_target: Theme,
    theme_current: Theme,
    theme_anim_start: f64,
    theme_animating: bool,

    // Scroll offsets
    hub_scroll: f32,
    cats_scroll: f32,
    grid_scroll: f32,
    app_grid_strip_scroll: f32,
    shortcut_strip_scroll: f32,
    style_scroll: f32,

    // Shortcuts editor state (0 = left, 1 = right)
    shortcut_slot: usize,
    shortcut_pop_start: f64,

    // App grid animated icon reflow state
    grid_reflow_from: (usize, usize),
    grid_reflow_start: f64,

    // Embedded spectre-files image browser
    files_browser: Browser,
    files_initialized: bool,

    // Interactive preview session
    preview: Option<PreviewSession>,
    hub_live_state: LiveArtState,

    // Async tracking & notifications
    next_request_id: u64,
    active_load_request: Option<u64>,
    active_apply_request: Option<u64>,
    toast: Option<ToastState>,
    pub loaded_from_system: bool,
    pub local_demo_mode: bool,

    last_viewport: Rect,
}

impl Default for WallpaperApp {
    fn default() -> Self {
        Self::new()
    }
}

impl WallpaperApp {
    /// Construct the app immediately from in-memory defaults (zero blocking I/O on Frame 1).
    pub fn new() -> Self {
        let prefs = StylePrefs::default();
        let default_colors = wallpaper_colors_for_preset(0);
        let initial_seed = default_colors.seeds.first().copied().unwrap_or(GOOGLE_BLUE);
        let initial_theme = MonetScheme::new(initial_seed, prefs.dark_theme, prefs.color_style).to_theme();

        Self {
            page: WallpaperPage::Hub,
            back_stack: Vec::new(),
            route_anim: None,
            prefs,
            home_wallpaper: WallpaperSource::Preset(0),
            lock_wallpaper: WallpaperSource::Preset(0),
            home_seeds: default_colors.seeds.clone(),
            lock_seeds: default_colors.seeds,
            live_wallpapers: builtin_live_wallpapers(),
            device_dimensions: [1080, 2400],
            color_tab: ColorTab::WallpaperColors,
            color_pager: bhoo::CarouselState::default(),
            theme_from: initial_theme,
            theme_target: initial_theme,
            theme_current: initial_theme,
            theme_anim_start: 0.0,
            theme_animating: false,
            hub_scroll: 0.0,
            cats_scroll: 0.0,
            grid_scroll: 0.0,
            app_grid_strip_scroll: 0.0,
            shortcut_strip_scroll: 0.0,
            style_scroll: 0.0,
            shortcut_slot: 0,
            shortcut_pop_start: -10.0,
            grid_reflow_from: (5, 5),
            grid_reflow_start: -10.0,
            files_browser: Browser::default(),
            files_initialized: false,
            preview: None,
            hub_live_state: LiveArtState::default(),
            next_request_id: 1,
            active_load_request: None,
            active_apply_request: None,
            toast: None,
            loaded_from_system: false,
            local_demo_mode: cfg!(target_arch = "wasm32"),
            last_viewport: Rect {
                x: 0.0,
                y: 0.0,
                width: 400.0,
                height: 780.0,
            },
        }
    }

    /// Open directly in `Preview` for a CLI `--preview <path>` invocation, returning the
    /// `WallpaperAction::LoadPhoto` that the host should dispatch to the worker thread.
    pub fn open_cli_preview(
        &mut self,
        path: String,
        destination: Option<DestinationChoice>,
        now: f64,
    ) -> WallpaperAction {
        let req_id = self.alloc_request_id();
        self.active_load_request = Some(req_id);
        let name = std::path::Path::new(&path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&path)
            .to_string();
        let mut session = PreviewSession::new(None, self.last_viewport, false, now);
        session.loading_path = Some(path.clone());
        session.loading_name = Some(name);
        session.preferred_destination = destination;
        self.preview = Some(session);
        self.page = WallpaperPage::Preview;
        self.back_stack.clear();
        self.back_stack.push(WallpaperPage::Hub);
        self.route_anim = None;
        WallpaperAction::LoadPhoto {
            request_id: req_id,
            path,
        }
    }

    /// Whether an asynchronous worker task (photo decode or wallpaper apply) is currently in flight.
    pub fn is_busy(&self) -> bool {
        self.active_load_request.is_some()
            || self.active_apply_request.is_some()
            || self.preview.as_ref().is_some_and(|p| p.applying || p.loading_path.is_some())
    }

    /// Current live-morphed Material You theme.
    pub fn current_theme(&self) -> Theme {
        self.theme_current
    }

    /// Current active Monet seed color based on `prefs` and extracted wallpaper seeds.
    pub fn active_seed_color(&self) -> Color {
        if let Some([r, g, b]) = self.prefs.accent_rgb {
            return Color(r, g, b, 255);
        }
        if let Some(slot) = self.prefs.wallpaper_color_slot {
            if let Some(&c) = self.home_seeds.get(slot) {
                return c;
            }
        }
        let basic_idx = self.prefs.accent_idx.min(BASIC_COLOR_SEEDS.len() - 1);
        BASIC_COLOR_SEEDS[basic_idx].1
    }

    /// Current preview zoom level (`1.0` when not in `Preview`).
    pub fn preview_zoom(&self) -> f32 {
        self.preview.as_ref().map_or(1.0, |p| p.crop.zoom)
    }

    /// Whether Preview chrome (top & bottom bars) is currently visible.
    pub fn preview_chrome_visible(&self) -> bool {
        self.preview.as_ref().map_or(true, |p| p.chrome_visible)
    }

    /// Whether the Preview Info bottom sheet is currently open.
    pub fn preview_info_open(&self) -> bool {
        self.preview.as_ref().is_some_and(|p| p.info_sheet.open)
    }

    /// Whether the Set Wallpaper confirmation dialog is currently open.
    pub fn preview_apply_dialog_open(&self) -> bool {
        self.preview.as_ref().is_some_and(|p| p.show_apply_dialog)
    }

    /// Active toast text, if any.
    pub fn active_toast(&self) -> Option<&str> {
        self.toast.as_ref().map(|t| t.message.as_str())
    }

    /// Whether any route transition, theme morph, chrome fade, dialog, or live preview is animating.
    pub fn is_animating(&self, now: f64, reduced_motion: bool) -> bool {
        let reduced = self.is_reduced(reduced_motion);
        if self.route_anim.is_some() && !reduced {
            return true;
        }
        if self.theme_animating && !reduced {
            return true;
        }
        if let Some(ref p) = self.preview {
            let dur_chrome = self.scaled_dur(CHROME_FADE_DURATION, reduced);
            if dur_chrome > 0.0 && (now - p.chrome_start) < dur_chrome {
                return true;
            }
            let dur_tab = self.scaled_dur(TAB_CROSSFADE_DURATION, reduced);
            if dur_tab > 0.0 && (now - p.lock_blend_start) < dur_tab {
                return true;
            }
            let dur_dlg = self.scaled_dur(DIALOG_DURATION, reduced);
            if dur_dlg > 0.0 && (now - p.dialog_start) < dur_dlg {
                return true;
            }
            if p.source.as_ref().is_some_and(WallpaperSource::is_live) && !reduced {
                return true;
            }
        }
        if (self.home_wallpaper.is_live() || self.lock_wallpaper.is_live())
            && self.page == WallpaperPage::Hub
            && !reduced
        {
            return true;
        }
        false
    }

    /// Navigate back one step (closing Preview dialogs/sheets first, then popping route stack).
    /// Returns `true` if navigation consumed the back event.
    pub fn back(&mut self, now: f64) -> bool {
        if self.page == WallpaperPage::Preview
            && let Some(ref mut preview) = self.preview
        {
            if preview.show_apply_dialog {
                self.set_preview_dialog_open(false, now);
                return true;
            }
            if preview.info_sheet.open {
                preview.info_sheet.open = false;
                return true;
            }
            let target = preview.origin_rect;
            let prev = self.back_stack.pop().unwrap_or(WallpaperPage::Hub);
            let from = self.page;
            self.page = prev;
            self.active_load_request = None;
            let dur = self.scaled_dur(CONTAINER_CLOSE_DURATION, false);
            if dur > 0.0 {
                self.route_anim = Some(RouteAnim {
                    from_page: from,
                    kind: RouteAnimKind::ContainerClose { target },
                    start: now,
                    duration: dur,
                });
            } else {
                self.route_anim = None;
                self.preview = None;
            }
            return true;
        }

        if self.page == WallpaperPage::MyPhotos && self.files_browser.back() {
            return true;
        }

        if let Some(prev) = self.back_stack.pop() {
            let from = self.page;
            self.page = prev;
            let dur = self.scaled_dur(ROUTE_POP_DURATION, false);
            self.route_anim = (dur > 0.0).then_some(RouteAnim {
                from_page: from,
                kind: RouteAnimKind::SharedAxisPop,
                start: now,
                duration: dur,
            });
            return true;
        }
        false
    }

    /// Apply an asynchronous event emitted by the native background worker.
    pub fn apply_event(&mut self, event: WorkerEvent, now: f64) {
        match event {
            WorkerEvent::InitialStateLoaded {
                home,
                lock,
                home_seeds,
                lock_seeds,
                prefs,
                live_wallpapers,
                dimensions,
            } => {
                self.loaded_from_system = true;
                self.device_dimensions = dimensions;
                if !live_wallpapers.is_empty() {
                    self.live_wallpapers = live_wallpapers;
                }
                self.home_wallpaper = Self::source_from_snapshot(home, 0);
                self.lock_wallpaper = Self::source_from_snapshot(lock, 0);
                self.home_seeds = if home_seeds.is_empty() {
                    self.seeds_for_source(&self.home_wallpaper)
                } else {
                    home_seeds
                };
                self.lock_seeds = if lock_seeds.is_empty() {
                    self.seeds_for_source(&self.lock_wallpaper)
                } else {
                    lock_seeds
                };
                self.prefs = prefs;
                self.sync_color_tab_from_prefs();
                self.recompute_theme(now, false, false);
            }
            WorkerEvent::PhotoLoaded {
                request_id,
                path,
                name,
                image,
                colors,
            } => {
                if self.active_load_request != Some(request_id) {
                    return;
                }
                self.active_load_request = None;
                if let Some(ref mut preview) = self.preview {
                    preview.source = Some(WallpaperSource::Photo {
                        path,
                        name,
                        image,
                        colors,
                    });
                    preview.loading_path = None;
                    preview.loading_name = None;
                    preview.error = None;
                    preview.crop.reset();
                }
            }
            WorkerEvent::PhotoLoadFailed {
                request_id,
                error,
                ..
            } => {
                if self.active_load_request != Some(request_id) {
                    return;
                }
                self.active_load_request = None;
                if let Some(ref mut preview) = self.preview {
                    preview.loading_path = None;
                    preview.error = Some(error);
                }
            }
            WorkerEvent::ApplySucceeded {
                request_id,
                destination,
                summary,
            } => {
                if self.active_apply_request == Some(request_id) {
                    self.active_apply_request = None;
                }
                self.commit_preview_locally(destination, now);
                self.show_toast(summary, now);
            }
            WorkerEvent::ApplyFailed { request_id, error } => {
                if self.active_apply_request == Some(request_id) {
                    self.active_apply_request = None;
                }
                if let Some(ref mut preview) = self.preview {
                    preview.applying = false;
                }
                self.show_toast(format!("Failed to set wallpaper: {error}"), now);
            }
            WorkerEvent::PrefsExternalUpdated(prefs) => {
                if prefs != self.prefs {
                    self.prefs = prefs;
                    self.sync_color_tab_from_prefs();
                    self.recompute_theme(now, true, false);
                }
            }
            WorkerEvent::StateExternalUpdated {
                home,
                lock,
                home_seeds,
                lock_seeds,
            } => {
                self.home_wallpaper = Self::source_from_snapshot(home, 0);
                self.lock_wallpaper = Self::source_from_snapshot(lock, 0);
                if !home_seeds.is_empty() {
                    self.home_seeds = home_seeds;
                }
                if !lock_seeds.is_empty() {
                    self.lock_seeds = lock_seeds;
                }
                self.recompute_theme(now, true, false);
            }
        }
    }

    /// Render the active page (and any in-flight route transition or modal) into `bounds`.
    pub fn show(&mut self, f: &mut Frame<'_>, bounds: Rect) -> WallpaperAction {
        self.last_viewport = bounds;
        let now = f.time();
        let reduced = self.is_reduced(f.reduced_motion());
        let mut action = WallpaperAction::None;

        // 1. Advance live Theme::mix morph (220ms)
        self.advance_theme(f, bounds, now, reduced);
        let theme = self.theme_current;

        // 2. Advance toast lifetime
        if let Some(ref toast) = self.toast {
            if now >= toast.until {
                self.toast = None;
            } else {
                f.wake_at(toast.until);
            }
        }

        // 3. Advance route / container-transform animation
        let anim_progress = if let Some(anim) = self.route_anim {
            let p = if reduced || anim.duration <= 0.0 {
                1.0
            } else {
                ((now - anim.start) / anim.duration).clamp(0.0, 1.0) as f32
            };
            if p >= 1.0 {
                if matches!(anim.kind, RouteAnimKind::ContainerClose { .. }) {
                    self.preview = None;
                }
                self.route_anim = None;
                None
            } else {
                f.continuous(bounds);
                Some((anim, p))
            }
        } else {
            None
        };

        f.within(bounds, |f| {
            f.paint_rect(bounds, 0.0, theme.background);

            match anim_progress {
                None => {
                    action = self.paint_page(f, self.page, bounds, theme, 0, false);
                }
                Some((anim, raw_p)) => match anim.kind {
                    RouteAnimKind::SharedAxisPush => {
                        let e = Easing::EmphasizedDecelerate.sample(raw_p);
                        let dx_out = -bounds.width * 0.22 * e;
                        let dx_in = bounds.width * 0.28 * (1.0 - e);
                        let origin = [bounds.x, bounds.y];

                        f.without_input(true, |f| {
                            f.push_layer(bounds, (1.0 - raw_p * 0.85).clamp(0.0, 1.0));
                            f.push_transform(origin, [dx_out, 0.0], [1.0, 1.0], 0.0);
                            let _ = self.paint_page(
                                f,
                                anim.from_page,
                                bounds,
                                theme,
                                ID_OUTGOING_SALT,
                                true,
                            );
                            f.pop_transform();
                            f.pop_layer();
                        });

                        f.push_layer(bounds, (raw_p * 1.35).clamp(0.0, 1.0));
                        f.push_transform(origin, [dx_in, 0.0], [1.0, 1.0], 0.0);
                        action = self.paint_page(f, self.page, bounds, theme, 0, false);
                        f.pop_transform();
                        f.pop_layer();
                    }
                    RouteAnimKind::SharedAxisPop => {
                        let e = Easing::EmphasizedAccelerate.sample(raw_p);
                        let dx_in = -bounds.width * 0.20 * (1.0 - e);
                        let dx_out = bounds.width * 0.30 * e;
                        let origin = [bounds.x, bounds.y];

                        f.push_layer(bounds, (0.25 + 0.75 * e).clamp(0.0, 1.0));
                        f.push_transform(origin, [dx_in, 0.0], [1.0, 1.0], 0.0);
                        action = self.paint_page(f, self.page, bounds, theme, 0, false);
                        f.pop_transform();
                        f.pop_layer();

                        f.without_input(true, |f| {
                            f.push_layer(bounds, (1.0 - e).clamp(0.0, 1.0));
                            f.push_transform(origin, [dx_out, 0.0], [1.0, 1.0], 0.0);
                            let _ = self.paint_page(
                                f,
                                anim.from_page,
                                bounds,
                                theme,
                                ID_OUTGOING_SALT,
                                true,
                            );
                            f.pop_transform();
                            f.pop_layer();
                        });
                    }
                    RouteAnimKind::ContainerOpen { origin } => {
                        let (cur_rect, cur_rad) =
                            container_transform_rect(origin, bounds, 18.0, 0.0, raw_p);
                        f.without_input(true, |f| {
                            let _ = self.paint_page(
                                f,
                                anim.from_page,
                                bounds,
                                theme,
                                ID_OUTGOING_SALT,
                                true,
                            );
                            f.paint_rect(bounds, 0.0, Color(0, 0, 0, (130.0 * raw_p) as u8));
                        });
                        f.within(cur_rect, |f| {
                            action = self.paint_page(f, self.page, cur_rect, theme, 0, false);
                            if cur_rad > 1.0 {
                                f.mask_rounded_corners(cur_rect, cur_rad, theme.background);
                            }
                        });
                    }
                    RouteAnimKind::ContainerClose { target } => {
                        let (cur_rect, cur_rad) =
                            container_transform_rect(bounds, target, 0.0, 18.0, raw_p);
                        action = self.paint_page(f, self.page, bounds, theme, 0, false);
                        f.paint_rect(bounds, 0.0, Color(0, 0, 0, (110.0 * (1.0 - raw_p)) as u8));
                        f.without_input(true, |f| {
                            f.push_layer(cur_rect, (1.0 - raw_p * 0.35).clamp(0.0, 1.0));
                            f.within(cur_rect, |f| {
                                let _ = self.paint_page(
                                    f,
                                    WallpaperPage::Preview,
                                    cur_rect,
                                    theme,
                                    ID_OUTGOING_SALT,
                                    true,
                                );
                                if cur_rad > 1.0 {
                                    f.mask_rounded_corners(cur_rect, cur_rad, theme.background);
                                }
                            });
                            f.pop_layer();
                        });
                    }
                },
            }

            // 4. Floating animated Toast notification banner
            self.paint_toast(f, bounds, theme, now, reduced);
        });

        action
    }

    /// Structured JSON snapshot for `bhoo-web-debug` state inspection and `test/web-tests.json`.
    #[cfg(target_arch = "wasm32")]
    pub fn debug_state_json(&self) -> String {
        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let palette_idx = self.selected_palette_index().unwrap_or(0);
        let toast = match &self.toast {
            Some(t) => format!("\"{}\"", esc(&t.message)),
            None => "null".to_string(),
        };
        format!(
            "{{\"page\":\"{}\",\"dark_theme\":{},\"themed_icons\":{},\"color_tab\":\"{}\",\"selected_palette\":{},\"color_style\":\"{}\",\"grid\":\"{}\",\"preview_active\":{},\"zoom\":{:.2},\"fullscreen\":{},\"toast\":{}}}",
            self.page.debug_slug(),
            self.prefs.dark_theme,
            self.prefs.themed_icons,
            self.color_tab.debug_slug(),
            palette_idx,
            crate::model::monet_style_slug(self.prefs.color_style),
            esc(self.prefs.grid_label()),
            self.page == WallpaperPage::Preview,
            self.preview_zoom(),
            !self.preview_chrome_visible(),
            toast,
        )
    }

    // =========================================================================
    // Internal navigation, theme, and palette helpers
    // =========================================================================

    fn alloc_request_id(&mut self) -> u64 {
        let id = self.next_request_id;
        self.next_request_id = self.next_request_id.wrapping_add(1).max(1);
        id
    }

    fn is_reduced(&self, frame_reduced: bool) -> bool {
        frame_reduced
            || self.prefs.reduced_motion
            || !self.prefs.anim_scale.is_finite()
            || self.prefs.anim_scale <= 0.0
    }

    fn scaled_dur(&self, base_s: f64, frame_reduced: bool) -> f64 {
        if self.is_reduced(frame_reduced) {
            0.0
        } else {
            base_s * (self.prefs.anim_scale as f64)
        }
    }

    fn push_page(&mut self, next: WallpaperPage, now: f64, frame_reduced: bool) {
        if self.page == next {
            return;
        }
        let from = self.page;
        self.back_stack.push(from);
        self.page = next;
        let dur = self.scaled_dur(ROUTE_PUSH_DURATION, frame_reduced);
        self.route_anim = (dur > 0.0).then_some(RouteAnim {
            from_page: from,
            kind: RouteAnimKind::SharedAxisPush,
            start: now,
            duration: dur,
        });
    }

    fn open_preview(
        &mut self,
        source: WallpaperSource,
        origin_rect: Rect,
        lock_tab: bool,
        now: f64,
        frame_reduced: bool,
    ) {
        let from = self.page;
        self.back_stack.push(from);
        self.preview = Some(PreviewSession::new(Some(source), origin_rect, lock_tab, now));
        self.page = WallpaperPage::Preview;
        let dur = self.scaled_dur(CONTAINER_OPEN_DURATION, frame_reduced);
        self.route_anim = (dur > 0.0).then_some(RouteAnim {
            from_page: from,
            kind: RouteAnimKind::ContainerOpen { origin: origin_rect },
            start: now,
            duration: dur,
        });
    }

    fn set_preview_dialog_open(&mut self, open: bool, now: f64) {
        if let Some(ref mut p) = self.preview
            && p.show_apply_dialog != open
        {
            p.show_apply_dialog = open;
            p.dialog_from = p.dialog_open_t;
            p.dialog_start = now;
        }
    }

    fn show_toast(&mut self, message: impl Into<String>, now: f64) {
        self.toast = Some(ToastState {
            message: message.into(),
            start: now,
            until: now + TOAST_DURATION,
        });
    }

    fn sync_color_tab_from_prefs(&mut self) {
        self.color_tab = if self.prefs.wallpaper_color_slot.is_some() {
            ColorTab::WallpaperColors
        } else {
            ColorTab::BasicColors
        };
    }

    fn seeds_for_source(&self, source: &WallpaperSource) -> Vec<Color> {
        match source {
            WallpaperSource::Preset(idx) => wallpaper_colors_for_preset(*idx).seeds,
            WallpaperSource::Photo { colors, .. } => colors.seeds.clone(),
            WallpaperSource::Live { id } => wallpaper_colors_for_live(id).seeds,
        }
    }

    fn source_from_snapshot(snap: ActiveTargetSnapshot, fallback_preset: usize) -> WallpaperSource {
        match snap {
            ActiveTargetSnapshot::Preset(idx) => WallpaperSource::Preset(idx),
            ActiveTargetSnapshot::Live { id } => WallpaperSource::Live { id },
            ActiveTargetSnapshot::Static {
                path,
                name,
                image: Some(image),
                colors,
                ..
            } => {
                let colors = colors.unwrap_or_else(|| {
                    bhoo::monet::WallpaperColors::from_rgba(
                        image.width(),
                        image.height(),
                        image.pixels(),
                    )
                });
                WallpaperSource::Photo {
                    path,
                    name,
                    image,
                    colors,
                }
            }
            ActiveTargetSnapshot::Static { .. } | ActiveTargetSnapshot::Original => {
                WallpaperSource::Preset(fallback_preset)
            }
        }
    }

    fn recompute_theme(&mut self, now: f64, animate: bool, frame_reduced: bool) {
        let seed = self.active_seed_color();
        let target = MonetScheme::new(seed, self.prefs.dark_theme, self.prefs.color_style).to_theme();
        let dur = self.scaled_dur(THEME_MORPH_DURATION, frame_reduced);
        if animate && dur > 0.0 {
            self.theme_from = self.theme_current;
            self.theme_target = target;
            self.theme_anim_start = now;
            self.theme_animating = true;
        } else {
            self.theme_from = target;
            self.theme_target = target;
            self.theme_current = target;
            self.theme_animating = false;
        }
    }

    fn advance_theme(&mut self, f: &mut Frame<'_>, bounds: Rect, now: f64, reduced: bool) {
        if !self.theme_animating {
            self.theme_current = self.theme_target;
            return;
        }
        let dur = self.scaled_dur(THEME_MORPH_DURATION, reduced);
        if dur <= 0.0 {
            self.theme_current = self.theme_target;
            self.theme_from = self.theme_target;
            self.theme_animating = false;
            return;
        }
        let raw = ((now - self.theme_anim_start) / dur).clamp(0.0, 1.0) as f32;
        let eased = Easing::Standard.sample(raw);
        self.theme_current = self.theme_from.mix(self.theme_target, eased);
        if raw >= 1.0 {
            self.theme_current = self.theme_target;
            self.theme_from = self.theme_target;
            self.theme_animating = false;
        } else {
            f.continuous(bounds);
        }
    }

    /// Build the ordered list of Monet palette choices for the active tab (Wallpaper colors:
    /// up to 4 extracted seeds × 4 AOSP 13 styles `[TonalSpot, Spritz, Vibrant, Expressive]`;
    /// Basic colors: all 16 `BASIC_COLOR_SEEDS`).
    fn palette_choices(&self) -> Vec<PaletteChoice> {
        match self.color_tab {
            ColorTab::WallpaperColors => {
                let mut seeds = self.home_seeds.clone();
                if seeds.is_empty() {
                    seeds.push(GOOGLE_BLUE);
                }
                seeds.truncate(4);
                let mut out = Vec::with_capacity(seeds.len() * AOSP_PICKER_STYLES.len());
                // Interleave by style across seeds (or seed × style matching ColorProvider.kt):
                // Page 0: Seed 0 across [TonalSpot, Spritz, Vibrant, Expressive]
                // Page 1..3: Seeds 1..3 across the 4 styles!
                for (slot, &seed) in seeds.iter().enumerate() {
                    for &style in &AOSP_PICKER_STYLES {
                        out.push(PaletteChoice {
                            seed,
                            style,
                            seed_slot: Some(slot),
                            basic_index: None,
                        });
                    }
                }
                out
            }
            ColorTab::BasicColors => BASIC_COLOR_SEEDS
                .iter()
                .enumerate()
                .map(|(idx, &(_, seed))| PaletteChoice {
                    seed,
                    style: MonetStyle::TonalSpot,
                    seed_slot: None,
                    basic_index: Some(idx),
                })
                .collect(),
        }
    }

    fn is_palette_selected(&self, choice: PaletteChoice) -> bool {
        match self.color_tab {
            ColorTab::WallpaperColors => {
                self.prefs.wallpaper_color_slot == choice.seed_slot
                    && self.prefs.color_style == choice.style
            }
            ColorTab::BasicColors => {
                if self.prefs.wallpaper_color_slot.is_some() {
                    return false;
                }
                let rgb = [choice.seed.0, choice.seed.1, choice.seed.2];
                if let Some(active_rgb) = self.prefs.accent_rgb {
                    active_rgb == rgb
                } else {
                    choice.basic_index == Some(self.prefs.accent_idx)
                }
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn selected_palette_index(&self) -> Option<usize> {
        self.palette_choices()
            .into_iter()
            .position(|c| self.is_palette_selected(c))
    }

    fn commit_preview_locally(&mut self, destination: DestinationChoice, now: f64) {
        let Some(ref mut preview) = self.preview else {
            return;
        };
        preview.applying = false;
        preview.show_apply_dialog = false;
        let Some(source) = preview.source.clone() else {
            return;
        };
        let seeds = self.seeds_for_source(&source);
        match destination {
            DestinationChoice::Home => {
                self.home_wallpaper = source;
                self.home_seeds = seeds;
            }
            DestinationChoice::Lock => {
                self.lock_wallpaper = source;
                self.lock_seeds = seeds;
            }
            DestinationChoice::Both => {
                self.home_wallpaper = source.clone();
                self.lock_wallpaper = source;
                self.home_seeds = seeds.clone();
                self.lock_seeds = seeds;
            }
        }
        if self.prefs.wallpaper_color_slot.is_some() {
            let slot = self.prefs.wallpaper_color_slot.unwrap_or(0);
            if let Some(&c) = self.home_seeds.get(slot).or_else(|| self.home_seeds.first()) {
                self.prefs.accent_rgb = Some([c.0, c.1, c.2]);
            }
            self.recompute_theme(now, true, false);
        }
    }

    // =========================================================================
    // Page dispatcher
    // =========================================================================

    fn paint_page(
        &mut self,
        f: &mut Frame<'_>,
        page: WallpaperPage,
        bounds: Rect,
        theme: Theme,
        id_salt: u64,
        is_outgoing: bool,
    ) -> WallpaperAction {
        match page {
            WallpaperPage::Hub => self.paint_hub(f, bounds, theme, id_salt),
            WallpaperPage::Categories => self.paint_categories(f, bounds, theme, id_salt),
            WallpaperPage::CategoryGrid(cat) => {
                self.paint_category_grid(f, bounds, theme, cat, id_salt)
            }
            WallpaperPage::MyPhotos => {
                if is_outgoing {
                    f.paint_rect(bounds, 0.0, theme.background);
                    WallpaperAction::None
                } else {
                    self.paint_my_photos(f, bounds, theme)
                }
            }
            WallpaperPage::Preview => self.paint_preview(f, bounds, theme, id_salt, is_outgoing),
            WallpaperPage::AppGrid => self.paint_app_grid(f, bounds, theme, id_salt),
            WallpaperPage::Shortcuts => self.paint_shortcuts(f, bounds, theme, id_salt),
            WallpaperPage::StyleChoice(kind) => {
                self.paint_style_choice(f, bounds, theme, kind, id_salt)
            }
        }
    }

    // =========================================================================
    // Page 1: Hub ("Wallpaper & style" — matches 07 & 08 captures)
    // =========================================================================

    fn paint_hub(
        &mut self,
        f: &mut Frame<'_>,
        bounds: Rect,
        theme: Theme,
        id_salt: u64,
    ) -> WallpaperAction {
        let now = f.time();
        let reduced = self.is_reduced(f.reduced_motion());
        let id = |offset: u64| ID_HUB ^ id_salt ^ offset;
        let mut action = WallpaperAction::None;

        if (self.home_wallpaper.is_live() || self.lock_wallpaper.is_live()) && !reduced {
            self.hub_live_state.step(now, reduced);
            f.continuous(bounds);
        }

        // Collapsing large top app bar (136dp -> 56dp over first 80dp of scroll)
        let collapse = (self.hub_scroll / 80.0).clamp(0.0, 1.0);
        let header_h = 136.0 - 80.0 * collapse;
        let header_rect = Rect {
            height: header_h,
            ..bounds
        };
        let scroll_viewport = Rect {
            y: bounds.y + header_h,
            height: (bounds.height - header_h).max(0.0),
            ..bounds
        };

        let pad = 16.0;
        let inner_w = (bounds.width - pad * 2.0).max(160.0);
        let card_pad = 14.0;
        let preview_gap = 12.0;
        let pw = ((inner_w - card_pad * 2.0 - preview_gap) * 0.5).max(80.0);
        let ph = (pw * 1.72).clamp(185.0, 275.0);
        let card_h = card_pad + ph + 14.0 + 44.0 + 12.0;
        let swatch_gap = 10.0;
        let tile_w = ((inner_w - swatch_gap * 3.0) / 4.0).max(56.0);
        let tile_h = tile_w.clamp(68.0, 86.0);
        let content_h = 8.0 + card_h + 18.0 + 62.0 + tile_h + 10.0 + 28.0 + 132.0 + 5.0 * 74.0 + 28.0;
        let max_scroll = (content_h - scroll_viewport.height).max(0.0);
        self.hub_scroll = self.hub_scroll.clamp(0.0, max_scroll);
        f.scroll_viewport(id(1), scroll_viewport, &mut self.hub_scroll, max_scroll);
        let (stretch_scale, stretch_sign) = f.scroll_stretch(id(1));

        let accent = self.active_seed_color();

        f.within(scroll_viewport, |f| {
            f.with_edge_stretch(scroll_viewport, false, stretch_scale, stretch_sign, |f| {
                let mut y = scroll_viewport.y + 8.0 - self.hub_scroll;

                // 1. Rounded surface preview card containing Lock + Home previews + "Change wallpaper"
                let card_rect = Rect {
                    x: bounds.x + pad,
                    y,
                    width: inner_w,
                    height: card_h,
                };
                f.paint_rect(card_rect, 28.0, theme.surface_low);

                for slot in 0..2 {
                    let is_lock = slot == 0;
                    let label = if is_lock { "Lock screen" } else { "Home screen" };
                    let prect = Rect {
                        x: card_rect.x + card_pad + slot as f32 * (pw + preview_gap),
                        y: card_rect.y + card_pad,
                        width: pw,
                        height: ph,
                    };
                    let resp = f.target(id(10 + slot as u64), prect, label, true, Role::Button);
                    let src = if is_lock {
                        &self.lock_wallpaper
                    } else {
                        &self.home_wallpaper
                    };
                    self.paint_wallpaper_source_in_card(
                        f,
                        prect,
                        src,
                        now,
                        theme,
                        accent,
                        self.hub_live_state.x_offset,
                    );
                    self.paint_screen_overlay(f, prect, is_lock, theme, 1.0);
                    f.mask_rounded_corners(prect, 18.0, theme.surface_low);
                    f.state_layer(resp, 18.0, theme.primary);
                    if resp.clicked {
                        let chosen = if is_lock {
                            self.lock_wallpaper.clone()
                        } else {
                            self.home_wallpaper.clone()
                        };
                        self.open_preview(chosen, prect, is_lock, now, reduced);
                    }
                }

                // "Change wallpaper" pill inside preview card
                let change_rect = Rect {
                    x: card_rect.x + 28.0,
                    y: card_rect.y + card_pad + ph + 14.0,
                    width: (card_rect.width - 56.0).max(120.0),
                    height: 44.0,
                };
                let change_resp = f.target(
                    id(14),
                    change_rect,
                    "Change wallpaper",
                    true,
                    Role::Button,
                );
                f.state_layer(change_resp, 22.0, theme.primary);
                let icon_sz = 20.0;
                let label_style = self.text_style(14.5, 600, 0);
                let tw = f.text_width("Change wallpaper", label_style);
                let total_w = icon_sz + 8.0 + tw;
                let start_x = change_rect.x + (change_rect.width - total_w) * 0.5;
                f.paint_material_icon(
                    Rect {
                        x: start_x,
                        y: change_rect.y + (change_rect.height - icon_sz) * 0.5,
                        width: icon_sz,
                        height: icon_sz,
                    },
                    MaterialIcon::Image,
                    theme.primary,
                );
                f.styled_text(
                    Rect {
                        x: start_x + icon_sz + 8.0,
                        y: change_rect.y,
                        width: tw + 8.0,
                        height: change_rect.height,
                    },
                    "Change wallpaper",
                    theme.primary,
                    label_style,
                );
                if change_resp.clicked {
                    self.cats_scroll = 0.0;
                    self.push_page(WallpaperPage::Categories, now, reduced);
                }

                y += card_h + 18.0;

                // 2. Segmented color tabs: "Wallpaper colors" <-> "Basic colors"
                let seg_gap = 8.0;
                let seg_w = (inner_w - seg_gap) * 0.5;
                for (i, (tab, title)) in [
                    (ColorTab::WallpaperColors, "Wallpaper colors"),
                    (ColorTab::BasicColors, "Basic colors"),
                ]
                .into_iter()
                .enumerate()
                {
                    let r = Rect {
                        x: bounds.x + pad + i as f32 * (seg_w + seg_gap),
                        y,
                        width: seg_w,
                        height: 48.0,
                    };
                    let selected = self.color_tab == tab;
                    let fill_t = f.transition(
                        id(20 + i as u64),
                        1,
                        f32::from(selected),
                        f32::from(selected),
                        self.scaled_dur(0.20, reduced),
                        Easing::Standard,
                    );
                    let bg = theme.surface_low.mix(theme.primary_container, fill_t);
                    let fg = theme.text.mix(theme.on_primary_container, fill_t);
                    let resp = f.target(id(20 + i as u64), r, title, true, Role::Tab);
                    f.paint_rect(r, 16.0, bg);
                    f.state_layer(resp, 16.0, fg);
                    f.styled_text(r, title, fg, self.text_style(14.0, 600, 1));
                    if resp.clicked && self.color_tab != tab {
                        self.color_tab = tab;
                        self.color_pager = bhoo::CarouselState::default();
                    }
                }
                y += 48.0 + 14.0;

                // 3. Swipeable / paginated 4-quadrant Monet swatch row
                let choices = self.palette_choices();
                let page_count = choices.len().div_ceil(4).max(1);
                let row_rect = Rect {
                    x: bounds.x + pad,
                    y,
                    width: inner_w,
                    height: tile_h,
                };

                let mut pager = std::mem::take(&mut self.color_pager);
                f.carousel_pages(row_rect, page_count, &mut pager, |f, page, row_rect| {
                    let start_idx = page * 4;
                    for i in 0..4 {
                        let Some(&choice) = choices.get(start_idx + i) else {
                            continue;
                        };
                        let tile = Rect {
                            x: row_rect.x + i as f32 * (tile_w + swatch_gap),
                            y: row_rect.y,
                            width: tile_w,
                            height: tile_h,
                        };
                        let selected = self.is_palette_selected(choice);
                        let scheme = MonetScheme::new(choice.seed, self.prefs.dark_theme, choice.style);
                        let quadrants = scheme.preview_quadrants();
                        let aria_label = match choice.basic_index {
                            Some(b) => BASIC_COLOR_SEEDS[b].0.to_string(),
                            None => format!(
                                "Wallpaper palette {} {}",
                                choice.seed_slot.unwrap_or(0) + 1,
                                monet_style_label(choice.style)
                            ),
                        };
                        let resp = f.target(id(300 + (start_idx + i) as u64), tile, &aria_label, true, Role::Radio);
                        f.paint_rect(tile, 20.0, theme.surface_low);
                        f.state_layer(resp, 20.0, theme.primary);

                        let d = (tile_w.min(tile_h) - 18.0).clamp(40.0, 56.0);
                        let circle = Rect {
                            x: tile.x + (tile.width - d) * 0.5,
                            y: tile.y + (tile.height - d) * 0.5,
                            width: d,
                            height: d,
                        };
                        paint_four_quadrant_swatch(f, circle, quadrants);

                        // Expressive spring inner checkmark circle
                        let check_scale = f.spatial(
                            id(300 + (start_idx + i) as u64),
                            2,
                            f32::from(selected),
                            f32::from(selected),
                        );
                        if check_scale > 0.02 {
                            let inner_d = d * 0.50 * check_scale.clamp(0.0, 1.12);
                            let inner = Rect {
                                x: circle.x + (circle.width - inner_d) * 0.5,
                                y: circle.y + (circle.height - inner_d) * 0.5,
                                width: inner_d,
                                height: inner_d,
                            };
                            let badge_bg = scheme.accent1.tone(if self.prefs.dark_theme { 30 } else { 40 });
                            let badge_fg = Color(255, 255, 255, 255);
                            f.paint_rect(inner, inner_d * 0.5, badge_bg);
                            if inner_d > 10.0 {
                                f.paint_material_icon(
                                    inner.inset(inner_d * 0.22),
                                    MaterialIcon::Check,
                                    badge_fg,
                                );
                            }
                        }

                        if resp.clicked {
                            self.prefs.wallpaper_color_slot = choice.seed_slot;
                            self.prefs.color_style = choice.style;
                            self.prefs.accent_rgb =
                                Some([choice.seed.0, choice.seed.1, choice.seed.2]);
                            if let Some(b) = choice.basic_index {
                                self.prefs.accent_idx = b % 4;
                            }
                            self.recompute_theme(now, true, reduced);
                            action = WallpaperAction::SavePrefs(self.prefs.clone());
                        }
                    }
                });
                self.color_pager = pager;
                y += tile_h;
                if page_count > 1 {
                    let indicator = Rect { x: bounds.x, y: y + 16.0, width: bounds.width, height: 8.0 };
                    f.page_indicator(
                        id(40), indicator, page_count, self.color_pager.index() as f32,
                        bhoo::PageIndicatorOptions {
                            dot_size: 5.5,
                            gap: 10.0,
                            active_color: Some(theme.primary),
                            inactive_color: Some(theme.primary.opacity(0.42)),
                            ..Default::default()
                        },
                    );
                    let first_x = indicator.x + (indicator.width - page_count as f32 * 10.0) * 0.5;
                    for page in 0..page_count {
                        let hit = Rect { x: first_x + page as f32 * 10.0, y: indicator.y - 8.0, width: 10.0, height: 24.0 };
                        if f.target(id(40 + page as u64), hit, &format!("Palette page {}", page + 1), true, Role::Tab).clicked {
                            self.color_pager.go_to(page);
                            f.continuous(hit);
                        }
                    }
                    y += 38.0;
                } else {
                    y += 22.0;
                }

                // 4. Material 3 Switches: Dark theme & Themed icons
                let dark_row = Rect {
                    x: bounds.x + pad,
                    y,
                    width: inner_w,
                    height: 60.0,
                };
                if self.paint_m3_switch_row(
                    f,
                    id(50),
                    dark_row,
                    "Dark theme",
                    None,
                    self.prefs.dark_theme,
                    theme,
                    reduced,
                ) {
                    self.prefs.dark_theme = !self.prefs.dark_theme;
                    self.recompute_theme(now, true, reduced);
                    action = WallpaperAction::SavePrefs(self.prefs.clone());
                }
                y += 62.0;

                let themed_row = Rect {
                    x: bounds.x + pad,
                    y,
                    width: inner_w,
                    height: 60.0,
                };
                if self.paint_m3_switch_row(
                    f,
                    id(51),
                    themed_row,
                    "Themed icons",
                    None,
                    self.prefs.themed_icons,
                    theme,
                    reduced,
                ) {
                    self.prefs.themed_icons = !self.prefs.themed_icons;
                    action = WallpaperAction::SavePrefs(self.prefs.clone());
                }
                y += 70.0;

                // 5. Navigation rows matching 08-wallpaper-style-bottom.png
                let shortcuts_sub = self.prefs.shortcuts_subtitle();
                let grid_sub = self.prefs.grid_label();
                let icon_sub = ICON_STYLES[self.prefs.icon_style.min(ICON_STYLES.len() - 1)];
                let font_sub = FONT_STYLES[self.prefs.font_style.min(FONT_STYLES.len() - 1)];
                let shape_sub = ICON_SHAPES[self.prefs.icon_shape.min(ICON_SHAPES.len() - 1)];

                let rows: [(&str, &str, WallpaperPage, usize); 5] = [
                    ("App grid", grid_sub, WallpaperPage::AppGrid, 0),
                    ("Shortcuts", &shortcuts_sub, WallpaperPage::Shortcuts, 1),
                    ("Icon", icon_sub, WallpaperPage::StyleChoice(StyleKind::Icon), 2),
                    ("Font", font_sub, WallpaperPage::StyleChoice(StyleKind::Font), 3),
                    ("Shape", shape_sub, WallpaperPage::StyleChoice(StyleKind::Shape), 4),
                ];

                for (title, subtitle, dest, badge_kind) in rows {
                    let row = Rect {
                        x: bounds.x + pad,
                        y,
                        width: inner_w,
                        height: 68.0,
                    };
                    let resp = f.target(id(60 + badge_kind as u64), row, title, true, Role::Button);
                    f.state_layer(resp, 18.0, theme.primary);

                    f.styled_text(
                        Rect {
                            x: row.x + 8.0,
                            y: row.y + 10.0,
                            width: row.width - 78.0,
                            height: 26.0,
                        },
                        title,
                        theme.text,
                        self.text_style(17.0, 500, 0),
                    );
                    f.styled_text(
                        Rect {
                            x: row.x + 8.0,
                            y: row.y + 36.0,
                            width: row.width - 78.0,
                            height: 20.0,
                        },
                        subtitle,
                        theme.on_surface_variant,
                        self.text_style(13.0, 400, 0),
                    );

                    // Right rounded-square preview badge (matches 08-wallpaper-style-bottom.png)
                    let badge = Rect {
                        x: row.x + row.width - 54.0,
                        y: row.y + (row.height - 52.0) * 0.5,
                        width: 52.0,
                        height: 52.0,
                    };
                    f.paint_rect(badge, 16.0, theme.surface_low);
                    self.paint_hub_row_badge(f, badge, badge_kind, theme);

                    if resp.clicked {
                        self.style_scroll = 0.0;
                        self.push_page(dest, now, reduced);
                    }
                    y += 74.0;
                }
            });
        });

        // Collapsing Top App Bar painted on top of scrolled content
        let bar_bg = theme.background.mix(theme.surface_high, collapse * 0.85);
        f.paint_rect(header_rect, 0.0, bar_bg);
        let title_x = bounds.x + 24.0 - 4.0 * collapse;
        let title_y = bounds.y + 82.0 - 68.0 * collapse;
        let title_scale = 1.0 - 0.375 * collapse; // 32sp -> 20sp GPU-scaled smoothly
        f.push_transform([title_x, title_y], [0.0, 0.0], [title_scale, title_scale], 0.0);
        f.styled_text(
            Rect {
                x: title_x,
                y: title_y,
                width: (bounds.width - 32.0) / title_scale,
                height: 40.0,
            },
            "Wallpaper & style",
            theme.text,
            self.text_style(32.0, 500, 0),
        );
        f.pop_transform();

        action
    }

    fn paint_hub_row_badge(&self, f: &mut Frame<'_>, badge: Rect, kind: usize, theme: Theme) {
        let ink = theme.text;
        match kind {
            0 => {
                // App grid `#` dot matrix
                let (cols, rows) = self.prefs.grid_dims();
                let dc = cols.min(4);
                let dr = rows.min(4);
                let inner = badge.inset(12.0);
                let cw = inner.width / dc as f32;
                let ch = inner.height / dr as f32;
                let dot = cw.min(ch) * 0.52;
                for r in 0..dr {
                    for c in 0..dc {
                        f.paint_rect(
                            Rect {
                                x: inner.x + c as f32 * cw + (cw - dot) * 0.5,
                                y: inner.y + r as f32 * ch + (ch - dot) * 0.5,
                                width: dot,
                                height: dot,
                            },
                            dot * 0.5,
                            ink,
                        );
                    }
                }
            }
            1 => {
                let icon = shortcut_system_icon(self.prefs.lock_shortcuts[0])
                    .or_else(|| shortcut_system_icon(self.prefs.lock_shortcuts[1]))
                    .unwrap_or(SystemIcon::DeviceControls);
                f.paint_system_icon(badge.inset(14.0), icon, ink);
            }
            2 => {
                f.paint_system_icon(badge.inset(14.0), SystemIcon::Wifi, ink);
            }
            3 => {
                f.styled_text(badge, "Aa", ink, self.text_style(22.0, 500, 1));
            }
            _ => {
                let shape_r = icon_shape_radius(self.prefs.icon_shape, 24.0);
                f.paint_rect(badge.inset(14.0), shape_r, theme.primary);
            }
        }
    }

    // =========================================================================
    // Page 2: Categories ("Wallpaper" — matches 10-wallpaper-change-wallpaper.png)
    // =========================================================================

    fn paint_categories(
        &mut self,
        f: &mut Frame<'_>,
        bounds: Rect,
        theme: Theme,
        id_salt: u64,
    ) -> WallpaperAction {
        let now = f.time();
        let reduced = self.is_reduced(f.reduced_motion());
        let id = |offset: u64| ID_CATS ^ id_salt ^ offset;

        if !reduced {
            self.hub_live_state.step(now, reduced);
            f.continuous(bounds);
        }

        let content = self.paint_subpage_top_bar(f, id(1), bounds, "Wallpaper", theme, now);
        let max_scroll = (640.0 - content.height).max(0.0);
        self.cats_scroll = self.cats_scroll.clamp(0.0, max_scroll);
        f.scroll_viewport(id(2), content, &mut self.cats_scroll, max_scroll);
        let (stretch_scale, stretch_sign) = f.scroll_stretch(id(2));

        let accent = self.active_seed_color();

        f.within(content, |f| {
            f.with_edge_stretch(content, false, stretch_scale, stretch_sign, |f| {
                let pad = 20.0;
                let inner_w = (content.width - pad * 2.0).max(180.0);
                let mut y = content.y + 18.0 - self.cats_scroll;

                // Full-width stadium/pill hero card: "My photos"
                let hero_h = 152.0;
                let hero = Rect {
                    x: content.x + pad,
                    y,
                    width: inner_w,
                    height: hero_h,
                };
                let hero_resp = f.target(id(10), hero, "My photos", true, Role::Button);
                f.paint_rect(hero, hero_h * 0.5, theme.surface_low);
                paint_my_photos_hero_art(f, hero, theme);
                f.state_layer(hero_resp, hero_h * 0.5, theme.primary);
                f.styled_text(
                    Rect {
                        x: hero.x,
                        y: hero.y + hero_h + 8.0,
                        width: hero.width,
                        height: 24.0,
                    },
                    "My photos",
                    theme.text,
                    self.text_style(15.0, 500, 1),
                );
                if hero_resp.clicked {
                    self.ensure_files_browser_picker();
                    self.push_page(WallpaperPage::MyPhotos, now, reduced);
                }
                y += hero_h + 44.0;

                // Category cards (2 columns)
                let col_gap = 14.0;
                let tile_w = ((inner_w - col_gap) * 0.5).max(110.0);
                let tile_h = tile_w.clamp(124.0, 160.0);
                let cats = [
                    (CategoryId::OnDevice, "On-device wallpapers", "12 curated designs"),
                    (CategoryId::SolidColors, "Solid colors", "12 Material You tones"),
                    (
                        CategoryId::LiveWallpapers,
                        "Live wallpapers",
                        "Interactive & VSync",
                    ),
                ];

                for (i, (cat, title, subtitle)) in cats.into_iter().enumerate() {
                    let col = i % 2;
                    let row = i / 2;
                    let tile = Rect {
                        x: content.x + pad + col as f32 * (tile_w + col_gap),
                        y: y + row as f32 * (tile_h + 54.0),
                        width: tile_w,
                        height: tile_h,
                    };
                    let resp = f.target(id(20 + i as u64), tile, title, true, Role::Button);
                    match cat {
                        CategoryId::OnDevice => {
                            paint_preset_wallpaper(f, tile, 8, [0.0, 0.0], 1.0);
                        }
                        CategoryId::SolidColors => {
                            // 4-tone Material You quadrant mosaic
                            let hw = tile.width * 0.5;
                            let hh = tile.height * 0.5;
                            f.paint_rect(
                                Rect { width: hw, height: hh, ..tile },
                                0.0,
                                solid_color_for_preset(4).unwrap_or(theme.primary),
                            );
                            f.paint_rect(
                                Rect { x: tile.x + hw, width: hw, height: hh, ..tile },
                                0.0,
                                solid_color_for_preset(5).unwrap_or(theme.secondary),
                            );
                            f.paint_rect(
                                Rect { y: tile.y + hh, width: hw, height: hh, ..tile },
                                0.0,
                                solid_color_for_preset(6).unwrap_or(theme.tertiary_container),
                            );
                            f.paint_rect(
                                Rect {
                                    x: tile.x + hw,
                                    y: tile.y + hh,
                                    width: hw,
                                    height: hh,
                                },
                                0.0,
                                solid_color_for_preset(12).unwrap_or(theme.primary_container),
                            );
                        }
                        CategoryId::LiveWallpapers => {
                            paint_live_wallpaper(
                                f,
                                tile,
                                "org.spectreos.live.aurora",
                                now,
                                0.5 + (now as f32 * 0.4).sin() * 0.15,
                                0.0,
                                self.prefs.dark_theme,
                                accent,
                                &[],
                            );
                            // "LIVE" badge pill
                            let pill = Rect {
                                x: tile.x + 10.0,
                                y: tile.y + 10.0,
                                width: 44.0,
                                height: 22.0,
                            };
                            f.paint_rect(pill, 11.0, Color(0, 0, 0, 140));
                            f.styled_text(
                                pill,
                                "LIVE",
                                Color(255, 255, 255, 255),
                                self.text_style(10.5, 700, 1),
                            );
                        }
                    }
                    f.mask_rounded_corners(tile, 22.0, theme.background);
                    f.state_layer(resp, 22.0, theme.primary);
                    f.styled_text(
                        Rect {
                            x: tile.x,
                            y: tile.y + tile_h + 6.0,
                            width: tile_w,
                            height: 20.0,
                        },
                        title,
                        theme.text,
                        self.text_style(13.5, 500, 0),
                    );
                    f.styled_text(
                        Rect {
                            x: tile.x,
                            y: tile.y + tile_h + 24.0,
                            width: tile_w,
                            height: 16.0,
                        },
                        subtitle,
                        theme.on_surface_variant,
                        self.text_style(11.5, 400, 0),
                    );
                    if resp.clicked {
                        self.grid_scroll = 0.0;
                        self.push_page(WallpaperPage::CategoryGrid(cat), now, reduced);
                    }
                }
            });
        });

        WallpaperAction::None
    }

    // =========================================================================
    // Page 3: CategoryGrid (matches 11-wallpaper-on-device-list.png)
    // =========================================================================

    fn paint_category_grid(
        &mut self,
        f: &mut Frame<'_>,
        bounds: Rect,
        theme: Theme,
        category: CategoryId,
        id_salt: u64,
    ) -> WallpaperAction {
        let now = f.time();
        let reduced = self.is_reduced(f.reduced_motion());
        let id = |offset: u64| ID_GRID ^ id_salt ^ ((category as u64) << 16) ^ offset;

        let content = self.paint_subpage_top_bar(f, id(1), bounds, category.title(), theme, now);
        let pad = 16.0;
        let inner_w = (content.width - pad * 2.0).max(180.0);

        if category == CategoryId::LiveWallpapers {
            if !reduced {
                f.continuous(content);
            }
            let gap = 14.0;
            let cols = 2usize;
            let card_w = ((inner_w - gap) / cols as f32).max(120.0);
            let card_h = (card_w * 1.38).clamp(180.0, 260.0);
            let rows = self.live_wallpapers.len().div_ceil(cols);
            let total_h = 20.0 + rows as f32 * (card_h + 56.0) + 24.0;
            let max_scroll = (total_h - content.height).max(0.0);
            self.grid_scroll = self.grid_scroll.clamp(0.0, max_scroll);
            f.scroll_viewport(id(2), content, &mut self.grid_scroll, max_scroll);
            let (stretch_scale, stretch_sign) = f.scroll_stretch(id(2));
            let accent = self.active_seed_color();

            let entries = self.live_wallpapers.clone();
            f.within(content, |f| {
                f.with_edge_stretch(content, false, stretch_scale, stretch_sign, |f| {
                    for (idx, entry) in entries.iter().enumerate() {
                        let col = idx % cols;
                        let row = idx / cols;
                        let card = Rect {
                            x: content.x + pad + col as f32 * (card_w + gap),
                            y: content.y + 14.0 - self.grid_scroll + row as f32 * (card_h + 56.0),
                            width: card_w,
                            height: card_h,
                        };
                        let resp =
                            f.target(id(20 + idx as u64), card, &entry.name, true, Role::Button);
                        paint_live_wallpaper(
                            f,
                            card,
                            &entry.id,
                            now,
                            0.5 + (now as f32 * 0.35 + idx as f32).sin() * 0.14,
                            0.0,
                            self.prefs.dark_theme,
                            accent,
                            &[],
                        );
                        f.mask_rounded_corners(card, 20.0, theme.background);
                        f.state_layer(resp, 20.0, theme.primary);

                        let is_active = matches!(
                            &self.home_wallpaper,
                            WallpaperSource::Live { id } if id == &entry.id
                        ) || matches!(
                            &self.lock_wallpaper,
                            WallpaperSource::Live { id } if id == &entry.id
                        );
                        if is_active {
                            paint_active_check_badge(f, card, theme);
                        }

                        f.styled_text(
                            Rect {
                                x: card.x + 2.0,
                                y: card.y + card_h + 6.0,
                                width: card_w - 4.0,
                                height: 20.0,
                            },
                            &entry.name,
                            theme.text,
                            self.text_style(14.0, 600, 0),
                        );
                        f.styled_text(
                            Rect {
                                x: card.x + 2.0,
                                y: card.y + card_h + 25.0,
                                width: card_w - 4.0,
                                height: 18.0,
                            },
                            &entry.author,
                            theme.on_surface_variant,
                            self.text_style(12.0, 400, 0),
                        );

                        if resp.clicked {
                            self.open_preview(
                                WallpaperSource::Live {
                                    id: entry.id.clone(),
                                },
                                card,
                                false,
                                now,
                                reduced,
                            );
                        }
                    }
                });
            });
            return WallpaperAction::None;
        }

        // 3-column rounded-square grid for OnDevice (12 items) & SolidColors (12 items)
        let indices: Vec<usize> = match category {
            CategoryId::OnDevice => (0..ON_DEVICE_WALLPAPERS.len()).collect(),
            CategoryId::SolidColors => SOLID_COLOR_INDICES.to_vec(),
            CategoryId::LiveWallpapers => unreachable!(),
        };
        let cols = 3usize;
        let gap = 10.0;
        let cell = ((inner_w - gap * (cols as f32 - 1.0)) / cols as f32).max(72.0);
        let rows = indices.len().div_ceil(cols);
        let total_h = 16.0 + rows as f32 * (cell + gap) + 28.0;
        let max_scroll = (total_h - content.height).max(0.0);
        self.grid_scroll = self.grid_scroll.clamp(0.0, max_scroll);
        f.scroll_viewport(id(2), content, &mut self.grid_scroll, max_scroll);
        let (stretch_scale, stretch_sign) = f.scroll_stretch(id(2));

        f.within(content, |f| {
            f.with_edge_stretch(content, false, stretch_scale, stretch_sign, |f| {
                for (slot, &preset_idx) in indices.iter().enumerate() {
                    let col = slot % cols;
                    let row = slot / cols;
                    let tile = Rect {
                        x: content.x + pad + col as f32 * (cell + gap),
                        y: content.y + 14.0 - self.grid_scroll + row as f32 * (cell + gap),
                        width: cell,
                        height: cell,
                    };
                    let item = wallpaper_item(preset_idx);
                    let resp =
                        f.target(id(40 + slot as u64), tile, item.title, true, Role::Button);
                    paint_preset_wallpaper(f, tile, preset_idx, [0.0, 0.0], 1.0);
                    f.mask_rounded_corners(tile, 18.0, theme.background);
                    f.state_layer(resp, 18.0, theme.primary);

                    let active = matches!(self.home_wallpaper, WallpaperSource::Preset(p) if p == preset_idx)
                        || matches!(self.lock_wallpaper, WallpaperSource::Preset(p) if p == preset_idx);
                    if active {
                        paint_active_check_badge(f, tile, theme);
                    }
                    if resp.clicked {
                        self.open_preview(
                            WallpaperSource::Preset(preset_idx),
                            tile,
                            false,
                            now,
                            reduced,
                        );
                    }
                }
            });
        });

        WallpaperAction::None
    }

    // =========================================================================
    // Page 4: MyPhotos (embedded spectre_files::Browser)
    // =========================================================================

    fn ensure_files_browser_picker(&mut self) {
        if !self.files_initialized {
            self.files_browser.set_picker(PickerRequest::Open {
                filter: Filter::Images,
                multiple: false,
            });
            self.files_initialized = true;
        }
    }

    fn paint_my_photos(
        &mut self,
        f: &mut Frame<'_>,
        bounds: Rect,
        theme: Theme,
    ) -> WallpaperAction {
        let now = f.time();
        let reduced = self.is_reduced(f.reduced_motion());
        self.ensure_files_browser_picker();

        let files_theme = FilesAppearance {
            background: theme.background,
            surface: theme.surface_low,
            raised: theme.surface_high,
            text: theme.text,
            muted: theme.on_surface_variant,
            primary: theme.primary,
            selected: theme.primary_container,
            on_primary: theme.on_primary,
            outline: theme.outline_variant,
        };

        let files_action = self.files_browser.show(f, bounds, files_theme);
        match files_action {
            FilesAction::Selected(paths) => {
                if let Some(path) = paths.into_iter().next() {
                    return self.begin_loading_photo(path.to_string_lossy().into_owned(), bounds, now, reduced);
                }
            }
            FilesAction::Open(path) => {
                return self.begin_loading_photo(path.to_string_lossy().into_owned(), bounds, now, reduced);
            }
            FilesAction::Cancelled => {
                self.back(now);
            }
            _ => {}
        }
        WallpaperAction::None
    }

    fn begin_loading_photo(
        &mut self,
        path: String,
        origin_rect: Rect,
        now: f64,
        reduced: bool,
    ) -> WallpaperAction {
        let req_id = self.alloc_request_id();
        self.active_load_request = Some(req_id);
        let name = std::path::Path::new(&path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&path)
            .to_string();
        let mut session = PreviewSession::new(None, origin_rect, false, now);
        session.loading_path = Some(path.clone());
        session.loading_name = Some(name);
        let from = self.page;
        self.back_stack.push(from);
        self.preview = Some(session);
        self.page = WallpaperPage::Preview;
        let dur = self.scaled_dur(ROUTE_PUSH_DURATION, reduced);
        self.route_anim = (dur > 0.0).then_some(RouteAnim {
            from_page: from,
            kind: RouteAnimKind::SharedAxisPush,
            start: now,
            duration: dur,
        });
        WallpaperAction::LoadPhoto {
            request_id: req_id,
            path,
        }
    }

    // =========================================================================
    // Page 5: Preview (ImagePreviewFragment + LivePreviewFragment)
    // =========================================================================

    fn paint_preview(
        &mut self,
        f: &mut Frame<'_>,
        bounds: Rect,
        theme: Theme,
        id_salt: u64,
        is_outgoing: bool,
    ) -> WallpaperAction {
        let now = f.time();
        let reduced = self.is_reduced(f.reduced_motion());
        let id = |offset: u64| ID_PREVIEW ^ id_salt ^ offset;
        let mut action = WallpaperAction::None;

        if self.preview.is_none() {
            self.preview = Some(PreviewSession::new(
                Some(self.home_wallpaper.clone()),
                bounds,
                false,
                now,
            ));
        }

        // Compute chrome fade, Home<->Lock blend, and dialog animation progress
        let chrome_dur = self.scaled_dur(CHROME_FADE_DURATION, reduced);
        let tab_dur = self.scaled_dur(TAB_CROSSFADE_DURATION, reduced);
        let dialog_dur = self.scaled_dur(DIALOG_DURATION, reduced);

        let (
            chrome_alpha,
            lock_blend,
            dialog_t,
            info_open,
            dialog_open,
            is_live,
            has_source,
            zoom_val,
            parallax_on,
            applying,
        ) = {
            let p = self.preview.as_mut().expect("preview session");
            let target_chrome = if p.chrome_visible { 1.0 } else { 0.0 };
            if chrome_dur <= 0.0 {
                p.chrome_alpha = target_chrome;
            } else {
                let raw = ((now - p.chrome_start) / chrome_dur).clamp(0.0, 1.0) as f32;
                p.chrome_alpha =
                    p.chrome_from + (target_chrome - p.chrome_from) * Easing::Standard.sample(raw);
                if raw < 1.0 {
                    f.continuous(bounds);
                }
            }

            let target_lock = if p.lock_tab { 1.0 } else { 0.0 };
            if tab_dur <= 0.0 {
                p.lock_blend = target_lock;
            } else {
                let raw = ((now - p.lock_blend_start) / tab_dur).clamp(0.0, 1.0) as f32;
                p.lock_blend =
                    p.lock_blend_from + (target_lock - p.lock_blend_from) * Easing::Standard.sample(raw);
                if raw < 1.0 {
                    f.continuous(bounds);
                }
            }

            let target_dlg = if p.show_apply_dialog { 1.0 } else { 0.0 };
            if dialog_dur <= 0.0 {
                p.dialog_open_t = target_dlg;
            } else {
                let raw = ((now - p.dialog_start) / dialog_dur).clamp(0.0, 1.0) as f32;
                p.dialog_open_t = p.dialog_from
                    + (target_dlg - p.dialog_from) * Easing::EmphasizedDecelerate.sample(raw);
                if raw < 1.0 {
                    f.continuous(bounds);
                }
            }

            (
                p.chrome_alpha,
                p.lock_blend,
                p.dialog_open_t,
                p.info_sheet.open,
                p.show_apply_dialog,
                p.source.as_ref().is_some_and(WallpaperSource::is_live),
                p.source.is_some(),
                p.crop.zoom,
                p.parallax,
                p.applying,
            )
        };

        let top_bar_h = 64.0;
        let top_bar_rect = Rect {
            x: bounds.x,
            y: bounds.y + 8.0,
            width: bounds.width,
            height: top_bar_h,
        };
        let bottom_bar_rect = Rect {
            x: bounds.x + 16.0,
            y: bounds.y + bounds.height - 70.0,
            width: (bounds.width - 32.0).max(160.0),
            height: 52.0,
        };

        let modal_blocked = info_open || dialog_open || is_outgoing;
        let pointer_on_chrome = chrome_alpha > 0.5
            && f.input().pointer.is_some_and(|pt| {
                top_bar_rect.contains(pt) || (has_source && bottom_bar_rect.contains(pt))
            });

        // 1. Update interactive canvas physics (CropViewportState or Live parallax/ripples)
        let motion_pref = if reduced {
            MotionPreference::Reduced
        } else {
            MotionPreference::Full
        };
        let anim_scale = self.prefs.anim_scale;

        if !modal_blocked && has_source {
            let mut canvas_input = f.input();
            if pointer_on_chrome {
                canvas_input.pressed = false;
                canvas_input.released = false;
                canvas_input.pointer = None;
                canvas_input.pinch_scale = 1.0;
                canvas_input.touch_count = 0;
            }
            if is_live {
                let p = self.preview.as_mut().unwrap();
                if canvas_input.pressed
                    && let Some(pt) = canvas_input.pointer
                    && bounds.contains(pt)
                {
                    p.live_dragging = true;
                    p.live_drag_origin = pt;
                    p.live_drag_start_x = p.live_state.target_x_offset;
                    p.live_moved = false;
                }
                if p.live_dragging
                    && let Some(pt) = canvas_input.pointer
                {
                    let dx = pt[0] - p.live_drag_origin[0];
                    let dy = pt[1] - p.live_drag_origin[1];
                    if dx.hypot(dy) > 8.0 {
                        p.live_moved = true;
                        let target_x =
                            (p.live_drag_start_x - dx / bounds.width.max(120.0)).clamp(0.0, 1.0);
                        p.live_state.target_x_offset = target_x;
                    }
                }
                if canvas_input.released && p.live_dragging {
                    let pt = canvas_input.pointer.unwrap_or(p.live_drag_origin);
                    let was_tap = !p.live_moved && bounds.contains(pt);
                    p.live_dragging = false;
                    if was_tap {
                        let nx = ((pt[0] - bounds.x) / bounds.width.max(1.0)).clamp(0.0, 1.0);
                        let ny = ((pt[1] - bounds.y) / bounds.height.max(1.0)).clamp(0.0, 1.0);
                        p.live_state.add_tap([nx, ny], now);
                        p.chrome_visible = !p.chrome_visible;
                        p.chrome_from = p.chrome_alpha;
                        p.chrome_start = now;
                    }
                }
                if canvas_input.cancelled || canvas_input.blurred {
                    p.live_dragging = false;
                }
                p.live_state.step(now, reduced);
                if !reduced {
                    f.continuous(bounds);
                }
            } else {
                let (img_w, img_h) = {
                    let p = self.preview.as_ref().unwrap();
                    match p.source.as_ref() {
                        Some(WallpaperSource::Photo { image, .. }) => {
                            (image.width(), image.height())
                        }
                        _ => (1440, 2560),
                    }
                };
                let p = self.preview.as_mut().unwrap();
                let update =
                    p.crop
                        .update(canvas_input, bounds, img_w, img_h, motion_pref, anim_scale);
                if update.animating {
                    f.continuous(bounds);
                }
                if update.tapped {
                    p.chrome_visible = !p.chrome_visible;
                    p.chrome_from = p.chrome_alpha;
                    p.chrome_start = now;
                    if chrome_dur > 0.0 {
                        f.continuous(bounds);
                    }
                }
            }
        }

        // 2. Paint full-screen preview wallpaper (Photo with CropViewportState, Preset, Live, or Loading)
        let accent = self.active_seed_color();
        {
            let p = self.preview.as_ref().unwrap();
            match p.source.as_ref() {
                Some(WallpaperSource::Photo { image, .. }) => {
                    let aspect = (bounds.width / bounds.height.max(1.0)).max(0.1);
                    let uv = p.crop.visible_uv(image.width(), image.height(), aspect);
                    paint_cropped_image(f, bounds, image, uv);
                }
                Some(WallpaperSource::Preset(idx)) => {
                    let pan = [
                        (p.crop.center[0] - 0.5) + (p.parallax_preview_x - 0.5) * 0.25,
                        p.crop.center[1] - 0.5,
                    ];
                    paint_preset_wallpaper(f, bounds, *idx, pan, p.crop.zoom);
                }
                Some(WallpaperSource::Live { id: live_id }) => {
                    paint_live_wallpaper(
                        f,
                        bounds,
                        live_id,
                        now,
                        p.live_state.x_offset,
                        p.live_state.zoom_out,
                        self.prefs.dark_theme,
                        accent,
                        &p.live_state.tap_ripples,
                    );
                }
                None => {
                    f.paint_rect(bounds, 0.0, Color(14, 15, 20, 255));
                    if let Some(ref err) = p.error {
                        f.styled_text(
                            bounds.inset(24.0),
                            &format!("Could not load image\n{err}"),
                            Color(240, 200, 200, 255),
                            self.text_style(15.0, 500, 1),
                        );
                    } else {
                        let spinner = Rect {
                            x: bounds.x + bounds.width * 0.5 - 22.0,
                            y: bounds.y + bounds.height * 0.5 - 40.0,
                            width: 44.0,
                            height: 44.0,
                        };
                        let angle = (now as f32 * 4.5) % std::f32::consts::TAU;
                        f.paint_arc(spinner, angle, 3.8, 4.0, theme.primary);
                        if !reduced {
                            f.continuous(bounds);
                        }
                        let msg = p
                            .loading_name
                            .as_deref()
                            .map(|n| format!("Loading {n}…"))
                            .unwrap_or_else(|| "Loading photo…".into());
                        f.styled_text(
                            Rect {
                                x: bounds.x + 24.0,
                                y: spinner.y + 56.0,
                                width: bounds.width - 48.0,
                                height: 28.0,
                            },
                            &msg,
                            Color(240, 240, 245, 230),
                            self.text_style(14.0, 500, 1),
                        );
                    }
                }
            }
        }

        // 3. Smooth Home <-> Lock screen preview overlay crossfade (fades out in unobstructed fullscreen)
        if has_source && chrome_alpha > 0.02 {
            let home_alpha = (1.0 - lock_blend) * chrome_alpha;
            let lock_alpha = lock_blend * chrome_alpha;
            if home_alpha > 0.02 {
                self.paint_screen_overlay(f, bounds, false, theme, home_alpha);
            }
            if lock_alpha > 0.02 {
                self.paint_screen_overlay(f, bounds, true, theme, lock_alpha);
            }
        }

        // 4. Sliding/fading Top Chrome bar (Back, Home/Lock segmented tabs, Info, Set wallpaper ✓)
        if chrome_alpha > 0.02 {
            let slide_y = -24.0 * (1.0 - chrome_alpha);
            f.without_input(modal_blocked || chrome_alpha < 0.5, |f| {
                f.push_layer(bounds, chrome_alpha);
                f.push_transform([bounds.x, bounds.y], [0.0, slide_y], [1.0, 1.0], 0.0);

                // Soft legibility scrim behind top bar
                f.paint_rect(
                    Rect {
                        x: bounds.x,
                        y: bounds.y,
                        width: bounds.width,
                        height: 86.0,
                    },
                    0.0,
                    Color(0, 0, 0, 115),
                );

                // Back button
                let back_r = Rect {
                    x: top_bar_rect.x + 12.0,
                    y: top_bar_rect.y + 8.0,
                    width: 44.0,
                    height: 44.0,
                };
                if paint_circle_icon_btn(
                    f,
                    id(10),
                    back_r,
                    "Back",
                    MaterialIcon::ArrowBack,
                    Color(20, 22, 28, 170),
                    Color(255, 255, 255, 255),
                ) {
                    self.back(now);
                }

                // Segmented Home / Lock tabs pill
                let pill_w = (bounds.width - 216.0).clamp(146.0, 210.0);
                let pill_r = Rect {
                    x: bounds.x + (bounds.width - pill_w) * 0.5 - 12.0,
                    y: top_bar_rect.y + 10.0,
                    width: pill_w,
                    height: 40.0,
                };
                f.paint_rect(pill_r, 20.0, Color(20, 22, 28, 185));
                let half_w = pill_w * 0.5;
                let indicator = Rect {
                    x: pill_r.x + 3.0 + (half_w - 3.0) * lock_blend,
                    y: pill_r.y + 3.0,
                    width: half_w - 3.0,
                    height: pill_r.height - 6.0,
                };
                f.paint_rect(indicator, 17.0, theme.primary_container);

                for (i, (is_lock, title)) in [(false, "Home"), (true, "Lock")].into_iter().enumerate()
                {
                    let tab_r = Rect {
                        x: pill_r.x + i as f32 * half_w,
                        y: pill_r.y,
                        width: half_w,
                        height: pill_r.height,
                    };
                    let resp = f.target(
                        id(12 + i as u64),
                        tab_r,
                        if is_lock { "Lock screen" } else { "Home screen" },
                        true,
                        Role::Tab,
                    );
                    let active_t = if is_lock { lock_blend } else { 1.0 - lock_blend };
                    let ink = Color(235, 238, 244, 230).mix(theme.on_primary_container, active_t);
                    f.styled_text(tab_r, title, ink, self.text_style(13.0, 600, 1));
                    if resp.clicked
                        && let Some(ref mut p) = self.preview
                        && p.lock_tab != is_lock
                    {
                        p.lock_tab = is_lock;
                        p.lock_blend_from = p.lock_blend;
                        p.lock_blend_start = now;
                    }
                }

                // Info button
                let info_r = Rect {
                    x: top_bar_rect.x + top_bar_rect.width - 108.0,
                    y: top_bar_rect.y + 8.0,
                    width: 44.0,
                    height: 44.0,
                };
                let info_resp = f.target(id(15), info_r, "Wallpaper info", has_source, Role::Button);
                f.paint_rect(info_r, 22.0, Color(20, 22, 28, 170));
                f.state_layer(info_resp, 22.0, Color(255, 255, 255, 255));
                f.paint_system_icon(info_r.inset(11.0), SystemIcon::Info, Color(255, 255, 255, 255));
                if info_resp.clicked
                    && let Some(ref mut p) = self.preview
                {
                    p.info_sheet.open = !p.info_sheet.open;
                }

                // Set wallpaper checkmark button
                let set_r = Rect {
                    x: top_bar_rect.x + top_bar_rect.width - 56.0,
                    y: top_bar_rect.y + 8.0,
                    width: 44.0,
                    height: 44.0,
                };
                if paint_circle_icon_btn(
                    f,
                    id(16),
                    set_r,
                    "Set wallpaper",
                    MaterialIcon::Check,
                    if has_source {
                        theme.primary
                    } else {
                        Color(80, 80, 90, 140)
                    },
                    theme.on_primary,
                ) && has_source
                    && !applying
                {
                    self.set_preview_dialog_open(true, now);
                }

                f.pop_transform();

                // 5. Bottom floating controls bar (zoom - / 1.0x / + and Parallax toggle, or Live hint)
                if has_source {
                    let bot_slide = 28.0 * (1.0 - chrome_alpha);
                    f.push_transform([bounds.x, bounds.y], [0.0, bot_slide], [1.0, 1.0], 0.0);
                    f.paint_rect(bottom_bar_rect, 26.0, Color(18, 20, 26, 205));
                    if is_live {
                        f.styled_text(
                            bottom_bar_rect,
                            "Tap to pulse · Drag to preview parallax",
                            Color(240, 242, 248, 235),
                            self.text_style(12.5, 500, 1),
                        );
                    } else {
                        // Zoom controls for desktop & fine adjustment
                        let z_out = Rect {
                            x: bottom_bar_rect.x + 8.0,
                            y: bottom_bar_rect.y + 8.0,
                            width: 36.0,
                            height: 36.0,
                        };
                        let z_reset = Rect {
                            x: z_out.x + 40.0,
                            y: bottom_bar_rect.y + 8.0,
                            width: 54.0,
                            height: 36.0,
                        };
                        let z_in = Rect {
                            x: z_reset.x + 58.0,
                            y: bottom_bar_rect.y + 8.0,
                            width: 36.0,
                            height: 36.0,
                        };
                        let center_pt = [
                            bounds.x + bounds.width * 0.5,
                            bounds.y + bounds.height * 0.5,
                        ];
                        let (img_w, img_h) = match self.preview.as_ref().and_then(|p| p.source.as_ref()) {
                            Some(WallpaperSource::Photo { image, .. }) => {
                                (image.width(), image.height())
                            }
                            _ => (1440, 2560),
                        };
                        if paint_pill_text_btn(
                            f,
                            id(20),
                            z_out,
                            "−",
                            "Zoom out",
                            Color(255, 255, 255, 28),
                            Color(255, 255, 255, 255),
                        ) && let Some(ref mut p) = self.preview
                        {
                            p.crop.zoom_at(0.8, center_pt, bounds, img_w, img_h);
                        }
                        if paint_pill_text_btn(
                            f,
                            id(21),
                            z_reset,
                            &format!("{zoom_val:.1}×"),
                            "Reset zoom",
                            Color(255, 255, 255, 18),
                            Color(245, 245, 250, 240),
                        ) && let Some(ref mut p) = self.preview
                        {
                            p.crop.reset();
                        }
                        if paint_pill_text_btn(
                            f,
                            id(22),
                            z_in,
                            "+",
                            "Zoom in",
                            Color(255, 255, 255, 28),
                            Color(255, 255, 255, 255),
                        ) && let Some(ref mut p) = self.preview
                        {
                            p.crop.zoom_at(1.25, center_pt, bounds, img_w, img_h);
                        }

                        // Parallax toggle chip
                        let para_r = Rect {
                            x: bottom_bar_rect.x + bottom_bar_rect.width - 118.0,
                            y: bottom_bar_rect.y + 8.0,
                            width: 110.0,
                            height: 36.0,
                        };
                        let para_label = if parallax_on {
                            "Parallax: On"
                        } else {
                            "Parallax: Off"
                        };
                        if paint_pill_text_btn(
                            f,
                            id(23),
                            para_r,
                            para_label,
                            "Toggle parallax",
                            if parallax_on {
                                theme.primary_container
                            } else {
                                Color(255, 255, 255, 22)
                            },
                            if parallax_on {
                                theme.on_primary_container
                            } else {
                                Color(235, 238, 244, 230)
                            },
                        ) && let Some(ref mut p) = self.preview
                        {
                            p.parallax = !p.parallax;
                        }
                    }
                    f.pop_transform();
                }

                f.pop_layer();
            });
        }

        // 6. Spring-driven Info Bottom Sheet (OverlayKind::BottomSheet)
        if !is_outgoing && has_source {
            let (title, collection, author, details, seeds) = self.preview_info_metadata();
            let sheet_h = 254.0_f32.min(bounds.height * 0.56);
            let sheet_rect = Rect {
                x: bounds.x,
                y: bounds.y + bounds.height - sheet_h,
                width: bounds.width,
                height: sheet_h,
            };
            let font_style = self.prefs.font_style;
            if let Some(ref mut preview) = self.preview {
                let mut sheet_state = preview.info_sheet.clone();
                f.overlay(id(40), &mut sheet_state, sheet_rect, true, |f, open| {
                    f.paint_asym_rect(sheet_rect, 28.0, 0.0, theme.surface_high);
                    // Drag handle
                    f.paint_rect(
                        Rect {
                            x: sheet_rect.x + sheet_rect.width * 0.5 - 20.0,
                            y: sheet_rect.y + 10.0,
                            width: 40.0,
                            height: 4.0,
                        },
                        2.0,
                        theme.outline_variant,
                    );
                    let tx = sheet_rect.x + 24.0;
                    let tw = (sheet_rect.width - 48.0).max(120.0);
                    f.styled_text(
                        Rect {
                            x: tx,
                            y: sheet_rect.y + 28.0,
                            width: tw - 44.0,
                            height: 28.0,
                        },
                        &title,
                        theme.text,
                        customize_font(
                            TextStyle {
                                size: 20.0,
                                weight: 600,
                                ..TextStyle::default()
                            },
                            font_style,
                        ),
                    );
                    let close_r = Rect {
                        x: sheet_rect.x + sheet_rect.width - 52.0,
                        y: sheet_rect.y + 22.0,
                        width: 36.0,
                        height: 36.0,
                    };
                    if paint_circle_icon_btn(
                        f,
                        id(41),
                        close_r,
                        "Close info",
                        MaterialIcon::Close,
                        theme.surface_highest,
                        theme.text,
                    ) {
                        *open = false;
                    }
                    f.styled_text(
                        Rect {
                            x: tx,
                            y: sheet_rect.y + 60.0,
                            width: tw,
                            height: 20.0,
                        },
                        &format!("{collection}  ·  {author}"),
                        theme.on_surface_variant,
                        TextStyle {
                            size: 13.5,
                            weight: 500,
                            ..TextStyle::default()
                        },
                    );
                    f.styled_text(
                        Rect {
                            x: tx,
                            y: sheet_rect.y + 88.0,
                            width: tw,
                            height: 22.0,
                        },
                        &details,
                        theme.text,
                        TextStyle {
                            size: 13.0,
                            weight: 400,
                            ..TextStyle::default()
                        },
                    );
                    f.styled_text(
                        Rect {
                            x: tx,
                            y: sheet_rect.y + 124.0,
                            width: tw,
                            height: 18.0,
                        },
                        "Extracted Monet seeds",
                        theme.on_surface_variant,
                        TextStyle {
                            size: 12.0,
                            weight: 600,
                            ..TextStyle::default()
                        },
                    );
                    for (ci, &seed) in seeds.iter().take(4).enumerate() {
                        let chip = Rect {
                            x: tx + ci as f32 * 48.0,
                            y: sheet_rect.y + 150.0,
                            width: 36.0,
                            height: 36.0,
                        };
                        f.paint_rect(chip, 18.0, seed);
                    }
                });
                preview.info_sheet = sheet_state;
            }
        }

        // 7. Animated "Set wallpaper on" modal dialog
        if !is_outgoing && dialog_t > 0.01 {
            let scrim_a = (150.0 * dialog_t).round() as u8;
            f.paint_rect(bounds, 0.0, Color(0, 0, 0, scrim_a));
            let dlg_w = (bounds.width - 48.0).clamp(240.0, 340.0);
            let dlg_h = 286.0;
            let dlg_rect = Rect {
                x: bounds.x + (bounds.width - dlg_w) * 0.5,
                y: bounds.y + (bounds.height - dlg_h) * 0.5,
                width: dlg_w,
                height: dlg_h,
            };
            let scale = 0.92 + 0.08 * dialog_t;
            f.push_layer(bounds, dialog_t);
            f.push_transform(
                [
                    dlg_rect.x + dlg_rect.width * 0.5,
                    dlg_rect.y + dlg_rect.height * 0.5,
                ],
                [0.0, 0.0],
                [scale, scale],
                0.0,
            );
            f.paint_rect(dlg_rect, 28.0, theme.surface_high);
            f.styled_text(
                Rect {
                    x: dlg_rect.x + 24.0,
                    y: dlg_rect.y + 22.0,
                    width: dlg_rect.width - 48.0,
                    height: 28.0,
                },
                "Set wallpaper on",
                theme.text,
                self.text_style(20.0, 600, 0),
            );

            let choices = [
                (DestinationChoice::Home, "Home screen"),
                (DestinationChoice::Lock, "Lock screen"),
                (DestinationChoice::Both, "Home and lock screens"),
            ];
            for (ci, (dest, title)) in choices.into_iter().enumerate() {
                let btn = Rect {
                    x: dlg_rect.x + 18.0,
                    y: dlg_rect.y + 66.0 + ci as f32 * 52.0,
                    width: dlg_rect.width - 36.0,
                    height: 44.0,
                };
                let resp = f.target(id(60 + ci as u64), btn, title, dialog_open, Role::Button);
                let is_pref = self
                    .preview
                    .as_ref()
                    .and_then(|p| p.preferred_destination)
                    == Some(dest);
                f.paint_rect(
                    btn,
                    22.0,
                    if is_pref {
                        theme.primary_container
                    } else {
                        theme.surface_highest
                    },
                );
                let ink = if is_pref {
                    theme.on_primary_container
                } else {
                    theme.text
                };
                f.state_layer(resp, 22.0, theme.primary);
                f.styled_text(btn, title, ink, self.text_style(14.5, 500, 1));
                if resp.clicked {
                    action = self.trigger_apply_wallpaper(dest, bounds, now);
                }
            }

            let cancel_r = Rect {
                x: dlg_rect.x + dlg_rect.width - 104.0,
                y: dlg_rect.y + dlg_rect.height - 52.0,
                width: 86.0,
                height: 36.0,
            };
            let cancel_resp = f.target(id(65), cancel_r, "Cancel", dialog_open, Role::Button);
            f.state_layer(cancel_resp, 18.0, theme.primary);
            f.styled_text(cancel_r, "Cancel", theme.primary, self.text_style(14.0, 600, 1));
            if cancel_resp.clicked {
                self.set_preview_dialog_open(false, now);
            }

            f.pop_transform();
            f.pop_layer();
        }

        action
    }

    fn trigger_apply_wallpaper(
        &mut self,
        destination: DestinationChoice,
        viewport: Rect,
        now: f64,
    ) -> WallpaperAction {
        let req_id = self.alloc_request_id();
        self.set_preview_dialog_open(false, now);
        let Some(ref mut preview) = self.preview else {
            return WallpaperAction::None;
        };
        let Some(source) = preview.source.clone() else {
            return WallpaperAction::None;
        };
        let parallax = preview.parallax;
        let aspect = (viewport.width / viewport.height.max(1.0)).max(0.1);
        let crop_spec = match &source {
            WallpaperSource::Photo { image, .. } => {
                let uv = preview.crop.visible_uv(image.width(), image.height(), aspect);
                CropSpec::from_uv(uv)
            }
            _ => CropSpec::default(),
        };

        if self.local_demo_mode {
            self.commit_preview_locally(destination, now);
            self.show_toast(format!("Wallpaper set on {}", destination.label()), now);
        } else {
            preview.applying = true;
            self.active_apply_request = Some(req_id);
        }

        match source {
            WallpaperSource::Preset(index) => WallpaperAction::ApplyPreset {
                request_id: req_id,
                index,
                destination,
            },
            WallpaperSource::Photo { path, .. } => WallpaperAction::ApplyPhoto {
                request_id: req_id,
                path,
                destination,
                crop: crop_spec,
                parallax,
            },
            WallpaperSource::Live { id } => WallpaperAction::ApplyLive {
                request_id: req_id,
                id,
                destination,
            },
        }
    }

    fn preview_info_metadata(&self) -> (String, String, String, String, Vec<Color>) {
        let Some(ref preview) = self.preview else {
            return (
                "Wallpaper".into(),
                "SpectreOS".into(),
                "SpectreOS".into(),
                String::new(),
                vec![GOOGLE_BLUE],
            );
        };
        match preview.source.as_ref() {
            Some(WallpaperSource::Preset(idx)) => {
                let item = wallpaper_item(*idx);
                (
                    item.title.into(),
                    item.collection.into(),
                    item.author.into(),
                    format!("{} · Zoom {:.1}×", item.subtitle, preview.crop.zoom),
                    item.seeds.to_vec(),
                )
            }
            Some(WallpaperSource::Photo {
                name,
                image,
                colors,
                ..
            }) => (
                name.clone(),
                "My photos".into(),
                "Local storage".into(),
                format!(
                    "{} × {} px · Crop {:.1}× · Parallax {}",
                    image.width(),
                    image.height(),
                    preview.crop.zoom,
                    if preview.parallax { "On" } else { "Off" }
                ),
                colors.seeds.clone(),
            ),
            Some(WallpaperSource::Live { id }) => {
                let entry = self.live_wallpapers.iter().find(|e| &e.id == id);
                let (name, author, caps) = match entry {
                    Some(e) => (
                        e.name.clone(),
                        e.author.clone(),
                        format!(
                            "Live engine · Lock: {} · Ambient: {}",
                            if e.supports_lock { "Yes" } else { "No" },
                            if e.supports_ambient { "Yes" } else { "No" }
                        ),
                    ),
                    None => (id.clone(), "SpectreOS".into(), "Live wallpaper engine".into()),
                };
                (
                    name,
                    "Live wallpapers".into(),
                    author,
                    caps,
                    wallpaper_colors_for_live(id).seeds,
                )
            }
            None => (
                "Loading…".into(),
                "My photos".into(),
                "Local storage".into(),
                String::new(),
                vec![GOOGLE_BLUE],
            ),
        }
    }

    // =========================================================================
    // Page 6: AppGrid (matches 09-wallpaper-app-grid.png)
    // =========================================================================

    fn paint_app_grid(
        &mut self,
        f: &mut Frame<'_>,
        bounds: Rect,
        theme: Theme,
        id_salt: u64,
    ) -> WallpaperAction {
        let now = f.time();
        let reduced = self.is_reduced(f.reduced_motion());
        let id = |offset: u64| ID_APPGRID ^ id_salt ^ offset;
        let mut action = WallpaperAction::None;

        let content = self.paint_subpage_top_bar(f, id(1), bounds, "App grid", theme, now);
        let strip_h = 136.0;
        let preview_area = Rect {
            x: content.x,
            y: content.y + 12.0,
            width: content.width,
            height: (content.height - strip_h - 28.0).max(180.0),
        };
        let ph = preview_area.height.min(460.0);
        let pw = (ph * 0.50).min(content.width - 64.0).max(140.0);
        let preview_rect = Rect {
            x: preview_area.x + (preview_area.width - pw) * 0.5,
            y: preview_area.y + (preview_area.height - ph) * 0.5,
            width: pw,
            height: ph,
        };

        // Animated icon reflow factor (0.0 -> 1.0 over 240ms)
        let reflow_dur = self.scaled_dur(0.24, reduced);
        let reflow_t = if reflow_dur <= 0.0 {
            1.0
        } else {
            let p = ((now - self.grid_reflow_start) / reflow_dur).clamp(0.0, 1.0) as f32;
            if p < 1.0 {
                f.continuous(preview_rect);
            }
            Easing::EmphasizedDecelerate.sample(p)
        };

        let accent = self.active_seed_color();
        self.paint_wallpaper_source_in_card(
            f,
            preview_rect,
            &self.home_wallpaper,
            now,
            theme,
            accent,
            0.5,
        );
        self.paint_home_grid_reflow(f, preview_rect, theme, reflow_t);
        f.mask_rounded_corners(preview_rect, 22.0, theme.background);

        // Horizontal grid selector tiles
        let strip_rect = Rect {
            x: content.x + 12.0,
            y: content.y + content.height - strip_h,
            width: (content.width - 24.0).max(160.0),
            height: strip_h,
        };
        let tile_sz = 82.0;
        let tile_gap = 12.0;
        let total_w = GRIDS.len() as f32 * (tile_sz + tile_gap) + 8.0;
        let max_scroll = (total_w - strip_rect.width).max(0.0);
        self.app_grid_strip_scroll = self.app_grid_strip_scroll.clamp(0.0, max_scroll);
        f.scroll_viewport_horizontal(id(2), strip_rect, &mut self.app_grid_strip_scroll, max_scroll);

        f.within(strip_rect, |f| {
            for (idx, &(label, cols, rows)) in GRIDS.iter().enumerate() {
                let tile = Rect {
                    x: strip_rect.x + 4.0 + idx as f32 * (tile_sz + tile_gap)
                        - self.app_grid_strip_scroll,
                    y: strip_rect.y + 8.0,
                    width: tile_sz,
                    height: tile_sz,
                };
                let selected = self.prefs.grid_idx == idx;
                let resp = f.target(id(20 + idx as u64), tile, label, true, Role::Radio);
                f.paint_rect(tile, 20.0, theme.surface_low);
                f.state_layer(resp, 20.0, theme.primary);

                // Dot matrix illustration matching 09-wallpaper-app-grid.png
                let inner = tile.inset(14.0);
                let cw = inner.width / cols as f32;
                let ch = inner.height / rows as f32;
                let dot = (cw.min(ch) * 0.62).clamp(4.0, 14.0);
                let dot_color = if selected {
                    theme.text
                } else {
                    theme.on_surface_variant
                };
                for r in 0..rows {
                    for c in 0..cols {
                        f.paint_rect(
                            Rect {
                                x: inner.x + c as f32 * cw + (cw - dot) * 0.5,
                                y: inner.y + r as f32 * ch + (ch - dot) * 0.5,
                                width: dot,
                                height: dot,
                            },
                            dot * 0.5,
                            dot_color,
                        );
                    }
                }

                // Centered circular primary checkmark badge on active grid
                let check_s =
                    f.spatial(id(20 + idx as u64), 4, f32::from(selected), f32::from(selected));
                if check_s > 0.02 {
                    let cd = 30.0 * check_s.clamp(0.0, 1.12);
                    let badge = Rect {
                        x: tile.x + (tile.width - cd) * 0.5,
                        y: tile.y + (tile.height - cd) * 0.5,
                        width: cd,
                        height: cd,
                    };
                    f.paint_rect(badge, cd * 0.5, theme.primary);
                    if cd > 12.0 {
                        f.paint_material_icon(badge.inset(cd * 0.22), MaterialIcon::Check, theme.on_primary);
                    }
                }

                f.styled_text(
                    Rect {
                        x: tile.x,
                        y: tile.y + tile_sz + 6.0,
                        width: tile_sz,
                        height: 22.0,
                    },
                    label,
                    if selected {
                        theme.text
                    } else {
                        theme.on_surface_variant
                    },
                    self.text_style(13.0, if selected { 600 } else { 500 }, 1),
                );

                if resp.clicked && self.prefs.grid_idx != idx {
                    self.grid_reflow_from = self.prefs.grid_dims();
                    self.grid_reflow_start = now;
                    self.prefs.grid_idx = idx;
                    action = WallpaperAction::SavePrefs(self.prefs.clone());
                }
            }
        });

        action
    }

    fn paint_home_grid_reflow(
        &self,
        f: &mut Frame<'_>,
        b: Rect,
        theme: Theme,
        t: f32,
    ) {
        let (fc, fr) = self.grid_reflow_from;
        let (tc, tr) = self.prefs.grid_dims();
        let cols_f = fc as f32 + (tc as f32 - fc as f32) * t;
        let rows_f = fr as f32 + (tr as f32 - fr as f32) * t;
        let cols = tc.max(1);
        let cw = b.width / cols_f.max(1.0);
        let ch = (b.height * 0.62) / rows_f.max(1.0);
        let icon_sz = (cw.min(ch) * 0.58).clamp(14.0, 38.0);
        let shape_r = icon_shape_radius(self.prefs.icon_shape, icon_sz);

        let demo_icons = [
            SystemIcon::Settings,
            SystemIcon::Camera,
            SystemIcon::Alarm,
            SystemIcon::Search,
            SystemIcon::Palette,
            SystemIcon::Flashlight,
            SystemIcon::MusicNote,
            SystemIcon::Display,
            SystemIcon::Storage,
            SystemIcon::Battery,
        ];
        let count = (cols * 2).min(demo_icons.len());
        for (i, &icon) in demo_icons.iter().take(count).enumerate() {
            let col = i % cols;
            let row = i / cols;
            let x = b.x + (col as f32 + 0.5) * (b.width / cols as f32) - icon_sz * 0.5;
            let y = b.y + b.height * 0.86 - (row as f32 + 1.0) * ch + (ch - icon_sz) * 0.5;
            let rect = Rect {
                x,
                y,
                width: icon_sz,
                height: icon_sz,
            };
            let (bg, fg) = if self.prefs.themed_icons {
                (theme.primary_container, theme.on_primary_container)
            } else {
                let vivid = [
                    Color(0x3B, 0x7A, 0xED, 255),
                    Color(0x2E, 0x9C, 0x62, 255),
                    Color(0xD9, 0x5B, 0x38, 255),
                    Color(0x8A, 0x58, 0xC4, 255),
                    Color(0xD4, 0x8A, 0x1E, 255),
                ][i % 5];
                (vivid, Color(255, 255, 255, 255))
            };
            f.paint_rect(rect, shape_r, bg);
            f.paint_system_icon(rect.inset(icon_sz * 0.24), icon, fg);
        }

        // Gesture pill bar
        f.paint_rect(
            Rect {
                x: b.x + b.width * 0.32,
                y: b.y + b.height - 9.0,
                width: b.width * 0.36,
                height: 3.0,
            },
            1.5,
            Color(255, 255, 255, 210),
        );
    }

    // =========================================================================
    // Page 7: Shortcuts (matches 12-wallpaper-shortcuts.png)
    // =========================================================================

    fn paint_shortcuts(
        &mut self,
        f: &mut Frame<'_>,
        bounds: Rect,
        theme: Theme,
        id_salt: u64,
    ) -> WallpaperAction {
        let now = f.time();
        let reduced = self.is_reduced(f.reduced_motion());
        let id = |offset: u64| ID_SHORTCUTS ^ id_salt ^ offset;
        let mut action = WallpaperAction::None;

        let content = self.paint_subpage_top_bar(f, id(1), bounds, "Shortcuts", theme, now);
        let sheet_h = 206.0;
        let preview_area = Rect {
            x: content.x,
            y: content.y + 10.0,
            width: content.width,
            height: (content.height - sheet_h - 26.0).max(180.0),
        };
        let ph = preview_area.height.min(430.0);
        let pw = (ph * 0.50).min(content.width - 64.0).max(140.0);
        let preview_rect = Rect {
            x: preview_area.x + (preview_area.width - pw) * 0.5,
            y: preview_area.y + (preview_area.height - ph) * 0.5,
            width: pw,
            height: ph,
        };

        let pop_dur = self.scaled_dur(0.24, reduced);
        let pop_scale = if pop_dur <= 0.0 {
            1.0
        } else {
            let p = ((now - self.shortcut_pop_start) / pop_dur).clamp(0.0, 1.0) as f32;
            if p < 1.0 {
                f.continuous(preview_rect);
            }
            1.0 + (p * std::f32::consts::PI).sin() * 0.22
        };

        let accent = self.active_seed_color();
        self.paint_wallpaper_source_in_card(
            f,
            preview_rect,
            &self.lock_wallpaper,
            now,
            theme,
            accent,
            0.5,
        );
        self.paint_screen_overlay(f, preview_rect, true, theme, 1.0);
        // Subtle ring pulse around active edited corner slot
        if pop_scale > 1.01 {
            let s = (preview_rect.width / 160.0).clamp(0.65, 1.8);
            let d = 24.0 * s * pop_scale;
            let cx = if self.shortcut_slot == 0 {
                preview_rect.x + 24.0 * s
            } else {
                preview_rect.x + preview_rect.width - 24.0 * s
            };
            let cy = preview_rect.y + preview_rect.height - 26.0 * s;
            f.paint_arc(
                Rect {
                    x: cx - d * 0.65,
                    y: cy - d * 0.65,
                    width: d * 1.3,
                    height: d * 1.3,
                },
                0.0,
                std::f32::consts::TAU,
                2.0,
                theme.primary.opacity(0.85),
            );
        }
        f.mask_rounded_corners(preview_rect, 22.0, theme.background);

        // Rounded picker card matching 12-wallpaper-shortcuts.png
        let card = Rect {
            x: content.x + 16.0,
            y: content.y + content.height - sheet_h - 10.0,
            width: (content.width - 32.0).max(200.0),
            height: sheet_h,
        };
        f.paint_rect(card, 28.0, theme.surface_low);

        // Segmented Left / Right pills
        let seg_w = ((card.width - 40.0) * 0.5).clamp(100.0, 148.0);
        let seg_start_x = card.x + (card.width - seg_w * 2.0 - 8.0) * 0.5;
        for (slot, label) in [(0usize, "Left shortcut"), (1usize, "Right shortcut")] {
            let r = Rect {
                x: seg_start_x + slot as f32 * (seg_w + 8.0),
                y: card.y + 18.0,
                width: seg_w,
                height: 38.0,
            };
            let selected = self.shortcut_slot == slot;
            let t = f.transition(
                id(10 + slot as u64),
                5,
                f32::from(selected),
                f32::from(selected),
                self.scaled_dur(0.18, reduced),
                Easing::Standard,
            );
            let resp = f.target(id(10 + slot as u64), r, label, true, Role::Tab);
            f.paint_rect(r, 14.0, theme.surface_low.mix(theme.primary_container, t));
            f.state_layer(resp, 14.0, theme.primary);
            f.styled_text(
                r,
                label,
                theme.text.mix(theme.on_primary_container, t),
                self.text_style(13.0, 600, 1),
            );
            if resp.clicked {
                self.shortcut_slot = slot;
            }
        }

        // Scrollable shortcut icon tiles
        let strip = Rect {
            x: card.x + 12.0,
            y: card.y + 70.0,
            width: card.width - 24.0,
            height: 122.0,
        };
        let tile_sz = 72.0;
        let tile_gap = 12.0;
        let total_w = SHORTCUTS.len() as f32 * (tile_sz + tile_gap) + 8.0;
        let max_scroll = (total_w - strip.width).max(0.0);
        self.shortcut_strip_scroll = self.shortcut_strip_scroll.clamp(0.0, max_scroll);
        f.scroll_viewport_horizontal(id(2), strip, &mut self.shortcut_strip_scroll, max_scroll);

        let current_choice = self.prefs.lock_shortcuts[self.shortcut_slot];
        f.within(strip, |f| {
            for (idx, &name) in SHORTCUTS.iter().enumerate() {
                let tile = Rect {
                    x: strip.x + 4.0 + idx as f32 * (tile_sz + tile_gap)
                        - self.shortcut_strip_scroll,
                    y: strip.y + 6.0,
                    width: tile_sz,
                    height: tile_sz,
                };
                let selected = current_choice == idx;
                let resp = f.target(id(30 + idx as u64), tile, name, true, Role::Radio);
                if selected {
                    f.paint_rect(tile.inset(-2.5), 22.5, theme.primary);
                    f.paint_rect(tile, 20.0, theme.surface_low);
                    f.paint_rect(tile.inset(4.0), 16.0, theme.primary_container);
                } else {
                    f.paint_rect(tile, 20.0, theme.surface_high);
                }
                f.state_layer(resp, 20.0, theme.primary);

                let icon_ink = if selected {
                    theme.on_primary_container
                } else {
                    theme.text
                };
                if let Some(sys_icon) = shortcut_system_icon(idx) {
                    f.paint_system_icon(tile.inset(22.0), sys_icon, icon_ink);
                } else {
                    f.paint_material_icon(tile.inset(22.0), MaterialIcon::Close, icon_ink);
                }

                f.styled_text(
                    Rect {
                        x: tile.x - 4.0,
                        y: tile.y + tile_sz + 6.0,
                        width: tile_sz + 8.0,
                        height: 28.0,
                    },
                    name,
                    if selected {
                        theme.text
                    } else {
                        theme.on_surface_variant
                    },
                    self.text_style(11.5, if selected { 600 } else { 400 }, 1),
                );

                if resp.clicked && self.prefs.lock_shortcuts[self.shortcut_slot] != idx {
                    self.prefs.lock_shortcuts[self.shortcut_slot] = idx;
                    self.shortcut_pop_start = now;
                    action = WallpaperAction::SavePrefs(self.prefs.clone());
                }
            }
        });

        action
    }

    // =========================================================================
    // Page 8: StyleChoice (Icon / Font / Shape)
    // =========================================================================

    fn paint_style_choice(
        &mut self,
        f: &mut Frame<'_>,
        bounds: Rect,
        theme: Theme,
        kind: StyleKind,
        id_salt: u64,
    ) -> WallpaperAction {
        let now = f.time();
        let id = |offset: u64| ID_STYLE ^ id_salt ^ ((kind as u64) << 16) ^ offset;
        let mut action = WallpaperAction::None;

        let content = self.paint_subpage_top_bar(f, id(1), bounds, kind.title(), theme, now);
        let pad = 16.0;
        let inner_w = (content.width - pad * 2.0).max(180.0);

        let choices: &[&str] = match kind {
            StyleKind::Icon => &ICON_STYLES,
            StyleKind::Font => &FONT_STYLES,
            StyleKind::Shape => &ICON_SHAPES,
        };
        let selected_idx = match kind {
            StyleKind::Icon => self.prefs.icon_style,
            StyleKind::Font => self.prefs.font_style,
            StyleKind::Shape => self.prefs.icon_shape,
        };

        let preview_h = 190.0;
        let rows = choices.len().div_ceil(2);
        let total_h = preview_h + 44.0 + rows as f32 * 86.0 + 24.0;
        let max_scroll = (total_h - content.height).max(0.0);
        self.style_scroll = self.style_scroll.clamp(0.0, max_scroll);
        f.scroll_viewport(id(2), content, &mut self.style_scroll, max_scroll);
        let (stretch_scale, stretch_sign) = f.scroll_stretch(id(2));

        f.within(content, |f| {
            f.with_edge_stretch(content, false, stretch_scale, stretch_sign, |f| {
                let mut y = content.y + 14.0 - self.style_scroll;

                // Live preview card demonstrating active Icon / Font / Shape style
                let card = Rect {
                    x: content.x + pad,
                    y,
                    width: inner_w,
                    height: preview_h,
                };
                f.paint_rect(card, 24.0, theme.surface_low);
                match kind {
                    StyleKind::Font => {
                        f.styled_text(
                            Rect {
                                x: card.x + 22.0,
                                y: card.y + 28.0,
                                width: card.width - 44.0,
                                height: 48.0,
                            },
                            "01:15",
                            theme.primary,
                            self.text_style(40.0, 600, 1),
                        );
                        f.styled_text(
                            Rect {
                                x: card.x + 22.0,
                                y: card.y + 92.0,
                                width: card.width - 44.0,
                                height: 30.0,
                            },
                            "Wallpaper & style preview",
                            theme.text,
                            self.text_style(18.0, 500, 1),
                        );
                        f.styled_text(
                            Rect {
                                x: card.x + 22.0,
                                y: card.y + 128.0,
                                width: card.width - 44.0,
                                height: 24.0,
                            },
                            FONT_STYLES[self.prefs.font_style.min(FONT_STYLES.len() - 1)],
                            theme.on_surface_variant,
                            self.text_style(13.5, 400, 1),
                        );
                    }
                    StyleKind::Icon | StyleKind::Shape => {
                        let sample_icons = [
                            SystemIcon::Wifi,
                            SystemIcon::Bluetooth,
                            SystemIcon::Flashlight,
                            SystemIcon::Camera,
                            SystemIcon::Settings,
                        ];
                        let sz = 46.0;
                        let gap = ((card.width - 36.0 - sz * 5.0) / 4.0).clamp(6.0, 20.0);
                        let total_row = sz * 5.0 + gap * 4.0;
                        let sx = card.x + (card.width - total_row) * 0.5;
                        let sy = card.y + (card.height - sz) * 0.5 - 10.0;
                        let rad = icon_shape_radius(self.prefs.icon_shape, sz);
                        for (i, &ic) in sample_icons.iter().enumerate() {
                            let r = Rect {
                                x: sx + i as f32 * (sz + gap),
                                y: sy,
                                width: sz,
                                height: sz,
                            };
                            let filled = self.prefs.icon_style != 1;
                            if filled {
                                f.paint_rect(r, rad, theme.primary_container);
                            } else {
                                f.paint_rect(r, rad, theme.surface_high);
                            }
                            f.paint_system_icon(
                                r.inset(11.0),
                                ic,
                                if filled {
                                    theme.on_primary_container
                                } else {
                                    theme.primary
                                },
                            );
                        }
                        let caption = if kind == StyleKind::Icon {
                            ICON_STYLES[self.prefs.icon_style.min(ICON_STYLES.len() - 1)]
                        } else {
                            ICON_SHAPES[self.prefs.icon_shape.min(ICON_SHAPES.len() - 1)]
                        };
                        f.styled_text(
                            Rect {
                                x: card.x + 16.0,
                                y: card.y + card.height - 40.0,
                                width: card.width - 32.0,
                                height: 24.0,
                            },
                            caption,
                            theme.on_surface_variant,
                            self.text_style(13.5, 500, 1),
                        );
                    }
                }
                y += preview_h + 20.0;

                // 2-column choice grid
                let col_gap = 12.0;
                let tile_w = (inner_w - col_gap) * 0.5;
                let tile_h = 72.0;
                for (idx, &label) in choices.iter().enumerate() {
                    let col = idx % 2;
                    let row = idx / 2;
                    let tile = Rect {
                        x: content.x + pad + col as f32 * (tile_w + col_gap),
                        y: y + row as f32 * (tile_h + 12.0),
                        width: tile_w,
                        height: tile_h,
                    };
                    let selected = selected_idx == idx;
                    let resp = f.target(id(30 + idx as u64), tile, label, true, Role::Radio);
                    f.paint_rect(
                        tile,
                        18.0,
                        if selected {
                            theme.primary_container
                        } else {
                            theme.surface_low
                        },
                    );
                    f.state_layer(resp, 18.0, theme.primary);
                    let fg = if selected {
                        theme.on_primary_container
                    } else {
                        theme.text
                    };
                    let preview_box = Rect {
                        x: tile.x + 14.0,
                        y: tile.y + (tile.height - 34.0) * 0.5,
                        width: 34.0,
                        height: 34.0,
                    };
                    match kind {
                        StyleKind::Icon => {
                            f.paint_rect(
                                preview_box,
                                10.0,
                                if selected {
                                    theme.primary
                                } else {
                                    theme.surface_high
                                },
                            );
                            f.paint_system_icon(
                                preview_box.inset(7.0),
                                SystemIcon::Palette,
                                if selected {
                                    theme.on_primary
                                } else {
                                    theme.text
                                },
                            );
                        }
                        StyleKind::Font => {
                            let sample_style = customize_font(
                                TextStyle {
                                    size: 18.0,
                                    weight: 600,
                                    align: 1,
                                    ..TextStyle::default()
                                },
                                idx,
                            );
                            f.styled_text(preview_box, "Aa", fg, sample_style);
                        }
                        StyleKind::Shape => {
                            let r = icon_shape_radius(idx, 28.0);
                            f.paint_rect(
                                preview_box.inset(3.0),
                                r,
                                if selected {
                                    theme.primary
                                } else {
                                    theme.on_surface_variant
                                },
                            );
                        }
                    }
                    f.styled_text(
                        Rect {
                            x: tile.x + 56.0,
                            y: tile.y,
                            width: (tile.width - 66.0).max(40.0),
                            height: tile.height,
                        },
                        label,
                        fg,
                        self.text_style(14.0, if selected { 600 } else { 500 }, 0),
                    );
                    if resp.clicked {
                        match kind {
                            StyleKind::Icon => self.prefs.icon_style = idx,
                            StyleKind::Font => self.prefs.font_style = idx,
                            StyleKind::Shape => self.prefs.icon_shape = idx,
                        }
                        action = WallpaperAction::SavePrefs(self.prefs.clone());
                    }
                }
            });
        });

        action
    }

    // =========================================================================
    // Shared UI components & rendering helpers
    // =========================================================================

    fn text_style(&self, size: f32, weight: u16, align: u8) -> TextStyle {
        customize_font(
            TextStyle {
                size,
                weight,
                align,
                ..TextStyle::default()
            },
            self.prefs.font_style,
        )
    }

    fn paint_subpage_top_bar(
        &mut self,
        f: &mut Frame<'_>,
        id: u64,
        bounds: Rect,
        title: &str,
        theme: Theme,
        now: f64,
    ) -> Rect {
        let bar_h = 56.0;
        let bar = Rect {
            height: bar_h,
            ..bounds
        };
        f.paint_rect(bar, 0.0, theme.background.mix(theme.surface_high, 0.65));
        let back_r = Rect {
            x: bar.x + 8.0,
            y: bar.y + 6.0,
            width: 44.0,
            height: 44.0,
        };
        let resp = f.target(id, back_r, "Back", true, Role::Button);
        f.state_layer(resp, 22.0, theme.primary);
        f.paint_material_icon(back_r.inset(10.0), MaterialIcon::ArrowBack, theme.text);
        f.styled_text(
            Rect {
                x: bar.x + 60.0,
                y: bar.y,
                width: (bar.width - 76.0).max(80.0),
                height: bar_h,
            },
            title,
            theme.text,
            self.text_style(20.0, 500, 0),
        );
        if resp.clicked {
            self.back(now);
        }
        Rect {
            y: bounds.y + bar_h,
            height: (bounds.height - bar_h).max(0.0),
            ..bounds
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_m3_switch_row(
        &self,
        f: &mut Frame<'_>,
        id: u64,
        bounds: Rect,
        title: &str,
        subtitle: Option<&str>,
        value: bool,
        theme: Theme,
        reduced: bool,
    ) -> bool {
        let resp = f.target(id, bounds, title, true, Role::Switch);
        f.state_layer(resp, 16.0, theme.primary);
        let text_w = (bounds.width - 76.0).max(80.0);
        if let Some(sub) = subtitle {
            f.styled_text(
                Rect {
                    x: bounds.x + 8.0,
                    y: bounds.y + 8.0,
                    width: text_w,
                    height: 24.0,
                },
                title,
                theme.text,
                self.text_style(16.5, 500, 0),
            );
            f.styled_text(
                Rect {
                    x: bounds.x + 8.0,
                    y: bounds.y + 32.0,
                    width: text_w,
                    height: 18.0,
                },
                sub,
                theme.on_surface_variant,
                self.text_style(12.5, 400, 0),
            );
        } else {
            f.styled_text(
                Rect {
                    x: bounds.x + 8.0,
                    y: bounds.y,
                    width: text_w,
                    height: bounds.height,
                },
                title,
                theme.text,
                self.text_style(16.5, 500, 0),
            );
        }

        // Material 3 pill switch (52x32)
        let track = Rect {
            x: bounds.x + bounds.width - 58.0,
            y: bounds.y + (bounds.height - 32.0) * 0.5,
            width: 52.0,
            height: 32.0,
        };
        let t = f.transition(
            id,
            11,
            f32::from(value),
            f32::from(value),
            self.scaled_dur(0.18, reduced),
            Easing::Standard,
        );
        let track_color = theme.surface_highest.mix(theme.primary, t);
        f.paint_rect(track, 16.0, track_color);
        let thumb_d = 18.0 + 6.0 * t;
        let thumb_x = track.x + 7.0 + (track.width - 14.0 - thumb_d) * t;
        let thumb = Rect {
            x: thumb_x,
            y: track.y + (track.height - thumb_d) * 0.5,
            width: thumb_d,
            height: thumb_d,
        };
        let thumb_color = theme.outline.mix(theme.on_primary, t);
        f.paint_rect(thumb, thumb_d * 0.5, thumb_color);
        if t > 0.65 {
            f.paint_material_icon(
                thumb.inset(4.5),
                MaterialIcon::Check,
                theme.primary.opacity((t - 0.65) / 0.35),
            );
        }
        resp.clicked
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_wallpaper_source_in_card(
        &self,
        f: &mut Frame<'_>,
        rect: Rect,
        source: &WallpaperSource,
        now: f64,
        _theme: Theme,
        accent: Color,
        x_offset: f32,
    ) {
        match source {
            WallpaperSource::Preset(idx) => {
                paint_preset_wallpaper(f, rect, *idx, [0.0, 0.0], 1.0);
            }
            WallpaperSource::Photo { image, .. } => {
                f.paint_image(rect, image, ImageFit::Cover, 0.0);
            }
            WallpaperSource::Live { id } => {
                paint_live_wallpaper(
                    f,
                    rect,
                    id,
                    now,
                    x_offset,
                    0.0,
                    self.prefs.dark_theme,
                    accent,
                    &[],
                );
            }
        }
    }

    fn paint_screen_overlay(
        &self,
        f: &mut Frame<'_>,
        b: Rect,
        is_lock: bool,
        theme: Theme,
        alpha: f32,
    ) {
        let a = alpha.clamp(0.0, 1.0);
        if a <= 0.01 {
            return;
        }
        let s = (b.width / 160.0).clamp(0.6, 2.2);
        let white = Color(255, 255, 255, 255).opacity(a);

        if is_lock {
            // Subtle top scrim for date legibility
            f.paint_rect(
                Rect {
                    x: b.x,
                    y: b.y,
                    width: b.width,
                    height: b.height * 0.14,
                },
                0.0,
                Color(0, 0, 0, (36.0 * a) as u8),
            );
            // Date at upper-left (matching 07-wallpaper-style-top.png)
            f.styled_text(
                Rect {
                    x: b.x + 12.0 * s,
                    y: b.y + b.height * 0.09,
                    width: b.width - 24.0 * s,
                    height: 18.0 * s,
                },
                "Sat, Nov 21",
                white,
                self.text_style(10.5 * s, 500, 0),
            );
            // Large two-line Material clock ("01" / "15") tinted with Monet accent
            let clock_color = theme
                .primary_container
                .mix(Color(240, 244, 255, 255), 0.52)
                .opacity(a);
            let clock_sz = 38.0 * s;
            f.styled_text(
                Rect {
                    x: b.x,
                    y: b.y + b.height * 0.30,
                    width: b.width,
                    height: clock_sz * 1.05,
                },
                "01",
                clock_color,
                self.text_style(clock_sz, 400, 1),
            );
            f.styled_text(
                Rect {
                    x: b.x,
                    y: b.y + b.height * 0.30 + clock_sz * 0.96,
                    width: b.width,
                    height: clock_sz * 1.05,
                },
                "15",
                clock_color,
                self.text_style(clock_sz, 400, 1),
            );

            // Bottom corner shortcuts
            for (slot, short_idx) in self.prefs.lock_shortcuts.iter().copied().enumerate() {
                if let Some(icon) = shortcut_system_icon(short_idx) {
                    let d = 22.0 * s;
                    let x = if slot == 0 {
                        b.x + 12.0 * s
                    } else {
                        b.x + b.width - 12.0 * s - d
                    };
                    let circle = Rect {
                        x,
                        y: b.y + b.height - 34.0 * s,
                        width: d,
                        height: d,
                    };
                    f.paint_rect(circle, d * 0.5, Color(24, 28, 36, (205.0 * a) as u8));
                    f.paint_system_icon(circle.inset(d * 0.24), icon, white);
                }
            }
        } else {
            // Home screen dock & themed/styled icon row (matching 07-wallpaper-style-top.png)
            let (cols, _) = self.prefs.grid_dims();
            let dock_count = cols.clamp(3, 5);
            let cw = (b.width - 14.0 * s) / dock_count as f32;
            let icon_sz = (cw * 0.68).clamp(14.0, 42.0);
            let shape_r = icon_shape_radius(self.prefs.icon_shape, icon_sz);
            let dock_y = b.y + b.height - icon_sz - 16.0 * s;

            let dock_icons = [
                SystemIcon::Ring,
                SystemIcon::Settings,
                SystemIcon::Palette,
                SystemIcon::Search,
                SystemIcon::Camera,
            ];
            for (i, &icon) in dock_icons.iter().take(dock_count).enumerate() {
                let r = Rect {
                    x: b.x + 7.0 * s + i as f32 * cw + (cw - icon_sz) * 0.5,
                    y: dock_y,
                    width: icon_sz,
                    height: icon_sz,
                };
                let (bg, fg) = if self.prefs.themed_icons {
                    (
                        theme.primary_container.opacity(a),
                        theme.on_primary_container.opacity(a),
                    )
                } else {
                    let vivid = [
                        Color(0x34, 0x82, 0xF0, 255),
                        Color(0x52, 0x62, 0x7A, 255),
                        Color(0x2F, 0x9C, 0x67, 255),
                        Color(0xDB, 0x6A, 0x35, 255),
                        Color(0x7B, 0x57, 0xC2, 255),
                    ][i % 5];
                    (vivid.opacity(a), white)
                };
                f.paint_rect(r, shape_r, bg);
                f.paint_system_icon(r.inset(icon_sz * 0.24), icon, fg);
            }

            // Bottom gesture pill
            f.paint_rect(
                Rect {
                    x: b.x + b.width * 0.31,
                    y: b.y + b.height - 6.5 * s,
                    width: b.width * 0.38,
                    height: (2.2 * s).max(2.0),
                },
                2.0,
                white,
            );
        }
    }

    fn paint_toast(
        &self,
        f: &mut Frame<'_>,
        bounds: Rect,
        theme: Theme,
        now: f64,
        reduced: bool,
    ) {
        let Some(ref toast) = self.toast else {
            return;
        };
        let alpha = if reduced {
            1.0
        } else {
            let enter = ((now - toast.start) / 0.22).clamp(0.0, 1.0) as f32;
            let exit = ((toast.until - now) / 0.22).clamp(0.0, 1.0) as f32;
            Easing::Standard.sample(enter.min(exit))
        };
        if alpha <= 0.01 {
            return;
        }
        let style = self.text_style(13.5, 500, 1);
        let tw = (f.text_width(&toast.message, style) + 36.0).clamp(160.0, bounds.width - 32.0);
        let toast_r = Rect {
            x: bounds.x + (bounds.width - tw) * 0.5,
            y: bounds.y + bounds.height - 86.0 + (1.0 - alpha) * 14.0,
            width: tw,
            height: 40.0,
        };
        f.paint_rect(toast_r, 20.0, theme.inverse_surface.opacity(alpha * 0.95));
        f.styled_text(toast_r, &toast.message, theme.inverse_on_surface.opacity(alpha), style);
        if !reduced && (now - toast.start < 0.22 || toast.until - now < 0.22) {
            f.continuous(toast_r);
        }
    }
}

// ============================================================================
// Pure geometric / painting utilities
// ============================================================================

fn paint_four_quadrant_swatch(f: &mut Frame<'_>, circle: Rect, q: [Color; 4]) {
    let r = circle.width.min(circle.height) * 0.5;
    let hw = circle.width * 0.5;
    let hh = circle.height * 0.5;
    let quads = [
        Rect {
            x: circle.x,
            y: circle.y,
            width: hw,
            height: hh,
        },
        Rect {
            x: circle.x + hw,
            y: circle.y,
            width: circle.width - hw,
            height: hh,
        },
        Rect {
            x: circle.x,
            y: circle.y + hh,
            width: hw,
            height: circle.height - hh,
        },
        Rect {
            x: circle.x + hw,
            y: circle.y + hh,
            width: circle.width - hw,
            height: circle.height - hh,
        },
    ];
    for i in 0..4 {
        f.within(quads[i], |f| {
            f.paint_rect(circle, r, q[i]);
        });
    }
}

fn paint_active_check_badge(f: &mut Frame<'_>, tile: Rect, theme: Theme) {
    let d = 26.0;
    let badge = Rect {
        x: tile.x + tile.width - d - 8.0,
        y: tile.y + tile.height - d - 8.0,
        width: d,
        height: d,
    };
    f.paint_rect(badge, d * 0.5, theme.primary_container);
    f.paint_material_icon(
        badge.inset(5.0),
        MaterialIcon::Check,
        theme.on_primary_container,
    );
}

fn paint_circle_icon_btn(
    f: &mut Frame<'_>,
    id: u64,
    rect: Rect,
    label: &str,
    icon: MaterialIcon,
    bg: Color,
    fg: Color,
) -> bool {
    let resp = f.target(id, rect, label, true, Role::Button);
    f.paint_rect(rect, rect.height * 0.5, bg);
    f.state_layer(resp, rect.height * 0.5, fg);
    f.paint_material_icon(rect.inset(10.0), icon, fg);
    resp.clicked
}

fn paint_pill_text_btn(
    f: &mut Frame<'_>,
    id: u64,
    rect: Rect,
    text: &str,
    label: &str,
    bg: Color,
    fg: Color,
) -> bool {
    let resp = f.target(id, rect, label, true, Role::Button);
    f.paint_rect(rect, rect.height * 0.5, bg);
    f.state_layer(resp, rect.height * 0.5, fg);
    f.styled_text(
        rect,
        text,
        fg,
        TextStyle {
            size: 13.0,
            weight: 600,
            align: 1,
            ..TextStyle::default()
        },
    );
    resp.clicked
}

/// Paint a `bhoo::Image` inside `viewport` using exact continuous normalized UV crop coordinates
/// `[u0, v0, u1, v1]` from `bhoo::CropViewportState::visible_uv`.
fn paint_cropped_image(f: &mut Frame<'_>, viewport: Rect, image: &bhoo::Image, uv: [f32; 4]) {
    let du = (uv[2] - uv[0]).max(1e-4);
    let dv = (uv[3] - uv[1]).max(1e-4);
    let full = Rect {
        x: viewport.x - (uv[0] / du) * viewport.width,
        y: viewport.y - (uv[1] / dv) * viewport.height,
        width: viewport.width / du,
        height: viewport.height / dv,
    };
    f.within(viewport, |f| {
        f.paint_rect(viewport, 0.0, Color(10, 11, 15, 255));
        f.paint_image(full, image, ImageFit::Contain, 0.0);
    });
}

/// Vector illustration matching `10-wallpaper-change-wallpaper.png` ("My photos" stadium pill).
fn paint_my_photos_hero_art(f: &mut Frame<'_>, hero: Rect, theme: Theme) {
    let cx = hero.x + hero.width * 0.5;
    let cy = hero.y + hero.height * 0.5;
    let cloud = theme.surface_highest.opacity(0.85);

    // Subtle drifting clouds
    f.paint_rect(
        Rect {
            x: cx - 108.0,
            y: cy + 20.0,
            width: 44.0,
            height: 12.0,
        },
        6.0,
        cloud,
    );
    f.paint_rect(
        Rect {
            x: cx + 56.0,
            y: cy - 36.0,
            width: 52.0,
            height: 14.0,
        },
        7.0,
        cloud,
    );

    // Back tilted polaroid photo frame
    let back = Rect {
        x: cx - 44.0,
        y: cy - 42.0,
        width: 62.0,
        height: 76.0,
    };
    f.push_transform(
        [back.x + back.width * 0.5, back.y + back.height * 0.5],
        [0.0, 0.0],
        [1.0, 1.0],
        -0.14,
    );
    f.paint_rect(back, 6.0, theme.primary);
    f.paint_rect(back.inset(2.0), 4.0, theme.surface_low);
    f.paint_rect(back.inset(5.5), 3.0, theme.primary.opacity(0.82));
    f.pop_transform();

    // Front tilted photo frame with mountain & sun
    let front = Rect {
        x: cx - 16.0,
        y: cy - 26.0,
        width: 64.0,
        height: 76.0,
    };
    f.push_transform(
        [front.x + front.width * 0.5, front.y + front.height * 0.5],
        [0.0, 0.0],
        [1.0, 1.0],
        0.12,
    );
    f.paint_rect(front, 6.0, theme.primary);
    f.paint_rect(front.inset(2.0), 4.0, theme.surface_low);
    let inner = front.inset(5.5);
    f.paint_rect(inner, 3.0, theme.primary_container);
    // Sun circle
    f.paint_rect(
        Rect {
            x: inner.x + inner.width - 16.0,
            y: inner.y + 8.0,
            width: 10.0,
            height: 10.0,
        },
        5.0,
        theme.surface_low,
    );
    // Mountain silhouette bar
    f.paint_rect(
        Rect {
            x: inner.x + 4.0,
            y: inner.y + inner.height - 24.0,
            width: inner.width - 8.0,
            height: 20.0,
        },
        6.0,
        theme.primary,
    );
    f.pop_transform();
}

const fn icon_shape_radius(shape_idx: usize, size: f32) -> f32 {
    match shape_idx {
        1 => size * 0.42, // Pebble
        2 => size * 0.14, // Square
        3 => size * 0.28, // Vessel
        4 => size * 0.22, // Tapered rectangle
        5 => size * 0.36, // Teardrop
        6 => size * 0.30, // Squircle
        _ => size * 0.50, // Default (Circle)
    }
}

// ============================================================================
// Comprehensive Unit & Deterministic Motion Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use bhoo::monet::WallpaperColors;
    use bhoo::{Image, Input, PointerKind, Ui};

    const VP: Rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 400.0,
        height: 800.0,
    };

    fn render_at(
        app: &mut WallpaperApp,
        ui: &mut Ui,
        time: f64,
        input: Input,
    ) -> (WallpaperAction, Vec<bhoo::DrawCommand>) {
        let mut action = WallpaperAction::None;
        let inp = Input { time, ..input };
        let cmds = ui.frame(inp, VP, 0.0, |f| {
            action = app.show(f, VP);
        });
        (action, cmds)
    }

    fn click_label(
        app: &mut WallpaperApp,
        ui: &mut Ui,
        label: &str,
        time: f64,
    ) -> WallpaperAction {
        let _ = render_at(app, ui, time, Input::default());
        let node = ui
            .semantics()
            .iter()
            .find(|n| n.label.as_ref() == label)
            .unwrap_or_else(|| {
                let labels: Vec<&str> = ui.semantics().iter().map(|n| n.label.as_ref()).collect();
                panic!("semantic node '{label}' not found; available: {labels:?}");
            });
        let center = [
            node.bounds.x + node.bounds.width * 0.5,
            node.bounds.y + node.bounds.height * 0.5,
        ];
        let _ = render_at(
            app,
            ui,
            time + 0.01,
            Input {
                pointer: Some(center),
                pointer_kind: PointerKind::Touch,
                pressed: true,
                touch_count: 1,
                ..Input::default()
            },
        );
        let (act, _) = render_at(
            app,
            ui,
            time + 0.03,
            Input {
                pointer: Some(center),
                pointer_kind: PointerKind::Touch,
                released: true,
                touch_count: 0,
                ..Input::default()
            },
        );
        act
    }

    fn make_test_photo(w: u32, h: u32) -> (Image, WallpaperColors) {
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                rgba[i] = ((x * 255) / w.max(1)) as u8;
                rgba[i + 1] = 110;
                rgba[i + 2] = ((y * 255) / h.max(1)) as u8;
                rgba[i + 3] = 255;
            }
        }
        let colors = WallpaperColors::from_rgba(w, h, &rgba);
        let image = Image::rgba(w, h, rgba).expect("valid RGBA image");
        (image, colors)
    }

    #[test]
    fn first_frame_renders_immediately_without_blocking() {
        let mut app = WallpaperApp::new();
        let mut ui = Ui::default();
        let (action, cmds) = render_at(&mut app, &mut ui, 0.0, Input::default());
        assert_eq!(action, WallpaperAction::None);
        assert_eq!(app.page, WallpaperPage::Hub);
        assert!(cmds.len() > 20, "first frame must render complete Hub UI");
        assert!(!app.is_busy());
        assert!(!app.is_animating(0.0, false));
        // Confirm key semantic targets exist immediately on Frame 1
        let labels: Vec<&str> = ui.semantics().iter().map(|n| n.label.as_ref()).collect();
        assert!(labels.contains(&"Lock screen"));
        assert!(labels.contains(&"Home screen"));
        assert!(labels.contains(&"Change wallpaper"));
        assert!(labels.contains(&"Wallpaper colors"));
        assert!(labels.contains(&"Basic colors"));
        assert!(labels.contains(&"Dark theme"));
    }

    #[test]
    fn navigation_across_all_eight_pages_and_back_stack() {
        let mut app = WallpaperApp::new();
        let mut ui = Ui::default();
        ui.motion_preference = MotionPreference::Reduced;

        // 1. Hub -> Categories
        click_label(&mut app, &mut ui, "Change wallpaper", 0.1);
        assert_eq!(app.page, WallpaperPage::Categories);

        // 2. Categories -> CategoryGrid(OnDevice)
        click_label(&mut app, &mut ui, "On-device wallpapers", 0.2);
        assert_eq!(app.page, WallpaperPage::CategoryGrid(CategoryId::OnDevice));

        // 3. CategoryGrid -> Preview
        click_label(&mut app, &mut ui, "Teal Silk", 0.3);
        assert_eq!(app.page, WallpaperPage::Preview);

        // Back -> CategoryGrid -> Categories
        assert!(app.back(0.4));
        assert_eq!(app.page, WallpaperPage::CategoryGrid(CategoryId::OnDevice));
        assert!(app.back(0.5));
        assert_eq!(app.page, WallpaperPage::Categories);

        // 4. Categories -> MyPhotos -> Back
        click_label(&mut app, &mut ui, "My photos", 0.6);
        assert_eq!(app.page, WallpaperPage::MyPhotos);
        let _ = render_at(&mut app, &mut ui, 0.7, Input::default());
        assert!(app.back(0.8));
        assert_eq!(app.page, WallpaperPage::Categories);
        assert!(app.back(0.9));
        assert_eq!(app.page, WallpaperPage::Hub);

        // 5. Hub -> AppGrid -> Back
        app.hub_scroll = 260.0;
        click_label(&mut app, &mut ui, "App grid", 1.0);
        assert_eq!(app.page, WallpaperPage::AppGrid);
        let grid_act = click_label(&mut app, &mut ui, "4×4", 1.1);
        assert!(matches!(grid_act, WallpaperAction::SavePrefs(p) if p.grid_idx == 2));
        assert!(app.back(1.2));
        assert_eq!(app.page, WallpaperPage::Hub);

        // 6. Hub -> Shortcuts -> Back
        app.hub_scroll = 320.0;
        click_label(&mut app, &mut ui, "Shortcuts", 1.3);
        assert_eq!(app.page, WallpaperPage::Shortcuts);
        click_label(&mut app, &mut ui, "Right shortcut", 1.4);
        app.shortcut_strip_scroll = 180.0;
        let sc_act = click_label(&mut app, &mut ui, "Flashlight", 1.5);
        assert!(matches!(sc_act, WallpaperAction::SavePrefs(p) if p.lock_shortcuts[1] == 5));
        assert!(app.back(1.6));
        assert_eq!(app.page, WallpaperPage::Hub);

        // 7 & 8. Hub -> StyleChoice(Icon / Font / Shape) -> Back
        for (row, kind) in [
            ("Icon", StyleKind::Icon),
            ("Font", StyleKind::Font),
            ("Shape", StyleKind::Shape),
        ] {
            app.hub_scroll = 460.0;
            click_label(&mut app, &mut ui, row, 2.0);
            assert_eq!(app.page, WallpaperPage::StyleChoice(kind));
            let _ = render_at(&mut app, &mut ui, 2.1, Input::default());
            assert!(app.back(2.2));
            assert_eq!(app.page, WallpaperPage::Hub);
        }

        // Back at root Hub returns false
        assert!(!app.back(2.5));
    }

    #[test]
    fn monet_palette_switching_and_theme_mix_morph_settles_to_idle() {
        let mut app = WallpaperApp::new();
        let mut ui = Ui::default();
        let _ = render_at(&mut app, &mut ui, 0.0, Input::default());
        let initial_bg = app.current_theme().background;
        let initial_primary = app.current_theme().primary;

        // Wallpaper colors tab offers 4 seeds x 4 AOSP styles = 16 choices
        assert_eq!(app.color_tab, ColorTab::WallpaperColors);
        assert_eq!(app.palette_choices().len(), 16);

        // Switch to Basic colors tab (16 BASIC_COLOR_SEEDS)
        click_label(&mut app, &mut ui, "Basic colors", 0.1);
        assert_eq!(app.color_tab, ColorTab::BasicColors);
        assert_eq!(app.palette_choices().len(), 16);

        // Pick "Mint Green" (4th swatch on Page 0) -> triggers 220ms Theme::mix morph
        let act = click_label(&mut app, &mut ui, "Mint Green", 0.2);
        assert!(matches!(act, WallpaperAction::SavePrefs(_)));
        assert!(app.theme_animating);

        // Mid-morph (at +0.10s) theme is smoothly interpolated between initial and target
        let _ = render_at(&mut app, &mut ui, 0.33, Input::default());
        assert!(app.theme_animating);
        assert!(ui.needs_redraw());
        let mid_primary = app.current_theme().primary;
        assert_ne!(mid_primary, initial_primary);

        // After 220ms morph duration (+0.30s) it settles cleanly to idle
        let _ = render_at(&mut app, &mut ui, 0.60, Input::default());
        assert!(!app.theme_animating);
        assert_eq!(app.current_theme().primary, app.theme_target.primary);

        // Toggle Dark theme -> Light theme morphs background cleanly
        let dark_act = click_label(&mut app, &mut ui, "Dark theme", 1.0);
        assert!(matches!(dark_act, WallpaperAction::SavePrefs(p) if !p.dark_theme));
        assert!(app.theme_animating);
        let _ = render_at(&mut app, &mut ui, 1.40, Input::default());
        assert!(!app.theme_animating);
        assert_ne!(app.current_theme().background, initial_bg);
        assert!(app.current_theme().background.0 > 200, "light theme background should be bright");
    }

    #[test]
    fn shared_axis_and_container_transform_motion_settle_and_respect_reduced_motion() {
        let mut app = WallpaperApp::new();
        let mut ui = Ui::default();

        // 1. Shared Axis X push Hub -> Categories (300ms)
        click_label(&mut app, &mut ui, "Change wallpaper", 0.0);
        assert_eq!(app.page, WallpaperPage::Categories);
        assert!(app.route_anim.is_some());

        // Mid-transition: still animating, emits PushLayer & PushTransform
        let (_, mid_cmds) = render_at(&mut app, &mut ui, 0.15, Input::default());
        assert!(app.route_anim.is_some());
        assert!(ui.needs_redraw());
        assert!(
            mid_cmds
                .iter()
                .any(|c| matches!(c, bhoo::DrawCommand::PushTransform { .. }))
        );

        // Post-300ms: settles cleanly to idle
        let _ = render_at(&mut app, &mut ui, 0.45, Input::default());
        assert!(app.route_anim.is_none());

        // 2. Container Transform: Hub Lock screen card -> Preview (300ms)
        app.back(0.6);
        let _ = render_at(&mut app, &mut ui, 1.0, Input::default()); // settle pop
        assert_eq!(app.page, WallpaperPage::Hub);

        click_label(&mut app, &mut ui, "Lock screen", 1.1);
        assert_eq!(app.page, WallpaperPage::Preview);
        assert!(matches!(
            app.route_anim,
            Some(RouteAnim {
                kind: RouteAnimKind::ContainerOpen { .. },
                ..
            })
        ));
        let _ = render_at(&mut app, &mut ui, 1.25, Input::default());
        assert!(app.route_anim.is_some());
        assert!(ui.needs_redraw());
        let _ = render_at(&mut app, &mut ui, 1.55, Input::default());
        assert!(app.route_anim.is_none());

        // 3. Reduced motion snaps route & theme transitions in a single frame
        ui.motion_preference = MotionPreference::Reduced;
        app.back(2.0);
        let _ = render_at(&mut app, &mut ui, 2.01, Input::default());
        assert!(app.route_anim.is_none());
        assert_eq!(app.page, WallpaperPage::Hub);
        click_label(&mut app, &mut ui, "Dark theme", 2.1);
        let _ = render_at(&mut app, &mut ui, 2.15, Input::default());
        assert!(!app.theme_animating);
        assert!(!app.is_animating(2.15, true));
    }

    #[test]
    fn preview_chrome_fade_and_2d_crop_pan_pinch_double_tap_bounce() {
        let mut app = WallpaperApp::new();
        let mut ui = Ui::default();
        let (photo, colors) = make_test_photo(1600, 1200);
        let req = app.open_cli_preview("/tmp/sample.jpg".into(), None, 0.0);
        let WallpaperAction::LoadPhoto { request_id, path } = req else {
            panic!("expected LoadPhoto");
        };
        app.apply_event(
            WorkerEvent::PhotoLoaded {
                request_id,
                path,
                name: "sample.jpg".into(),
                image: photo,
                colors,
            },
            0.05,
        );
        let _ = render_at(&mut app, &mut ui, 0.1, Input::default());
        assert!(app.preview_chrome_visible());

        // 1. Single tap on canvas center toggles unobstructed fullscreen mode over 200ms
        let mid_pt = [200.0, 400.0];
        let _ = render_at(
            &mut app,
            &mut ui,
            0.20,
            Input {
                pointer: Some(mid_pt),
                pointer_kind: PointerKind::Touch,
                pressed: true,
                touch_count: 1,
                ..Input::default()
            },
        );
        let _ = render_at(
            &mut app,
            &mut ui,
            0.24,
            Input {
                pointer: Some(mid_pt),
                pointer_kind: PointerKind::Touch,
                released: true,
                touch_count: 0,
                ..Input::default()
            },
        );
        assert!(!app.preview_chrome_visible());
        let _ = render_at(&mut app, &mut ui, 0.34, Input::default());
        let mid_alpha = app.preview.as_ref().unwrap().chrome_alpha;
        assert!(mid_alpha > 0.0 && mid_alpha < 1.0);
        let _ = render_at(&mut app, &mut ui, 0.55, Input::default());
        assert_eq!(app.preview.as_ref().unwrap().chrome_alpha, 0.0);

        // 2. Two-finger pinch zoom scales crop smoothly
        let _ = render_at(
            &mut app,
            &mut ui,
            0.70,
            Input {
                pinch_scale: 1.8,
                pinch_center: Some(mid_pt),
                touch_count: 2,
                ..Input::default()
            },
        );
        assert!((app.preview_zoom() - 1.8).abs() < 0.05);

        // 3. Double-tap resets 1.8x -> 1.0x over 260ms
        for t in [1.00, 1.12] {
            let _ = render_at(
                &mut app,
                &mut ui,
                t,
                Input {
                    pointer: Some(mid_pt),
                    pointer_kind: PointerKind::Touch,
                    pressed: true,
                    touch_count: 1,
                    ..Input::default()
                },
            );
            let _ = render_at(
                &mut app,
                &mut ui,
                t + 0.03,
                Input {
                    pointer: Some(mid_pt),
                    pointer_kind: PointerKind::Touch,
                    released: true,
                    touch_count: 0,
                    ..Input::default()
                },
            );
        }
        let _ = render_at(&mut app, &mut ui, 1.55, Input::default());
        assert!((app.preview_zoom() - 1.0).abs() < 0.02);

        // 4. Drag pan shifts crop center horizontally across wide 1600x1200 image
        let before_x = app.preview.as_ref().unwrap().crop.center[0];
        let _ = render_at(
            &mut app,
            &mut ui,
            2.00,
            Input {
                pointer: Some([260.0, 400.0]),
                pointer_kind: PointerKind::Touch,
                pressed: true,
                touch_count: 1,
                ..Input::default()
            },
        );
        let _ = render_at(
            &mut app,
            &mut ui,
            2.05,
            Input {
                pointer: Some([120.0, 400.0]),
                pointer_kind: PointerKind::Touch,
                touch_count: 1,
                ..Input::default()
            },
        );
        let _ = render_at(
            &mut app,
            &mut ui,
            2.20,
            Input {
                pointer: Some([120.0, 400.0]),
                pointer_kind: PointerKind::Touch,
                released: true,
                touch_count: 0,
                ..Input::default()
            },
        );
        assert!(app.preview.as_ref().unwrap().crop.center[0] > before_x);
    }

    #[test]
    fn preview_info_sheet_and_set_wallpaper_dialog_flow() {
        let mut app = WallpaperApp::new();
        app.local_demo_mode = true;
        let mut ui = Ui::default();
        ui.motion_preference = MotionPreference::Reduced;

        // Open Preview for Preset 2 ("Twilight Plum")
        app.open_preview(WallpaperSource::Preset(2), VP, false, 0.0, true);
        let _ = render_at(&mut app, &mut ui, 0.1, Input::default());

        // Open & close Info sheet
        click_label(&mut app, &mut ui, "Wallpaper info", 0.2);
        assert!(app.preview_info_open());
        assert!(app.back(0.3));
        assert!(!app.preview_info_open());

        // Open Set wallpaper dialog & apply to Home and lock screens
        click_label(&mut app, &mut ui, "Set wallpaper", 0.4);
        assert!(app.preview_apply_dialog_open());
        let apply_act = click_label(&mut app, &mut ui, "Home and lock screens", 0.5);
        assert!(matches!(
            apply_act,
            WallpaperAction::ApplyPreset {
                index: 2,
                destination: DestinationChoice::Both,
                ..
            }
        ));
        assert!(!app.preview_apply_dialog_open());
        assert!(matches!(app.home_wallpaper, WallpaperSource::Preset(2)));
        assert!(matches!(app.lock_wallpaper, WallpaperSource::Preset(2)));
        assert!(app.active_toast().is_some());
    }
}
