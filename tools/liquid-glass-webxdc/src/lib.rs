//! Freestanding WebAssembly host for all 21 individual Liquid Glass UI component demos.
//! Zero wasm-bindgen or DOM dependencies; renders via libbhoo DrawCommand packets.
#[path = "../../../codes/apps/bhoo-web/src/packet.rs"]
mod packet;

use bhoo::systems::liquid_glass::*;
use bhoo::*;
use std::cell::RefCell;

struct App {
    ui: Ui,
    commands: Vec<DrawCommand>,
    packet: Vec<u8>,
    scene: u32,
    dark: bool,
    quick: bool,
    edit_buf: [u8; 512],

    // Per-component interactive demo states
    press_count: u32,
    btn_layer: GlassLayerState,
    action_state: GlassActionState,
    action_started: f64,
    tab_h: usize,
    tab_prev: usize,
    tab_changed_at: f64,
    tab_v: usize,
    badge_flow: bool,
    slide_default: GlassSlideToConfirmState,
    slide_default_at: f64,
    slide_compact: GlassSlideToConfirmState,
    slide_compact_at: f64,
    card_clicks: u32,
    group_h: usize,
    group_v: usize,
    group_back: GlassButtonGroupBodyState,
    group_mid: GlassButtonGroupBodyState,
    group_snooze: GlassButtonGroupBodyState,
    group_more_menu: GlassPopupState,
    dd_state: GlassPopupState,
    dd_last: &'static str,
    pop_state: GlassPopupState,
    pop_picked: Option<usize>,
    menu_state: GlassPopupState,
    menu_side_idx: usize,
    menu_grid: bool,
    menu_radio: usize,
    menu_last: &'static str,
    dlg_state: GlassDialogState,
    dlg_kind: GlassDialogKind,
    dlg_result: &'static str,
    dlg_name: String,
    dlg_draft: String,
    acc_single: GlassAccordionState,
    toaster: GlassToasterState,
    toast_count: usize,
    reel_date: GlassDateReelState,
    reel_mode_idx: usize,
    sweep: SweepPageState,
    sweep_page_b: bool,
    sweep_from_idx: usize,
    sweep_action: GlassActionState,
    sweep_action_at: f64,
    sweep_paid: bool,
    slider_a: f32,
    slider_b: f32,
    sw_a: bool,
    sw_b: bool,
    cb_a: bool,
    cb_b: bool,
    search: GlassSearchState,
    search_picked: Option<&'static str>,
    input: GlassInputState,
    input_subscribed: bool,
    select_popup: GlassPopupState,
    select_idx: Option<usize>,
}

impl Default for App {
    fn default() -> Self {
        let input = GlassInputState::default();
        Self {
            ui: Ui::default(),
            commands: Vec::new(),
            packet: Vec::new(),
            scene: 0,
            dark: true,
            quick: false,
            edit_buf: [0; 512],
            press_count: 0,
            btn_layer: GlassLayerState::default(),
            action_state: GlassActionState::Idle,
            action_started: 0.0,
            tab_h: 1,
            tab_prev: 1,
            tab_changed_at: -10.0,
            tab_v: 1,
            badge_flow: true,
            slide_default: GlassSlideToConfirmState::default(),
            slide_default_at: 0.0,
            slide_compact: GlassSlideToConfirmState::default(),
            slide_compact_at: 0.0,
            card_clicks: 0,
            group_h: 0,
            group_v: 0,
            group_back: GlassButtonGroupBodyState::default(),
            group_mid: GlassButtonGroupBodyState::default(),
            group_snooze: GlassButtonGroupBodyState::default(),
            group_more_menu: GlassPopupState::default(),
            dd_state: GlassPopupState::default(),
            dd_last: "None yet",
            pop_state: GlassPopupState::default(),
            pop_picked: None,
            menu_state: GlassPopupState::default(),
            menu_side_idx: 0,
            menu_grid: true,
            menu_radio: 0,
            menu_last: "None yet",
            dlg_state: GlassDialogState::default(),
            dlg_kind: GlassDialogKind::Standard,
            dlg_result: "Waiting…",
            dlg_name: "Spring launch".into(),
            dlg_draft: "Spring launch".into(),
            acc_single: GlassAccordionState::single(None),
            toaster: GlassToasterState::default(),
            toast_count: 0,
            reel_date: {
                let mut r = GlassDateReelState::default();
                r.year = 2026;
                r.month = 12;
                r.day = 12;
                r.hour = 9;
                r.minute = 0;
                r
            },
            reel_mode_idx: 0,
            sweep: SweepPageState::default(),
            sweep_page_b: false,
            sweep_from_idx: 0,
            sweep_action: GlassActionState::Idle,
            sweep_action_at: 0.0,
            sweep_paid: false,
            slider_a: 40.0,
            slider_b: 35.0,
            sw_a: true,
            sw_b: false,
            cb_a: true,
            cb_b: false,
            search: GlassSearchState::default(),
            search_picked: None,
            input,
            input_subscribed: false,
            select_popup: GlassPopupState::default(),
            select_idx: None,
        }
    }
}

thread_local! {
    static APP: RefCell<App> = RefCell::new(App::default());
}

#[unsafe(no_mangle)]
pub extern "C" fn lg_reset(scene: u32) {
    APP.with_borrow_mut(|app| {
        let metrics = app.ui.text_metrics;
        *app = App {
            scene,
            ..App::default()
        };
        app.ui.text_metrics = metrics;
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn lg_font_advance(code: u32, normal: f32, medium: f32) {
    APP.with_borrow_mut(|app| {
        app.ui.text_metrics.set_family_advance(0, code, normal, medium);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn lg_font_baseline(normal: f32, medium: f32) {
    APP.with_borrow_mut(|app| {
        app.ui.text_metrics.normal_baseline_offset = normal;
        app.ui.text_metrics.medium_baseline_offset = medium;
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn lg_edit_buffer() -> *mut u8 {
    APP.with_borrow_mut(|app| app.edit_buf.as_mut_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn lg_text_ptr() -> *const u8 {
    APP.with_borrow(|app| match app.scene {
        18 => app.search.query.as_ptr(),
        19 => app.input.value.as_ptr(),
        _ => [].as_ptr(),
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn lg_text_len() -> u32 {
    APP.with_borrow(|app| match app.scene {
        18 => app.search.query.len() as u32,
        19 => app.input.value.len() as u32,
        _ => 0,
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn lg_edit_commit(len: u32) {
    APP.with_borrow_mut(|app| {
        let n = (len as usize).min(app.edit_buf.len());
        if let Ok(s) = std::str::from_utf8(&app.edit_buf[..n]) {
            match app.scene {
                18 => app.search.query = s.to_string(),
                19 => app.input.value = s.to_string(),
                _ => {}
            }
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn lg_packet_len() -> u32 {
    APP.with_borrow(|app| app.packet.len() as u32)
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn lg_frame(
    scene: u32,
    width: f32,
    height: f32,
    time: f64,
    px: f32,
    py: f32,
    flags: u32,
    key_code: u32,
    scroll: f32,
    reduced: u32,
) -> *const u8 {
    APP.with_borrow_mut(|app| {
        app.scene = scene;
        app.ui.theme = if app.dark {
            let mut t = Theme::default();
            if scene >= 100 {
                t.background = Color(10, 10, 10, 255);
            }
            t
        } else {
            Theme::light()
        };
        app.ui.motion_preference = if reduced != 0 {
            MotionPreference::Reduced
        } else {
            MotionPreference::Full
        };
        let key = match key_code {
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
            11 => Some(Key::Character('\u{8}')),
            c if c >= 1000 => char::from_u32(c - 1000).map(Key::Character),
            _ => None,
        };
        let input = Input {
            pointer: if px.is_finite() && py.is_finite() {
                Some([px, py])
            } else {
                None
            },
            pointer_kind: if flags & 128 != 0 {
                PointerKind::Touch
            } else if flags & 256 != 0 {
                PointerKind::Pen
            } else {
                PointerKind::Mouse
            },
            pressed: flags & 1 != 0,
            released: flags & 2 != 0,
            cancelled: flags & 4 != 0,
            blurred: flags & 8 != 0,
            key: key.map(|k| KeyInput {
                key: k,
                pressed: flags & 16 != 0,
                repeat: flags & 32 != 0,
                shift: flags & 64 != 0,
            }),
            scroll: [0.0, if scroll.is_finite() { scroll } else { 0.0 }],
            time,
            ..Input::default()
        };
        let viewport = Rect {
            x: 0.0,
            y: 0.0,
            width: width.max(1.0),
            height: height.max(1.0),
        };
        app.ui.viewport = Some(viewport);

        let mut ui = std::mem::take(&mut app.ui);
        let mut commands = std::mem::take(&mut app.commands);
        ui.frame_into(input, viewport, 12.0, &mut commands, |f| {
            app.render_scene(f, viewport);
        });
        packet::encode(&ui, &commands, &mut app.packet, scene);
        app.ui = ui;
        app.commands = commands;
        app.packet.as_ptr()
    })
}

impl App {
    fn render_scene(&mut self, f: &mut Frame<'_>, viewport: Rect) {
        let now = f.time();
        let tempo = if self.quick {
            GlassTempo::Quick
        } else {
            GlassTempo::Default
        };
        let tokens = if self.dark {
            GlassTokens::DARK
        } else {
            GlassTokens::LIGHT
        };

        // Clean preview-only stage mode (`scene >= 100`): exact #0a0a0a + 13x7 radial-faded grid + ONLY the component centered!
        if self.scene >= 100 {
            self.render_clean_preview(f, viewport, self.scene - 100, tempo, tokens);
            return;
        }

        // Vibrant ambient glass backdrop
        let bg = if self.dark {
            Color(14, 17, 26, 255)
        } else {
            Color(230, 235, 244, 255)
        };
        f.paint_rect(viewport, 0.0, bg);
        let oa = if self.dark { 0.34 } else { 0.25 };
        f.paint_rect(
            Rect { x: -50.0, y: -30.0, width: 260.0, height: 260.0 },
            130.0,
            Color(50, 145, 255, 255).opacity(oa),
        );
        f.paint_rect(
            Rect { x: viewport.width - 190.0, y: viewport.height * 0.28, width: 270.0, height: 270.0 },
            135.0,
            Color(168, 85, 247, 255).opacity(oa),
        );
        f.paint_rect(
            Rect { x: viewport.width * 0.18, y: viewport.height - 220.0, width: 260.0, height: 260.0 },
            130.0,
            Color(16, 185, 129, 255).opacity(oa),
        );
        // Subtle crisp backdrop lines so optical glass refraction & chromatic dispersion are unmistakably visible.
        let line_col = if self.dark {
            Color(255, 255, 255, 26)
        } else {
            Color(15, 23, 42, 24)
        };
        let mut x = -viewport.height;
        while x < viewport.width + viewport.height {
            f.paint_line([x, 0.0], [x + viewport.height, viewport.height], 2.0, line_col);
            x += 34.0;
        }

        // Special whole-page scene for sweepPage (scene 14)
        if self.scene == 14 {
            self.render_sweep_scene(f, viewport, tempo, tokens);
            return;
        }

        let (title, subtitle) = scene_meta(self.scene);
        let col_w = (viewport.width - 32.0).min(440.0).max(220.0);
        let content = Rect {
            x: viewport.x + (viewport.width - col_w) * 0.5,
            y: viewport.y + 18.0,
            width: col_w,
            height: (viewport.height - 36.0).max(200.0),
        };

        f.within(content, |f| {
            let tr = f.reserve(28.0);
            f.styled_text(
                tr,
                title,
                tokens.text,
                TextStyle { size: 20.0, weight: 700, align: 0, ..TextStyle::default() },
            );
            let sr = f.reserve(20.0);
            f.styled_text(
                sr,
                subtitle,
                tokens.text_muted,
                TextStyle { size: 12.5, weight: 400, align: 0, ..TextStyle::default() },
            );

            // Top controls: Theme + Tempo
            let bar = f.reserve(40.0);
            let half = (bar.width - 8.0) * 0.5;
            if f.glass_button_at(
                9001,
                Rect { x: bar.x, y: bar.y, width: half, height: 34.0 },
                if self.dark { "Switch to Light" } else { "Switch to Dark" },
                GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() },
            )
            .clicked
            {
                self.dark = !self.dark;
            }
            if f.glass_button_at(
                9002,
                Rect { x: bar.x + half + 8.0, y: bar.y, width: half, height: 34.0 },
                if self.quick { "Tempo: Quick" } else { "Tempo: Default" },
                GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() },
            )
            .clicked
            {
                self.quick = !self.quick;
            }
            let _ = f.reserve(4.0);

            match self.scene {
                // 0: GlassButton (Press)
                0 => {
                    if f.glass_button_with(1, format!("Clear Glass · Pressed {}", self.press_count), GlassButtonOptions { material: GlassMaterial::Clear, size: GlassButtonSize::Lg, tempo, ..Default::default() }).clicked {
                        self.press_count += 1;
                    }
                    if f.glass_button_with(2, "Tinted Sky Glass", GlassButtonOptions { material: GlassMaterial::Tinted, tint: Some(tokens.accent), size: GlassButtonSize::Md, tempo, ..Default::default() }).clicked {
                        self.press_count += 1;
                    }
                    if f.glass_button_with(3, "Frosted Glass (Sm)", GlassButtonOptions { material: GlassMaterial::Frosted, size: GlassButtonSize::Sm, tempo, ..Default::default() }).clicked {
                        self.press_count += 1;
                    }
                    let _ = f.glass_button_with(4, "Disabled Glass", GlassButtonOptions { enabled: false, tempo, ..Default::default() });
                }
                // 1: GlassActionButton (Merge)
                1 => {
                    if self.action_state == GlassActionState::Pending && now - self.action_started >= 1.2 {
                        self.action_state = GlassActionState::Done;
                    }
                    if f.glass_action_button(10, self.action_state, GlassActionButtonOptions { tempo, ..Default::default() }).clicked {
                        match self.action_state {
                            GlassActionState::Idle => {
                                self.action_state = GlassActionState::Pending;
                                self.action_started = now;
                            }
                            GlassActionState::Done => self.action_state = GlassActionState::Idle,
                            GlassActionState::Pending => {}
                        }
                    }
                    let status = match self.action_state {
                        GlassActionState::Idle => "State: Idle — tap to merge droplet & deploy",
                        GlassActionState::Pending => "State: Pending — droplet merged during work",
                        GlassActionState::Done => "State: Done — tap again to reset",
                    };
                    let r = f.reserve(26.0);
                    f.styled_text(r, status, tokens.text_muted, TextStyle { size: 13.0, align: 0, ..TextStyle::default() });
                }
                // 2: GlassTabs + GlassLens (Travel)
                2 => {
                    let opts_h = [
                        GlassTabOption::new("Optics"),
                        GlassTabOption::new("Springs"),
                        GlassTabOption::new("Cohesion"),
                    ];
                    let _ = f.glass_tabs(20, &opts_h, &mut self.tab_h, GlassTabsOptions { tempo, ..Default::default() });
                    let _ = f.reserve(10.0);
                    let opts_v = [
                        GlassTabOption { label: "Overview", icon: Some("◆"), disabled: false },
                        GlassTabOption { label: "Parameters", icon: Some("◎"), disabled: false },
                        GlassTabOption { label: "Export", icon: Some("↗"), disabled: false },
                    ];
                    let _ = f.glass_tabs(21, &opts_v, &mut self.tab_v, GlassTabsOptions { orientation: GlassTabsOrientation::Vertical, tempo, ..Default::default() });
                }
                // 3: GlassBadge (Flow)
                3 => {
                    let r1 = f.reserve(36.0);
                    let _ = f.glass_badge_at(30, Rect { x: r1.x, y: r1.y, width: 140.0, height: 30.0 }, "Liquid Glass", GlassBadgeOptions { flow: self.badge_flow, tempo, ..Default::default() });
                    let _ = f.glass_badge_at(31, Rect { x: r1.x + 150.0, y: r1.y, width: 130.0, height: 30.0 }, "Hover Fast", GlassBadgeOptions { material: GlassMaterial::Tinted, tint: Some(tokens.accent), flow: self.badge_flow, tempo, ..Default::default() });
                    let r2 = f.reserve(36.0);
                    let _ = f.glass_badge_at(32, Rect { x: r2.x, y: r2.y, width: 135.0, height: 30.0 }, "Emerald", GlassBadgeOptions { material: GlassMaterial::Tinted, tint: Some(tokens.success), flow: self.badge_flow, tempo, ..Default::default() });
                    let _ = f.glass_badge_at(33, Rect { x: r2.x + 145.0, y: r2.y, width: 135.0, height: 30.0 }, "Frosted", GlassBadgeOptions { material: GlassMaterial::Frosted, flow: self.badge_flow, tempo, ..Default::default() });
                    let _ = f.glass_switch(34, "Marquee flow enabled", &mut self.badge_flow, GlassSwitchOptions { tempo, ..Default::default() });
                }
                // 4: GlassSlideToConfirm (Drag)
                4 => {
                    if self.slide_default.state == GlassSlideState::Pending && now - self.slide_default_at >= 1.0 {
                        self.slide_default.mark_done();
                    }
                    if self.slide_compact.state == GlassSlideState::Pending && now - self.slide_compact_at >= 1.0 {
                        self.slide_compact.mark_done();
                    }
                    let (_, c1) = f.glass_slide_to_confirm(40, &mut self.slide_default, GlassSlideToConfirmOptions { tempo, ..Default::default() });
                    if c1 { self.slide_default_at = now; }
                    let (_, c2) = f.glass_slide_to_confirm(41, &mut self.slide_compact, GlassSlideToConfirmOptions { size: GlassSlideSize::Compact, idle_label: "Compact slide", tint: Some(Color(168, 85, 247, 255)), tempo, ..Default::default() });
                    if c2 { self.slide_compact_at = now; }
                    if f.glass_button_with(42, "Reset sliders", GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() }).clicked {
                        self.slide_default.reset();
                        self.slide_compact.reset();
                    }
                }
                // 5: GlassCard (Hold)
                5 => {
                    let _ = f.glass_card(GlassCardOptions { height: 150.0, live: true, ..Default::default() }, |cf, r| {
                        cf.styled_text(Rect { x: r.x, y: r.y, width: r.width, height: 24.0 }, "Live Frosted GlassCard", tokens.text, TextStyle { size: 16.0, weight: 600, align: 0, ..TextStyle::default() });
                        cf.styled_text(Rect { x: r.x, y: r.y + 28.0, width: r.width, height: 34.0 }, "Holds content while its specular rim bends the orbs behind it.", tokens.text_muted, TextStyle { size: 13.0, align: 0, ..TextStyle::default() });
                        if cf.glass_button_at(50, Rect { x: r.x, y: r.y + 72.0, width: 170.0, height: 38.0 }, &format!("Card action ({})", self.card_clicks), GlassButtonOptions { size: GlassButtonSize::Sm, material: GlassMaterial::Tinted, tint: Some(tokens.accent), tempo, ..Default::default() }).clicked {
                            self.card_clicks += 1;
                        }
                    });
                    let _ = f.glass_card(GlassCardOptions { height: 100.0, tint: Some(Color(168, 85, 247, 255)), frost: 0.62, ..Default::default() }, |cf, r| {
                        cf.styled_text(r, "Tinted GlassCard Variant", tokens.text, TextStyle { size: 15.0, weight: 600, align: 1, ..TextStyle::default() });
                    });
                }
                // 6: GlassButtonGroup (Share)
                6 => {
                    let items_h = [
                        GlassButtonGroupItem::Action { id: 61, label: "Day", enabled: true, selected: self.group_h == 0 },
                        GlassButtonGroupItem::Separator,
                        GlassButtonGroupItem::Action { id: 62, label: "Week", enabled: true, selected: self.group_h == 2 },
                        GlassButtonGroupItem::Separator,
                        GlassButtonGroupItem::Text("UTC"),
                    ];
                    if let (_, Some(i)) = f.glass_button_group(60, &items_h, GlassButtonGroupOptions { tempo, ..Default::default() }) {
                        self.group_h = i;
                    }
                    let _ = f.reserve(10.0);
                    let items_v = [
                        GlassButtonGroupItem::Action { id: 64, label: "Zoom In", enabled: true, selected: self.group_v == 0 },
                        GlassButtonGroupItem::Separator,
                        GlassButtonGroupItem::Action { id: 65, label: "Reset 100%", enabled: true, selected: self.group_v == 2 },
                        GlassButtonGroupItem::Separator,
                        GlassButtonGroupItem::Action { id: 66, label: "Zoom Out", enabled: true, selected: self.group_v == 4 },
                    ];
                    if let (_, Some(i)) = f.glass_button_group(63, &items_v, GlassButtonGroupOptions { orientation: GlassButtonGroupOrientation::Vertical, tempo, ..Default::default() }) {
                        self.group_v = i;
                    }
                }
                // 7: GlassDropdownMenu (Open)
                7 => {
                    let items = [
                        GlassDropdownItem::Action { id: 71, label: "Duplicate", destructive: false, disabled: false },
                        GlassDropdownItem::Action { id: 72, label: "Share link", destructive: false, disabled: false },
                        GlassDropdownItem::Action { id: 73, label: "Archive (disabled)", destructive: false, disabled: true },
                        GlassDropdownItem::Separator,
                        GlassDropdownItem::Action { id: 74, label: "Delete", destructive: true, disabled: false },
                    ];
                    if let Some(idx) = f.glass_dropdown_menu(70, "Open Dropdown Menu", &items, &mut self.dd_state, GlassDropdownMenuOptions { tempo, ..Default::default() }) {
                        if let GlassDropdownItem::Action { label, .. } = items[idx] {
                            self.dd_last = label;
                        }
                    }
                    let r = f.reserve(28.0);
                    f.styled_text(r, &format!("Last action: {}", self.dd_last), tokens.text_muted, TextStyle { size: 13.0, align: 0, ..TextStyle::default() });
                }
                // 8: GlassPopover (Unfold)
                8 => {
                    let mut close_pop = false;
                    let _ = f.glass_popover(
                        80,
                        "Unfold Popover",
                        &mut self.pop_state,
                        GlassPopoverOptions { title: "Liquid Glass Popover", description: "Unfolds right over its trigger button.", size: [290.0, 150.0], tempo, ..Default::default() },
                        |pf, body| {
                            if pf.glass_button_at(81, Rect { x: body.x, y: body.y + 8.0, width: 120.0, height: 34.0 }, "Close", GlassButtonOptions { size: GlassButtonSize::Sm, material: GlassMaterial::Tinted, tint: Some(tokens.accent), tempo, ..Default::default() }).clicked {
                                close_pop = true;
                            }
                        },
                    );
                    if close_pop { self.pop_state.close(); }
                }
                // 9: GlassMenu (Grow)
                9 => {
                    let side_tabs = [
                        GlassTabOption::new("Bottom"),
                        GlassTabOption::new("Top"),
                        GlassTabOption::new("Right"),
                    ];
                    let _ = f.glass_tabs(95, &side_tabs, &mut self.menu_side_idx, GlassTabsOptions { tempo, ..Default::default() });
                    let side = match self.menu_side_idx {
                        1 => GlassPopupSide::Top,
                        2 => GlassPopupSide::Right,
                        _ => GlassPopupSide::Bottom,
                    };
                    let entries = [
                        GlassMenuEntry::Label("View Options"),
                        GlassMenuEntry::Checkbox { id: 91, label: "Show Grid", checked: self.menu_grid, disabled: false },
                        GlassMenuEntry::Radio { id: 92, label: "Compact", selected: self.menu_radio == 0, disabled: false },
                        GlassMenuEntry::Radio { id: 93, label: "Comfortable", selected: self.menu_radio == 1, disabled: false },
                        GlassMenuEntry::Separator,
                        GlassMenuEntry::Item { id: 94, label: "Refresh", shortcut: Some("Ctrl+R"), disabled: false },
                        GlassMenuEntry::SubTrigger { id: 96, label: "More Tools", disabled: false },
                    ];
                    if let Some(idx) = f.glass_menu(90, "Open GlassMenu", &entries, &mut self.menu_state, GlassMenuOptions { side, tempo, ..Default::default() }) {
                        match idx {
                            1 => { self.menu_grid = !self.menu_grid; self.menu_last = "Toggled Grid"; }
                            2 => { self.menu_radio = 0; self.menu_last = "Compact"; }
                            3 => { self.menu_radio = 1; self.menu_last = "Comfortable"; }
                            5 => self.menu_last = "Refresh",
                            6 => self.menu_last = "More Tools",
                            _ => {}
                        }
                    }
                    let r = f.reserve(24.0);
                    f.styled_text(r, &format!("Last selection: {}", self.menu_last), tokens.text_muted, TextStyle { size: 13.0, align: 0, ..TextStyle::default() });
                }
                // 10: GlassDialog (Rise)
                10 => {
                    if f.glass_button_with(100, "Open Standard Dialog", GlassButtonOptions { material: GlassMaterial::Clear, tempo, ..Default::default() }).clicked {
                        self.dlg_kind = GlassDialogKind::Standard;
                        self.dlg_state.show();
                    }
                    if f.glass_button_with(101, "Open Alert Dialog (Blocks Backdrop)", GlassButtonOptions { material: GlassMaterial::Tinted, tint: Some(tokens.danger), tempo, ..Default::default() }).clicked {
                        self.dlg_kind = GlassDialogKind::Alert;
                        self.dlg_state.show();
                    }
                    let r = f.reserve(26.0);
                    f.styled_text(r, &format!("Result: {}", self.dlg_result), tokens.text_muted, TextStyle { size: 13.0, align: 0, ..TextStyle::default() });
                }
                // 11: GlassAccordion (Part)
                11 => {
                    let items = [
                        GlassAccordionItem { id: 110, title: "How do glass tiles part?", content: "Opening a tile steps it away, rounds its corners, and springs open past target height.", content_height: 54.0 },
                        GlassAccordionItem { id: 111, title: "Single vs Multiple mode", content: "Single mode closes siblings automatically; multiple keeps several tiles parted.", content_height: 54.0 },
                        GlassAccordionItem { id: 112, title: "Physics engine", content: "Powered by libbhoo::motion unclamped damped springs.", content_height: 44.0 },
                    ];
                    f.glass_accordion(&items, &mut self.acc_single, GlassAccordionOptions { tempo, ..Default::default() });
                    let row = f.reserve(38.0);
                    let w3 = (row.width - 12.0) / 3.0;
                    if f.glass_button_at(113, Rect { x: row.x, y: row.y, width: w3, height: 34.0 }, "Prev", GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() }).clicked {
                        self.acc_single.open_previous(items.len());
                    }
                    if f.glass_button_at(114, Rect { x: row.x + w3 + 6.0, y: row.y, width: w3, height: 34.0 }, "Next", GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() }).clicked {
                        self.acc_single.open_next(items.len());
                    }
                    if f.glass_button_at(115, Rect { x: row.x + (w3 + 6.0) * 2.0, y: row.y, width: w3, height: 34.0 }, "Close All", GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() }).clicked {
                        self.acc_single.close_all();
                    }
                }
                // 12: GlassToaster (Arrive)
                12 => {
                    if f.glass_button_with(120, "Push Success Toast", GlassButtonOptions { material: GlassMaterial::Tinted, tint: Some(tokens.success), tempo, ..Default::default() }).clicked {
                        self.toaster.push("Saved changes", Some("Synced to cloud".into()), GlassToastKind::Success, Some("Undo".into()), now, Some(8.0));
                    }
                    if f.glass_button_with(121, "Push Error Toast", GlassButtonOptions { material: GlassMaterial::Tinted, tint: Some(tokens.danger), tempo, ..Default::default() }).clicked {
                        self.toaster.push("Upload failed", Some("Tap stack to expand".into()), GlassToastKind::Error, None, now, Some(8.0));
                    }
                    if f.glass_button_with(122, "Push Info Toast", GlassButtonOptions { material: GlassMaterial::Clear, tempo, ..Default::default() }).clicked {
                        self.toaster.push("New update ready", Some("Liquid Glass v1.0".into()), GlassToastKind::Info, None, now, Some(8.0));
                    }
                }
                // 13: GlassDateReel (Spin)
                13 => {
                    let modes = [
                        GlassTabOption::new("Date"),
                        GlassTabOption::new("Time"),
                        GlassTabOption::new("DateTime"),
                    ];
                    let _ = f.glass_tabs(130, &modes, &mut self.reel_mode_idx, GlassTabsOptions { tempo, ..Default::default() });
                    let mode = match self.reel_mode_idx {
                        1 => GlassDateReelMode::Time,
                        2 => GlassDateReelMode::DateTime,
                        _ => GlassDateReelMode::Date,
                    };
                    let _ = f.glass_date_reel(131, &mut self.reel_date, GlassDateReelOptions { mode, tempo, ..Default::default() });
                    let r = f.reserve(28.0);
                    f.styled_text(
                        r,
                        &format!("Selected: {:04}-{:02}-{:02} {:02}:{:02}", self.reel_date.year, self.reel_date.month, self.reel_date.day, self.reel_date.hour, self.reel_date.minute),
                        tokens.text,
                        TextStyle { size: 14.0, weight: 600, align: 1, ..TextStyle::default() },
                    );
                }
                // 15: RangeSlider (Slide)
                15 => {
                    let r1 = f.reserve(22.0);
                    f.styled_text(r1, &format!("Refraction: {:.0}%", self.slider_a), tokens.text, TextStyle { size: 13.5, weight: 600, align: 0, ..TextStyle::default() });
                    let _ = f.glass_range_slider(150, "Refraction", &mut self.slider_a, GlassRangeSliderOptions { tempo, ..Default::default() });
                    let r2 = f.reserve(22.0);
                    f.styled_text(r2, &format!("Dispersion: {:.0}%", self.slider_b), tokens.text, TextStyle { size: 13.5, weight: 600, align: 0, ..TextStyle::default() });
                    let _ = f.glass_range_slider(151, "Dispersion", &mut self.slider_b, GlassRangeSliderOptions { accent: Some(Color(168, 85, 247, 255)), tempo, ..Default::default() });
                }
                // 16: Switch (Flip)
                16 => {
                    let _ = f.glass_switch(160, "Clear glass knob on travel", &mut self.sw_a, GlassSwitchOptions { tempo, ..Default::default() });
                    let _ = f.glass_switch(161, "Emerald accent switch", &mut self.sw_b, GlassSwitchOptions { accent: Some(tokens.success), tempo, ..Default::default() });
                    let mut dis = true;
                    let _ = f.glass_switch(162, "Disabled switch", &mut dis, GlassSwitchOptions { enabled: false, tempo, ..Default::default() });
                }
                // 17: Checkbox (Tick)
                17 => {
                    let _ = f.glass_checkbox(170, "Clear glass cap at rest", &mut self.cb_a, GlassCheckboxOptions { tempo, ..Default::default() });
                    let _ = f.glass_checkbox(171, "Violet accent checkbox", &mut self.cb_b, GlassCheckboxOptions { accent: Some(Color(168, 85, 247, 255)), tempo, ..Default::default() });
                    let mut dis = true;
                    let _ = f.glass_checkbox(172, "Disabled checkbox", &mut dis, GlassCheckboxOptions { enabled: false, tempo, ..Default::default() });
                }
                // 18: GlassSearch (Find)
                18 => {
                    let layers = [
                        GlassSearchLayer { id: 181, label: "Docs", badge: "D" },
                        GlassSearchLayer { id: 182, label: "Code", badge: "C" },
                        GlassSearchLayer { id: 183, label: "UI", badge: "U" },
                    ];
                    let items = [
                        GlassSearchItem { id: 184, title: "GlassButton", subtitle: "Press · liquid wobble", layer_index: 2 },
                        GlassSearchItem { id: 185, title: "GlassTabs", subtitle: "Travel · magnifying lens", layer_index: 2 },
                        GlassSearchItem { id: 186, title: "GlassSearch", subtitle: "Find · budding droplets", layer_index: 1 },
                        GlassSearchItem { id: 187, title: "sweepPage", subtitle: "Turn · 4-color wave", layer_index: 0 },
                    ];
                    if let Some(i) = f.glass_search(180, &mut self.search, &layers, &items, GlassSearchOptions { tempo, ..Default::default() }) {
                        self.search_picked = Some(items[i].title);
                    }
                    let row = f.reserve(36.0);
                    let half_s = (row.width - 8.0) * 0.5;
                    if f.glass_button_at(188, Rect { x: row.x, y: row.y, width: half_s, height: 32.0 }, "Fill \"Glass\"", GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() }).clicked {
                        self.search.query = "Glass".into();
                    }
                    if f.glass_button_at(189, Rect { x: row.x + half_s + 8.0, y: row.y, width: half_s, height: 32.0 }, "Clear (Bud droplets)", GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() }).clicked {
                        self.search.query.clear();
                    }
                    if let Some(picked) = self.search_picked {
                        let r = f.reserve(24.0);
                        f.styled_text(r, &format!("Selected: {picked}"), tokens.text_muted, TextStyle { size: 13.0, align: 0, ..TextStyle::default() });
                    }
                }
                // 19: GlassInput (Type)
                19 => {
                    let _ = f.glass_input(190, &mut self.input, GlassInputOptions { placeholder: "Enter email…", tempo, ..Default::default() });
                    let row = f.reserve(38.0);
                    let half_i = (row.width - 8.0) * 0.5;
                    if f.glass_button_at(191, Rect { x: row.x, y: row.y, width: half_i, height: 34.0 }, "Trigger Shake Error", GlassButtonOptions { size: GlassButtonSize::Sm, material: GlassMaterial::Tinted, tint: Some(tokens.danger), tempo, ..Default::default() }).clicked {
                        self.input.set_error("Invalid email format");
                    }
                    if f.glass_button_at(192, Rect { x: row.x + half_i + 8.0, y: row.y, width: half_i, height: 34.0 }, "Clear Error", GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() }).clicked {
                        self.input.clear_error();
                    }
                }
                // 20: GlassSelect (Stretch)
                _ => {
                    let opts = [
                        GlassSelectOption::new(201, "Clear Glass"),
                        GlassSelectOption::new(202, "Tinted Sky Glass"),
                        GlassSelectOption::new(203, "Frosted Glass"),
                        GlassSelectOption::new(204, "Disabled Option"),
                    ];
                    let _ = f.glass_select(200, &opts, &mut self.select_idx, &mut self.select_popup, GlassSelectOptions { placeholder: "Choose material…", tempo, ..Default::default() });
                    let label = self.select_idx.and_then(|i| opts.get(i)).map(|o| o.label).unwrap_or("None");
                    let r = f.reserve(28.0);
                    f.styled_text(r, &format!("Selected: {label}"), tokens.text_muted, TextStyle { size: 13.0, align: 0, ..TextStyle::default() });
                }
            }
        });

        // Modal dialog overlay for scene 10
        if self.scene == 10 {
            let mut close_dlg = false;
            let mut dlg = self.dlg_state;
            let kind = self.dlg_kind;
            f.glass_dialog(
                105,
                viewport,
                &mut dlg,
                GlassDialogOptions {
                    kind,
                    title: if kind == GlassDialogKind::Alert { "Confirm Delete" } else { "Liquid Glass Dialog" },
                    description: if kind == GlassDialogKind::Alert { "Backdrop click is blocked in Alert mode." } else { "Tap outside or press Cancel to dismiss." },
                    size: [330.0, 188.0],
                    tempo,
                    ..Default::default()
                },
                |df, body| {
                    let row = Rect { x: body.x, y: body.y + body.height - 40.0, width: body.width, height: 38.0 };
                    let w = (row.width - 10.0) * 0.5;
                    if df.glass_button_at(106, Rect { x: row.x, y: row.y, width: w, height: 38.0 }, "Cancel", GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() }).clicked {
                        self.dlg_result = "Cancelled";
                        close_dlg = true;
                    }
                    if df.glass_button_at(107, Rect { x: row.x + w + 10.0, y: row.y, width: w, height: 38.0 }, "Confirm", GlassButtonOptions { size: GlassButtonSize::Sm, material: GlassMaterial::Tinted, tint: Some(tokens.accent), tempo, ..Default::default() }).clicked {
                        self.dlg_result = "Confirmed!";
                        close_dlg = true;
                    }
                },
            );
            if close_dlg { dlg.close(); }
            self.dlg_state = dlg;
        }

        // Toaster overlay for scene 12
        if self.scene == 12 {
            let res = f.glass_toaster(viewport, &mut self.toaster, tempo);
            if let Some(id) = res.action_clicked {
                self.toaster.dismiss(id);
            }
        }
    }

    fn render_sweep_scene(&mut self, f: &mut Frame<'_>, viewport: Rect, tempo: GlassTempo, tokens: GlassTokens) {
        let now = f.time();
        let mut sweep = self.sweep;
        let was_sweeping = sweep.phase == SweepPhase::Sweeping;
        let dark = self.dark;
        let page_b = self.sweep_page_b;
        let phase = f.glass_sweep_page(
            viewport,
            &mut sweep,
            tempo,
            |inner, vp| {
                let col_w = (vp.width - 32.0).min(420.0).max(220.0);
                let area = Rect { x: vp.x + (vp.width - col_w) * 0.5, y: vp.y + 24.0, width: col_w, height: (vp.height - 48.0).max(200.0) };
                inner.within(area, |f| {
                    let tr = f.reserve(28.0);
                    f.styled_text(tr, if page_b { "sweepPage · Page B" } else { "sweepPage · Page A" }, tokens.text, TextStyle { size: 20.0, weight: 700, align: 0, ..TextStyle::default() });
                    let sr = f.reserve(22.0);
                    f.styled_text(sr, "Turn: 4-color wave band page transition", tokens.text_muted, TextStyle { size: 13.0, align: 0, ..TextStyle::default() });
                    let edges = [
                        GlassTabOption::new("Right"),
                        GlassTabOption::new("Left"),
                        GlassTabOption::new("Top"),
                        GlassTabOption::new("Bottom"),
                    ];
                    let _ = f.glass_tabs(140, &edges, &mut self.sweep_from_idx, GlassTabsOptions { tempo, ..Default::default() });
                    let from = match self.sweep_from_idx {
                        1 => SweepFrom::Left,
                        2 => SweepFrom::Top,
                        3 => SweepFrom::Bottom,
                        _ => SweepFrom::Right,
                    };
                    if f.glass_button_with(141, "Trigger Wave Sweep", GlassButtonOptions { material: GlassMaterial::Tinted, tint: Some(Color(236, 72, 153, 255)), size: GlassButtonSize::Lg, tempo, ..Default::default() }).clicked {
                        let pal = if page_b { SweepPalette::OCEAN } else { SweepPalette::SUNSET };
                        self.sweep.trigger(from, pal, now);
                    }
                    if f.glass_button_with(142, "Toggle Dark / Light", GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() }).clicked {
                        self.dark = !self.dark;
                    }
                });
            },
            |inner, vp| {
                let t = if dark { GlassTokens::DARK } else { GlassTokens::LIGHT };
                let card = Rect { x: vp.x + 24.0, y: vp.y + 48.0, width: (vp.width - 48.0).max(180.0), height: 150.0 };
                inner.glass_card_at(card, GlassCardOptions { live: true, ..Default::default() }, |cf, r| {
                    cf.styled_text(r, if page_b { "Arrived on Page A!" } else { "Arrived on Page B!" }, t.text, TextStyle { size: 20.0, weight: 700, align: 1, ..TextStyle::default() });
                });
            },
        );
        if was_sweeping && phase == SweepPhase::Complete {
            self.sweep_page_b = !self.sweep_page_b;
            sweep.reset();
        }
        if self.sweep.phase == SweepPhase::Idle && sweep.phase != SweepPhase::Idle {
            self.sweep = sweep;
        } else if sweep.phase != self.sweep.phase {
            self.sweep = sweep;
        }
    }

    fn render_clean_preview(
        &mut self,
        f: &mut Frame<'_>,
        viewport: Rect,
        idx: u32,
        tempo: GlassTempo,
        tokens: GlassTokens,
    ) {
        let now = f.time();
        // Exact upstream `#0a0a0a` stage background; radial 13x7 grid only on demos that render it upstream.
        f.paint_rect(viewport, 0.0, Color(10, 10, 10, 255));
        if matches!(idx, 0 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 14 | 18 | 19 | 20) {
            let (cols, rows) = match idx { 11 => (15, 13), 9 => (13, 9), _ => (13, 7) };
            let cell = 40.0;
            let grid_w = cols as f32 * cell;
            let grid_h = rows as f32 * cell;
            let gx0 = viewport.x + (viewport.width - grid_w) * 0.5;
            let gy0 = viewport.y + (viewport.height - grid_h) * 0.5 + if idx == 20 { 14.0 } else { 0.0 };
            for row in 0..rows {
                for col in 0..cols {
                    let dx = (col as f32 - (cols as f32 - 1.0) * 0.5) / (cols as f32 * 0.5);
                    let dy = (row as f32 - (rows as f32 - 1.0) * 0.5) / (rows as f32 * 0.5);
                    let fade = ((1.0 - dx.hypot(dy)) / 0.45).clamp(0.0, 1.0);
                    if fade <= 0.01 {
                        continue;
                    }
                    let x = gx0 + col as f32 * cell;
                    let y = gy0 + row as f32 * cell;
                    let c = Color(255, 255, 255, (25.5 * fade).round() as u8);
                    f.paint_rect(Rect { x, y, width: cell, height: 1.0 }, 0.0, c);
                    f.paint_rect(Rect { x, y, width: 1.0, height: cell }, 0.0, c);
                }
            }
        }

        let cx = viewport.x + viewport.width * 0.5;
        let cy = viewport.y + viewport.height * 0.5;
        let center_rect = |w: f32, h: f32| Rect {
            x: cx - w * 0.5,
            y: cy - h * 0.5,
            width: w,
            height: h,
        };

        match idx {
            // 0: GlassButton — exact `size="xl" tint={0}` Play icon + "Play" pill (133 x 64)
            0 => {
                let _ = f.glass_button_layer_at(
                    1,
                    center_rect(133.0, 64.0),
                    "Play",
                    Some(GlassIcon::Play),
                    0.0,
                    &mut self.btn_layer,
                    GlassButtonOptions {
                        material: GlassMaterial::Clear,
                        size: GlassButtonSize::Xl,
                        tempo,
                        ..Default::default()
                    },
                );
            }
            // 1: GlassActionButton — exact `glass-action-button-basic.tsx` (#0a6cff blue + "Deploy to production" + blue ring sweep + "Start over")
            1 => {
                let blue_wave = SweepPalette([
                    Color(11, 63, 184, 255),
                    Color(10, 108, 255, 255),
                    Color(90, 169, 255, 255),
                    Color(214, 233, 255, 255),
                ]);
                if self.action_state == GlassActionState::Pending && now - self.action_started >= 1.85 {
                    self.action_state = GlassActionState::Done;
                    self.sweep.duration = 3.93;
                    self.sweep.source = Rect { x: cx - 127.0, y: cy - 46.0, width: 254.0, height: 48.0 };
                    self.sweep.trigger(SweepFrom::Center, blue_wave, now);
                }
                let mut sweep = self.sweep;
                let was_sweeping = sweep.phase == SweepPhase::Sweeping;
                let act_state = self.action_state;
                let clicked_action = std::cell::Cell::new(false);
                let clicked_reset = std::cell::Cell::new(false);
                let draw_ui = |inner: &mut Frame<'_>, st: GlassActionState| {
                    let btn_r = Rect { x: cx - 127.0, y: cy - 46.0, width: 254.0, height: 48.0 };
                    if inner
                        .glass_action_button_at(
                            10,
                            btn_r,
                            st,
                            GlassActionButtonOptions {
                                idle_label: "Deploy to production",
                                pending_label: "Deploying",
                                done_label: "Deployed",
                                material: GlassMaterial::Tinted,
                                tint: Some(Color(10, 108, 255, 255)),
                                enabled: true,
                                tempo,
                                ..Default::default()
                            },
                        )
                        .clicked
                        && st == GlassActionState::Idle
                    {
                        clicked_action.set(true);
                    }
                    let reset_r = Rect { x: cx - 56.0, y: cy + 24.0, width: 112.0, height: 24.0 };
                    let reset_hov = inner.input().pointer.is_some_and(|p| reset_r.contains(p));
                    let reset_col = if reset_hov { Color(255, 255, 255, 255) } else { Color(163, 163, 163, 255) };
                    inner.styled_text(reset_r, "↻  Start over", reset_col, TextStyle { size: 14.0, weight: 400, align: 1, ..TextStyle::default() });
                    if reset_hov && inner.input().released {
                        clicked_reset.set(true);
                    }
                };
                let phase = f.glass_sweep_page(
                    viewport,
                    &mut sweep,
                    tempo,
                    |inner, _vp| draw_ui(inner, act_state),
                    |inner, _vp| draw_ui(inner, GlassActionState::Done),
                );
                if clicked_action.get() {
                    self.action_state = GlassActionState::Pending;
                    self.action_started = now;
                    sweep.source = Rect { x: cx - 127.0, y: cy - 46.0, width: 254.0, height: 48.0 };
                    sweep.begin_lean(SweepFrom::Center, blue_wave, now);
                }
                if clicked_reset.get() {
                    self.action_state = GlassActionState::Idle;
                    sweep.reset();
                }
                if was_sweeping && phase == SweepPhase::Complete {
                    sweep.reset();
                }
                self.sweep = sweep;
            }
            // 2: GlassTabs — exact `glass-tabs-basic.tsx` ("52.1 km" NumberFlow rolling digits, "Distance this week", 284.5x48 Day/Week/Month/Year)
            2 => {
                let opts = [
                    GlassTabOption::new("Day"),
                    GlassTabOption::new("Week"),
                    GlassTabOption::new("Month"),
                    GlassTabOption::new("Year"),
                ];
                let prev_sel = self.tab_h.min(3);
                let _ = f.glass_tabs_at(20, Rect { x: cx - 142.25, y: cy + 52.0, width: 284.5, height: 48.0 }, &opts, &mut self.tab_h, GlassTabsOptions { tempo, ..Default::default() });
                let i = self.tab_h.min(3);
                if i != prev_sel {
                    self.tab_prev = prev_sel;
                    self.tab_changed_at = now;
                }

                let nums = ["8.4", "52.1", "214", "2,480"];
                let vals = [8.4_f32, 52.1, 214.0, 2480.0];
                let labels = ["Distance this day", "Distance this week", "Distance this month", "Distance this year"];
                let cur_str = nums[i];
                let old_str = nums[self.tab_prev.min(3)];
                let increasing = vals[i] >= vals[self.tab_prev.min(3)];
                let digit_w = 34.0_f32;
                let punct_w = 16.0_f32;
                let measure_nf = |s: &str| -> f32 {
                    s.chars().map(|c| if c.is_ascii_digit() { digit_w } else { punct_w }).sum()
                };
                let target_num_w = measure_nf(cur_str);
                let num_w = f
                    .animate_spring(21, 1, target_num_w, target_num_w, Spring::from_omega_zeta(16.0, 0.90))
                    .value;
                let km_w = 36.0_f32;
                let total_w = num_w + 6.0 + km_w;
                let nx = cx - total_w * 0.5;
                let ny = cy - 92.0;
                let line_h = 66.0_f32;
                let num_style = TextStyle { size: 58.0, weight: 600, align: 1, ..TextStyle::default() };

                // NumberFlow odometer spin (`0.55s cubic-bezier(0.22, 1, 0.36, 1)`).
                let dur = if matches!(tempo, GlassTempo::Quick) { 0.35 } else { 0.55 };
                let elapsed = (now - self.tab_changed_at).max(0.0) as f32;
                let raw_p = (elapsed / dur).clamp(0.0, 1.0);
                let p = if raw_p < 1.0 {
                    f.request_animation();
                    timing::Easing::Cubic([0.22, 1.0, 0.36, 1.0]).sample(raw_p)
                } else {
                    1.0
                };

                let cur_chars: Vec<char> = cur_str.chars().collect();
                let old_chars: Vec<char> = old_str.chars().collect();
                let clip_r = Rect { x: nx - 12.0, y: ny, width: num_w + 24.0, height: line_h };
                f.within_rounded_layer(clip_r, 0.0, |inner| {
                    let mut x = nx;
                    for (ci, &ch) in cur_chars.iter().enumerate() {
                        let cw = if ch.is_ascii_digit() { digit_w } else { punct_w };
                        if p >= 0.999 || self.tab_prev == i {
                            let s = ch.to_string();
                            inner.styled_text(Rect { x, y: ny, width: cw, height: line_h }, &s, Color(255, 255, 255, 255), num_style);
                        } else if let Some(d_to) = ch.to_digit(10) {
                            let d_from = old_chars
                                .get(ci)
                                .and_then(|c| c.to_digit(10))
                                .unwrap_or(if increasing { (d_to + 7) % 10 } else { (d_to + 3) % 10 });
                            let steps = if increasing {
                                let d = (d_to as i32 - d_from as i32).rem_euclid(10);
                                if d == 0 { 10 } else { d }
                            } else {
                                let d = (d_from as i32 - d_to as i32).rem_euclid(10);
                                -if d == 0 { 10 } else { d }
                            };
                            let pos = d_from as f32 + steps as f32 * p;
                            let base = pos.floor() as i32;
                            for k in -1..=2 {
                                let idx_d = base + k;
                                let off = idx_d as f32 - pos;
                                let dy = off * line_h * 0.92;
                                let alpha = (1.0 - off.abs() * 0.95).clamp(0.0, 1.0);
                                if alpha > 0.02 {
                                    let dig = idx_d.rem_euclid(10);
                                    let s = dig.to_string();
                                    inner.styled_text(
                                        Rect { x, y: ny + dy, width: cw, height: line_h },
                                        &s,
                                        Color(255, 255, 255, (255.0 * alpha).round() as u8),
                                        num_style,
                                    );
                                }
                            }
                        } else {
                            let dy = (1.0 - p) * if increasing { 18.0 } else { -18.0 };
                            let s = ch.to_string();
                            inner.styled_text(
                                Rect { x, y: ny + dy, width: cw, height: line_h },
                                &s,
                                Color(255, 255, 255, (255.0 * p).round() as u8),
                                num_style,
                            );
                        }
                        x += cw;
                    }
                });

                f.styled_text(Rect { x: nx + num_w + 6.0, y: ny + 32.0, width: km_w, height: 28.0 }, "km", Color(142, 142, 142, 255), TextStyle { size: 24.0, weight: 500, align: 0, ..TextStyle::default() });
                f.styled_text(Rect { x: cx - 160.0, y: cy, width: 320.0, height: 20.0 }, labels[i], Color(161, 161, 161, 255), TextStyle { size: 14.0, weight: 400, align: 1, ..TextStyle::default() });
            }
            // 3: GlassBadge — exact `glass-badge-basic.tsx` (320x135.5 bordered card + 64x22 orange "New" corner badge)
            3 => {
                let card = center_rect(320.0, 135.5);
                f.paint_rect(card, 28.0, Color(255, 255, 255, 51));
                f.paint_rect(card.inset(1.0), 27.0, Color(10, 10, 10, 255));
                f.styled_text(
                    Rect { x: card.x + 25.0, y: card.y + 25.0, width: 270.0, height: 32.0 },
                    "Aralık",
                    Color(255, 255, 255, 255),
                    TextStyle { size: 24.0, weight: 400, align: 0, ..TextStyle::default() },
                );
                f.styled_text(
                    Rect { x: card.x + 25.0, y: card.y + 65.0, width: 270.0, height: 22.0 },
                    "Sliders, switches and checkboxes, now in",
                    Color(161, 161, 161, 255),
                    TextStyle { size: 14.0, weight: 400, align: 0, ..TextStyle::default() },
                );
                f.styled_text(
                    Rect { x: card.x + 25.0, y: card.y + 87.5, width: 270.0, height: 22.0 },
                    "liquid glass.",
                    Color(161, 161, 161, 255),
                    TextStyle { size: 14.0, weight: 400, align: 0, ..TextStyle::default() },
                );
                let _ = f.glass_badge_at(
                    30,
                    Rect { x: card.x + card.width - 55.0, y: card.y - 9.0, width: 64.0, height: 22.0 },
                    "New",
                    GlassBadgeOptions {
                        material: GlassMaterial::Tinted,
                        tint: Some(Color(234, 88, 12, 255)),
                        speed: 28.0,
                        flow: true,
                        hover_bounds: Some(card),
                        tempo,
                    },
                );
            }
            // 4: GlassSlideToConfirm — matches `glass-slide-to-confirm-compact.tsx` (256x96, xl, "Send" / "Sending" / "Sent")
            4 => {
                if self.slide_default.state == GlassSlideState::Pending && now - self.slide_default_at >= 1.4 {
                    self.slide_default.mark_done();
                    self.slide_default_at = now;
                } else if self.slide_default.state == GlassSlideState::Done && now - self.slide_default_at >= 2.6 {
                    self.slide_default.reset();
                }
                let (_, c) = f.glass_slide_to_confirm_at(
                    40,
                    center_rect(256.0, 96.0),
                    &mut self.slide_default,
                    GlassSlideToConfirmOptions {
                        idle_label: "Send",
                        pending_label: "Sending",
                        done_label: "Sent",
                        size: GlassSlideSize::ExtraLarge,
                        tempo,
                        ..Default::default()
                    },
                );
                if c {
                    self.slide_default_at = now;
                }
            }
            // 5: GlassCard — matches `glass-card-basic.tsx` (two animated scrolling color pill rows behind Istanbul + Calendar live GlassCards)
            5 => {
                let colours = [
                    Color(10, 132, 255, 255),
                    Color(255, 107, 61, 255),
                    Color(48, 209, 88, 255),
                    Color(255, 55, 95, 255),
                    Color(255, 214, 10, 255),
                    Color(191, 90, 242, 255),
                ];
                let pill_w = 96.0;
                let pill_h = 48.0;
                let gap = 12.0;
                let stride = pill_w + gap;
                let cycle = colours.len() as f32 * stride;
                let row1_y = cy - pill_h - 6.0;
                let row2_y = cy + 6.0;
                let off1 = -((now as f32 * (cycle * 2.0 / 40.0)) % cycle);
                let off2 = ((now as f32 * (cycle * 2.0 / 48.0)) % cycle) - cycle;
                for row_idx in 0..2 {
                    let y = if row_idx == 0 { row1_y } else { row2_y };
                    let off = if row_idx == 0 { off1 - 28.4 } else { off2 + 67.7 };
                    let shift = if row_idx == 0 { 0 } else { 3 };
                    let mut x = viewport.x + off - cycle;
                    let mut k = 0usize;
                    while x < viewport.x + viewport.width + stride {
                        let col = colours[(k + shift) % colours.len()];
                        f.paint_rect(Rect { x, y, width: pill_w, height: pill_h }, pill_h * 0.5, col);
                        x += stride;
                        k += 1;
                    }
                }
                // Match upstream 10% left/right SVG fade mask on the scrolling pill rows!
                let fade_w = viewport.width * 0.10;
                let strips = 32usize;
                let sw = fade_w / strips as f32;
                let band_y = row1_y - 2.0;
                let band_h = pill_h * 2.0 + 16.0;
                for s in 0..strips {
                    let frac = 1.0 - (s as f32 + 0.5) / strips as f32;
                    let a = (255.0 * frac).round() as u8;
                    f.paint_rect(Rect { x: viewport.x + s as f32 * sw, y: band_y, width: sw + 0.5, height: band_h }, 0.0, Color(10, 10, 10, a));
                    f.paint_rect(Rect { x: viewport.x + viewport.width - (s as f32 + 1.0) * sw, y: band_y, width: sw + 0.5, height: band_h }, 0.0, Color(10, 10, 10, a));
                }
                // Request continuous frame updates for live scrolling pill rows.
                f.request_animation();

                // Two live cards side by side (176x176 + 256x176 with 20px gap)
                let show_two = viewport.width >= 452.0;
                let left_r = if show_two {
                    Rect { x: cx - 226.0, y: cy - 88.0, width: 176.0, height: 176.0 }
                } else {
                    center_rect(176.0, 176.0)
                };
                let _ = f.glass_card_at(left_r, GlassCardOptions { live: true, padding: 17.0, ..Default::default() }, |cf, r| {
                    cf.styled_text(Rect { x: r.x, y: r.y, width: r.width, height: 19.5 }, "Istanbul", Color(255, 255, 255, 255), TextStyle { size: 13.0, weight: 600, align: 0, ..TextStyle::default() });
                    cf.styled_text(Rect { x: r.x, y: r.y + 21.5, width: r.width, height: 44.0 }, "16°", Color(255, 255, 255, 255), TextStyle { size: 44.0, weight: 300, align: 0, ..TextStyle::default() });
                    cf.styled_text(Rect { x: r.x, y: r.y + r.height - 50.0, width: r.width, height: 16.0 }, "☁", Color(255, 255, 255, 255), TextStyle { size: 15.0, weight: 600, align: 0, ..TextStyle::default() });
                    cf.styled_text(Rect { x: r.x, y: r.y + r.height - 33.0, width: r.width, height: 16.5 }, "Cloudy", Color(255, 255, 255, 255), TextStyle { size: 12.0, weight: 600, align: 0, ..TextStyle::default() });
                    cf.styled_text(Rect { x: r.x, y: r.y + r.height - 16.5, width: r.width, height: 16.5 }, "H:19° L:15°", Color(255, 255, 255, 153), TextStyle { size: 12.0, weight: 600, align: 0, ..TextStyle::default() });
                });
                if show_two {
                    let right_r = Rect { x: cx - 30.0, y: cy - 88.0, width: 256.0, height: 176.0 };
                    let _ = f.glass_card_at(right_r, GlassCardOptions { live: true, padding: 21.0, ..Default::default() }, |cf, r| {
                        cf.styled_text(Rect { x: r.x, y: r.y + 14.0, width: r.width - 54.0, height: 21.0 }, "Thursday", Color(255, 255, 255, 255), TextStyle { size: 14.0, weight: 600, align: 0, ..TextStyle::default() });
                        cf.styled_text(Rect { x: r.x + r.width - 54.0, y: r.y, width: 54.0, height: 34.0 }, "10", Color(255, 255, 255, 255), TextStyle { size: 34.0, weight: 600, align: 2, ..TextStyle::default() });
                        // Event 1
                        let e1y = r.y + 60.5;
                        cf.paint_rect(Rect { x: r.x, y: e1y, width: 4.0, height: 32.0 }, 2.0, Color(10, 132, 255, 255));
                        cf.styled_text(Rect { x: r.x + 14.0, y: e1y, width: r.width - 14.0, height: 16.3 }, "Design review", Color(255, 255, 255, 255), TextStyle { size: 13.0, weight: 600, align: 0, ..TextStyle::default() });
                        cf.styled_text(Rect { x: r.x + 14.0, y: e1y + 16.3, width: r.width - 14.0, height: 16.5 }, "10:00 · Studio", Color(255, 255, 255, 153), TextStyle { size: 11.0, weight: 500, align: 0, ..TextStyle::default() });
                        // Event 2
                        let e2y = r.y + 101.3;
                        cf.paint_rect(Rect { x: r.x, y: e2y, width: 4.0, height: 32.0 }, 2.0, Color(255, 107, 61, 255));
                        cf.styled_text(Rect { x: r.x + 14.0, y: e2y, width: r.width - 14.0, height: 16.3 }, "Team standup", Color(255, 255, 255, 255), TextStyle { size: 13.0, weight: 600, align: 0, ..TextStyle::default() });
                        cf.styled_text(Rect { x: r.x + 14.0, y: e2y + 16.3, width: r.width - 14.0, height: 16.5 }, "14:30 · Room 4", Color(255, 255, 255, 153), TextStyle { size: 11.0, weight: 500, align: 0, ..TextStyle::default() });
                    });
                }
            }
            // 6: GlassButtonGroup — exact `glass-button-group-basic.tsx`:
            // Back (`bg-neutral-900`, reveal="Back") + Archive/Report (`bg-white`, `@min-[440px]:[--glass-open:1]`)
            // + Snooze (`material="clear"`, reveal="Snooze", 42x42) + More (`bg-white` 52x40 `<GlassMenu>`).
            6 => {
                // Container query `@min-[440px]:[--glass-open:1]` in `max-w-xl w-full`!
                let always_open_mid = viewport.width >= 440.0;
                let back_items = [GlassRevealItem {
                    id: 601,
                    icon: GlassIcon::ArrowLeft,
                    reveal: "Back",
                    word_width: 34.0,
                    always_open: false,
                    enabled: true,
                }];
                let mid_items = [
                    GlassRevealItem {
                        id: 602,
                        icon: GlassIcon::Archive,
                        reveal: "Archive",
                        word_width: 51.19,
                        always_open: always_open_mid,
                        enabled: true,
                    },
                    GlassRevealItem {
                        id: 603,
                        icon: GlassIcon::Flag,
                        reveal: "Report",
                        word_width: 45.77,
                        always_open: always_open_mid,
                        enabled: true,
                    },
                ];
                let snooze_items = [GlassRevealItem {
                    id: 604,
                    icon: GlassIcon::Clock,
                    reveal: "Snooze",
                    word_width: 51.0,
                    always_open: false,
                    enabled: true,
                }];

                let back_sz = self.group_back.measure_and_step(f, &back_items, 0.0);
                let mid_sz = self.group_mid.measure_and_step(f, &mid_items, 0.0);
                let snooze_sz = self.group_snooze.measure_and_step(f, &snooze_items, 1.0);
                let more_sz = [52.0_f32, 40.0_f32];
                let gap = 8.0_f32; // gap-2
                let total_w = back_sz[0] + gap + mid_sz[0] + gap + snooze_sz[0] + gap + more_sz[0];

                let x_back = cx - total_w * 0.5;
                let x_mid = x_back + back_sz[0] + gap;
                let x_snooze = x_mid + mid_sz[0] + gap;
                let x_more = x_snooze + snooze_sz[0] + gap;

                let back_rect = Rect { x: x_back, y: cy - back_sz[1] * 0.5, width: back_sz[0], height: back_sz[1] };
                let mid_rect = Rect { x: x_mid, y: cy - mid_sz[1] * 0.5, width: mid_sz[0], height: mid_sz[1] };
                let snooze_rect = Rect { x: x_snooze, y: cy - snooze_sz[1] * 0.5, width: snooze_sz[0], height: snooze_sz[1] };
                let more_rect = Rect { x: x_more, y: cy - more_sz[1] * 0.5, width: more_sz[0], height: more_sz[1] };

                // 1. Back (`bg-neutral-900 text-white`)
                let _ = f.glass_reveal_group_body(
                    back_rect,
                    &back_items,
                    &mut self.group_back,
                    GlassRevealGroupOptions {
                        material: GlassMaterial::Tinted,
                        tint: Some(Color(23, 23, 23, 255)),
                        foreground: Color(255, 255, 255, 255),
                        clear_frost: 0.6,
                        border_pad: 0.0,
                        pull: true,
                    },
                );

                // 2. Archive | Report (`bg-white text-neutral-900`)
                if let Some(i) = f.glass_reveal_group_body(
                    mid_rect,
                    &mid_items,
                    &mut self.group_mid,
                    GlassRevealGroupOptions {
                        material: GlassMaterial::Tinted,
                        tint: Some(Color(255, 255, 255, 255)),
                        foreground: Color(23, 23, 23, 255),
                        clear_frost: 0.6,
                        border_pad: 0.0,
                        pull: true,
                    },
                ) {
                    self.group_h = i;
                }

                // 3. Snooze (`material="clear"`, 42x42, bends grid & mirrors white pills beside it!)
                let _ = f.glass_reveal_group_body(
                    snooze_rect,
                    &snooze_items,
                    &mut self.group_snooze,
                    GlassRevealGroupOptions {
                        material: GlassMaterial::Clear,
                        tint: None,
                        foreground: Color(255, 255, 255, 255),
                        clear_frost: 0.6,
                        border_pad: 1.0,
                        pull: true,
                    },
                );

                // 4. More (`...`) inside `<GlassMenu>` (`opening: 'grow'`, white `data-glass-fill`!)
                let more_items = [
                    GlassMenuGrowItem::Action { id: 611, icon: Some(GlassIcon::MailOpen), label: "Mark as read", destructive: false, disabled: false },
                    GlassMenuGrowItem::Action { id: 612, icon: Some(GlassIcon::Tag), label: "Add label", destructive: false, disabled: false },
                    GlassMenuGrowItem::Action { id: 613, icon: Some(GlassIcon::BellOff), label: "Mute thread", destructive: false, disabled: false },
                    GlassMenuGrowItem::Separator,
                    GlassMenuGrowItem::Action { id: 614, icon: Some(GlassIcon::Trash), label: "Delete", destructive: true, disabled: false },
                ];
                let _ = f.glass_menu_grow_at(
                    610,
                    more_rect,
                    "More",
                    &more_items,
                    &mut self.group_more_menu,
                    GlassMenuGrowOptions {
                        side: GlassPopupSide::Bottom,
                        align: GlassPopupAlign::End,
                        side_offset: 8.0,
                        min_width: 176.0,
                        anchor_fill: Some(Color(255, 255, 255, 255)),
                        trigger_icon: GlassIcon::Ellipsis,
                        trigger_fg: Color(23, 23, 23, 255),
                        tempo,
                    },
                );
            }
            // 7: GlassDropdownMenu — exact `glass-dropdown-menu-basic.tsx` (131x48 clear "Options ⌄" morphing via verbatim MORPH engine into 176x181 dark card)
            7 => {
                let items: [(u64, Option<GlassIcon>, &str, bool); 4] = [
                    (71, None, "Rename", false),
                    (72, None, "Duplicate", false),
                    (73, Some(GlassIcon::Share), "Share", false),
                    (74, Some(GlassIcon::Trash), "Delete", true),
                ];
                let anchor = center_rect(131.0, 48.0);
                let reveal_t = self.dd_state.label_reveal_elapsed();
                let mut picked = None;
                let _ = f.glass_popup_morph_with_trigger(
                    75,
                    anchor,
                    "Options",
                    [176.0, 181.0],
                    &mut self.dd_state,
                    None,
                    tempo,
                    |tf, body, alpha| {
                        tf.glass_popup_text(
                            Rect { x: body.x + 24.0, y: body.y, width: body.width - 48.0, height: body.height },
                            "Options",
                            Color(255, 255, 255, 255),
                            TextStyle { size: 15.0, weight: 600, align: 0, ..TextStyle::default() },
                            alpha,
                            reveal_t,
                        );
                        // Crisp ChevronDownIcon at 60% opacity, revealing after the letters (`index = 7`).
                        let (gp, gb) = Frame::glass_popup_glyph_reveal(7, reveal_t);
                        let chx = body.x + body.width - 28.0;
                        let chy = body.y + body.height * 0.5;
                        let c_v = (255.0 * gb).round() as u8;
                        let ch_col = Color(c_v, c_v, c_v, (153.0 * alpha * gp).round() as u8);
                        if ch_col.3 > 2 {
                            tf.paint_line([chx - 4.0, chy - 2.0], [chx, chy + 2.5], 1.5, ch_col);
                            tf.paint_line([chx, chy + 2.5], [chx + 4.0, chy - 2.0], 1.5, ch_col);
                        }
                    },
                    |pf, panel, alpha, allow_hover| {
                        let mut y = panel.y + 6.0;
                        for (idx, (iid, icon, label, destructive)) in items.iter().enumerate() {
                            if idx == 3 {
                                pf.paint_rect(
                                    Rect { x: panel.x + 12.0, y: y + 4.0, width: panel.width - 24.0, height: 1.0 },
                                    0.0,
                                    Color(255, 255, 255, (28.0 * alpha).round() as u8),
                                );
                                y += 9.0;
                            }
                            let row = Rect { x: panel.x + 6.0, y, width: panel.width - 12.0, height: 40.0 };
                            let hov = pf.input().pointer.is_some_and(|p| row.contains(p));
                            if hov && allow_hover {
                                pf.paint_rect(row, 18.0, Color(255, 255, 255, (28.0 * alpha).round() as u8));
                            }
                            let fg = if *destructive {
                                Color(248, 113, 113, 255).opacity(alpha)
                            } else {
                                Color(255, 255, 255, 255).opacity(alpha)
                            };
                            if let Some(ic) = icon {
                                ic.paint(pf, Rect { x: row.x + 12.0, y: row.y + 12.0, width: 16.0, height: 16.0 }, fg);
                            } else if idx == 0 {
                                // Pencil icon
                                let ix = row.x + 12.0;
                                let iy = row.y + 12.0;
                                pf.paint_line([ix + 3.0, iy + 13.0], [ix + 13.0, iy + 3.0], 1.4, fg);
                                pf.paint_line([ix + 10.0, iy + 2.0], [ix + 14.0, iy + 6.0], 1.4, fg);
                                pf.paint_line([ix + 2.0, iy + 14.0], [ix + 6.0, iy + 13.0], 1.4, fg);
                            } else if idx == 1 {
                                // Copy icon
                                let ix = row.x + 12.0;
                                let iy = row.y + 12.0;
                                pf.paint_line([ix + 5.0, iy + 5.0], [ix + 13.0, iy + 5.0], 1.3, fg);
                                pf.paint_line([ix + 13.0, iy + 5.0], [ix + 13.0, iy + 13.0], 1.3, fg);
                                pf.paint_line([ix + 13.0, iy + 13.0], [ix + 5.0, iy + 13.0], 1.3, fg);
                                pf.paint_line([ix + 5.0, iy + 13.0], [ix + 5.0, iy + 5.0], 1.3, fg);
                                pf.paint_line([ix + 2.5, iy + 10.0], [ix + 2.5, iy + 2.5], 1.3, fg);
                                pf.paint_line([ix + 2.5, iy + 2.5], [ix + 10.0, iy + 2.5], 1.3, fg);
                            }
                            pf.styled_text(
                                Rect { x: row.x + 36.0, y: row.y, width: row.width - 44.0, height: row.height },
                                label,
                                fg,
                                TextStyle { size: 14.0, weight: 400, align: 0, ..TextStyle::default() },
                            );
                            let _ = iid;
                            if hov && pf.input().released {
                                picked = Some(idx);
                            }
                            y += 40.0;
                        }
                    },
                );
                if picked.is_some() {
                    self.dd_state.close();
                }
            }
            // 8: GlassPopover — exact `glass-popover-basic.tsx` (141x48 "Remind me" morphing via verbatim MORPH engine into 288x249.5 card)
            8 => {
                let times = [
                    (81u64, GlassIcon::Clock, "In an hour"),
                    (82u64, GlassIcon::Moon, "Tonight at 8"),
                    (83u64, GlassIcon::Sun, "Tomorrow morning"),
                ];
                let trig_text = self
                    .pop_picked
                    .and_then(|i| times.get(i))
                    .map(|t| t.2)
                    .unwrap_or("Remind me");
                let anchor = center_rect(141.0, 48.0);
                let pop_reveal = self.pop_state.label_reveal_elapsed();
                let mut picked_now = None;
                let _ = f.glass_popup_morph_with_trigger(
                    85,
                    anchor,
                    trig_text,
                    [288.0, 249.5],
                    &mut self.pop_state,
                    None,
                    tempo,
                    |tf, body, alpha| {
                        let (ip, ib) = Frame::glass_popup_glyph_reveal(0, pop_reveal);
                        let iv = (255.0 * ib).round() as u8;
                        let ic_col = Color(iv, iv, iv, (255.0 * alpha * ip).round() as u8);
                        if ic_col.3 > 2 {
                            GlassIcon::Clock.paint(tf, Rect { x: body.x + 20.0, y: body.y + (body.height - 16.0) * 0.5, width: 16.0, height: 16.0 }, ic_col);
                        }
                        tf.glass_popup_text(
                            Rect { x: body.x + 42.0, y: body.y, width: body.width - 54.0, height: body.height },
                            trig_text,
                            Color(255, 255, 255, 255),
                            TextStyle { size: 15.0, weight: 600, align: 0, ..TextStyle::default() },
                            alpha,
                            pop_reveal,
                        );
                    },
                    |pf, panel, alpha, allow_hover| {
                        let inner = panel.inset(20.0);
                        pf.styled_text(
                            Rect { x: inner.x, y: inner.y, width: inner.width, height: 22.0 },
                            "Remind me",
                            Color(255, 255, 255, 255).opacity(alpha),
                            TextStyle { size: 15.0, weight: 600, align: 0, ..TextStyle::default() },
                        );
                        pf.styled_text(
                            Rect { x: inner.x, y: inner.y + 26.0, width: inner.width, height: 18.0 },
                            "We will send one notification, then leave",
                            Color(163, 163, 163, 255).opacity(alpha),
                            TextStyle { size: 13.0, weight: 400, align: 0, ..TextStyle::default() },
                        );
                        pf.styled_text(
                            Rect { x: inner.x, y: inner.y + 44.0, width: inner.width, height: 18.0 },
                            "you alone.",
                            Color(163, 163, 163, 255).opacity(alpha),
                            TextStyle { size: 13.0, weight: 400, align: 0, ..TextStyle::default() },
                        );
                        for (idx, (bid, icon, lbl)) in times.iter().enumerate() {
                            let br = Rect {
                                x: inner.x,
                                y: inner.y + 68.0 + idx as f32 * 42.0,
                                width: inner.width,
                                height: 36.0,
                            };
                            let hov = pf.input().pointer.is_some_and(|p| br.contains(p));
                            pf.paint_rect(
                                br,
                                18.0,
                                Color(255, 255, 255, ((if hov && allow_hover { 42.0 } else { 26.0 }) * alpha).round() as u8),
                            );
                            let fg = Color(255, 255, 255, 255).opacity(alpha);
                            icon.paint(pf, Rect { x: br.x + 14.0, y: br.y + 10.0, width: 16.0, height: 16.0 }, fg);
                            pf.styled_text(
                                Rect { x: br.x + 38.0, y: br.y, width: br.width - 50.0, height: br.height },
                                lbl,
                                fg,
                                TextStyle { size: 13.5, weight: 500, align: 0, ..TextStyle::default() },
                            );
                            let _ = bid;
                            if hov && pf.input().released {
                                picked_now = Some(idx);
                            }
                        }
                    },
                );
                if let Some(i) = picked_now {
                    self.pop_picked = Some(i);
                    self.pop_state.close();
                }
            }
            // 9: GlassMenu — exact `glass-menu-basic.tsx` (48x48 clear "⋯" growing via `glass_menu_grow_at` into 176x221 menu!)
            9 => {
                let items = [
                    GlassMenuGrowItem::Action { id: 91, icon: Some(GlassIcon::Heart), label: "Save to library", destructive: false, disabled: false },
                    GlassMenuGrowItem::Action { id: 92, icon: Some(GlassIcon::Share), label: "Share", destructive: false, disabled: false },
                    GlassMenuGrowItem::Action { id: 93, icon: Some(GlassIcon::Download), label: "Download", destructive: false, disabled: false },
                    GlassMenuGrowItem::Submenu {
                        id: 94,
                        icon: Some(GlassIcon::Folder),
                        label: "Move to",
                        items: &["Favourites", "Archive", "New folder…"],
                        disabled: false,
                    },
                    GlassMenuGrowItem::Separator,
                    GlassMenuGrowItem::Action { id: 95, icon: Some(GlassIcon::Trash), label: "Delete", destructive: true, disabled: false },
                ];
                let anchor = center_rect(48.0, 48.0);
                let _ = f.glass_menu_grow_at(
                    96,
                    anchor,
                    "More",
                    &items,
                    &mut self.menu_state,
                    GlassMenuGrowOptions {
                        side: GlassPopupSide::Bottom,
                        align: GlassPopupAlign::Center,
                        side_offset: 8.0,
                        min_width: 176.0,
                        anchor_fill: None,
                        trigger_icon: GlassIcon::Ellipsis,
                        trigger_fg: Color(255, 255, 255, 255),
                        tempo,
                    },
                );
            }
            // 10: GlassDialog — matches `glass-dialog-basic.tsx` ("✎ Spring launch" -> "Rename Board" modal)
            10 => {
                let style = TextStyle { size: 15.0, weight: 600, align: 0, padding: 0.0, ..Default::default() };
                let text_w = f.text_width(&self.dlg_name, style);
                let trigger = center_rect(text_w + 80.0, 48.0);
                let response = f.glass_button_layer_at(100, trigger, "", None, 0.6, &mut self.btn_layer, GlassButtonOptions {
                    size: GlassButtonSize::Lg, material: GlassMaterial::Clear, tempo, ..Default::default()
                });
                let x = trigger.x + 24.0;
                let ink = tokens.text;
                for (from, to) in [
                    ([4.0, 16.0], [4.0, 6.0]), ([4.0, 6.0], [8.0, 0.8]),
                    ([8.0, 0.8], [12.0, 6.0]), ([12.0, 6.0], [12.0, 16.0]),
                    ([4.0, 6.0], [12.0, 6.0]), ([8.0, 7.0], [8.0, 16.0]),
                ] {
                    f.paint_line([x + from[0], cy - 8.0 + from[1]], [x + to[0], cy - 8.0 + to[1]], 1.4, ink);
                }
                f.styled_text(Rect { x: x + 26.0, width: text_w + 4.0, ..trigger }, &self.dlg_name, ink, style);
                if response.clicked {
                    self.dlg_draft = self.dlg_name.clone();
                    self.dlg_state.show();
                }
                let mut close_d = false;
                let mut save_d = false;
                let mut dlg = self.dlg_state;
                let dlg_is_open = dlg.open;
                let mut draft = self.dlg_draft.clone();
                f.glass_dialog(
                    105,
                    viewport,
                    &mut dlg,
                    GlassDialogOptions {
                        title: "Rename Board",
                        description: "Everyone on the team will see the new name.",
                        size: [448.0, 225.0],
                        tempo,
                        ..Default::default()
                    },
                    |df, b| {
                        // Live keyboard editing while dialog is open (`Enter` submits, `Backspace`/`Space`/chars edit).
                        if dlg_is_open {
                            if let Some(key) = df.input().key {
                                if key.pressed {
                                    match key.key {
                                        Key::Character('\u{8}') => { draft.pop(); }
                                        Key::Space => { draft.push(' '); }
                                        Key::Character(c) if !c.is_control() => { draft.push(c); }
                                        Key::Enter => { save_d = true; }
                                        _ => {}
                                    }
                                }
                            }
                        }
                        // Capsule input (`-mx-2 h-12 rounded-full bg-white/8 px-5`) — unclipped concentric 24px corners!
                        let full_x = b.x - 8.0;
                        let full_w = b.width + 16.0;
                        let inp_r = Rect { x: full_x, y: b.y + 4.0, width: full_w, height: 48.0 };
                        df.paint_rect(inp_r, 24.0, Color(255, 255, 255, 20));
                        let inp_style = TextStyle { size: 15.0, weight: 400, align: 0, ..TextStyle::default() };
                        df.styled_text(
                            Rect { x: inp_r.x + 20.0, y: inp_r.y, width: inp_r.width - 40.0, height: inp_r.height },
                            &draft,
                            Color(245, 245, 247, 255),
                            inp_style,
                        );
                        if dlg_is_open {
                            df.request_animation();
                            if ((df.input().time * 2.0) as i64) % 2 == 0 {
                                let cw = df.text_width(&draft, inp_style);
                                df.paint_rect(
                                    Rect { x: inp_r.x + 20.0 + cw + 1.0, y: inp_r.y + 15.0, width: 1.5, height: 18.0 },
                                    0.75,
                                    Color(255, 255, 255, 220),
                                );
                            }
                        }
                        // Footer: flat iOS 26 capsules (`bg-white/10` Cancel + `#0091ff` Save, `h-12`, `gap-2.5` = 10px, concentric with 38px outer corners!)
                        let btn_y = b.y + b.height - 48.0;
                        let half = (full_w - 10.0) * 0.5;
                        let c_r = Rect { x: full_x, y: btn_y, width: half, height: 48.0 };
                        let c_hov = df.input().pointer.is_some_and(|p| c_r.contains(p));
                        df.paint_rect(c_r, 24.0, Color(255, 255, 255, if c_hov { 38 } else { 26 }));
                        df.styled_text(c_r, "Cancel", Color(255, 255, 255, 255), TextStyle { size: 15.0, weight: 600, align: 1, ..TextStyle::default() });
                        if c_hov && df.input().released {
                            close_d = true;
                        }

                        let s_r = Rect { x: full_x + half + 10.0, y: btn_y, width: half, height: 48.0 };
                        let s_hov = df.input().pointer.is_some_and(|p| s_r.contains(p));
                        df.paint_rect(s_r, 24.0, if s_hov { Color(25, 160, 255, 255) } else { Color(0, 145, 255, 255) });
                        df.styled_text(s_r, "Save", Color(255, 255, 255, 255), TextStyle { size: 15.0, weight: 600, align: 1, ..TextStyle::default() });
                        if s_hov && df.input().released {
                            save_d = true;
                        }
                    },
                );
                self.dlg_draft = draft;
                if save_d {
                    let trimmed = self.dlg_draft.trim();
                    if !trimmed.is_empty() {
                        self.dlg_name = trimmed.to_string();
                    }
                    dlg.close();
                } else if close_d {
                    dlg.close();
                }
                self.dlg_state = dlg;
            }
            // 11: GlassAccordion — matches `glass-accordion-basic.tsx` (Five pillars + Prev/Next/Close glass buttons)
            11 => {
                let items = [
                    GlassAccordionItem { id: 110, title: "Shahada", content: "The testimony that there is no god but Allah, and that Muhammad is His messenger.", content_height: 48.0 },
                    GlassAccordionItem { id: 111, title: "Salah", content: "Five prayers a day, at dawn, noon, afternoon, sunset and night, facing the Kaaba.", content_height: 48.0 },
                    GlassAccordionItem { id: 112, title: "Zakat", content: "One fortieth of the savings held for a year, given to those in need.", content_height: 48.0 },
                    GlassAccordionItem { id: 113, title: "Sawm", content: "The fast of Ramadan: no food or drink from dawn until sunset, for a month.", content_height: 48.0 },
                    GlassAccordionItem { id: 114, title: "Hajj", content: "The pilgrimage to Mecca, once in a lifetime for those who are able to make it.", content_height: 48.0 },
                ];
                let stage_w = viewport.width.min(576.0);
                let stage_x = cx - stage_w * 0.5;
                let list_x = stage_x + 92.0;
                let list_w = (stage_w - 160.0).max(1.0).min(360.0);
                let expanded = f32::from(!self.acc_single.open_indices.is_empty());
                let morph_ease = timing::Easing::Cubic([0.645, 0.045, 0.355, 1.0]);
                let morph_t = timing::TweenSpec::new(if matches!(tempo, GlassTempo::Quick) { 0.30 } else { 0.45 }, morph_ease);
                let morph_c = timing::TweenSpec::new(if matches!(tempo, GlassTempo::Quick) { 0.25 } else { 0.45 }, morph_ease);
                let center_shift = f.animate_tween(118, 0, expanded * 24.0, 0.0, morph_t, morph_c);
                let list_y = cy - 164.0 - center_shift;

                let ease = timing::Easing::Cubic([0.0, 0.0, 0.58, 1.0]);
                let fast = timing::TweenSpec::new(0.15, ease);
                let opacity = f.animate_tween(118, 1, expanded, 0.0, timing::TweenSpec::new(0.25, ease), fast);
                let scale = 0.9 + 0.1 * f.animate_tween(118, 2, expanded, 0.0, fast, fast);
                if opacity > 0.0 {
                    let active = self.acc_single.open_indices.first().copied();
                    let controls = [
                        (115, stage_x + 40.0, cy - 46.0, active.is_some_and(|i| i > 0), "Previous pillar"),
                        (116, stage_x + 40.0, cy + 10.0, active.is_some_and(|i| i + 1 < items.len()), "Next pillar"),
                        (117, stage_x + stage_w - 76.0, cy - 256.0, active.is_some(), "Close"),
                    ];
                    for (id, x, y, enabled, label) in controls {
                        let rect = Rect { x, y, width: 36.0, height: 36.0 };
                        let opts = GlassButtonOptions { enabled, pull: false, tempo, ..Default::default() };
                        f.push_layer(rect.inset(-8.0), opacity);
                        f.push_transform([x + 18.0, y + 18.0], [0.0; 2], [scale; 2], 0.0);
                        let clicked = f.glass_button_at(id, rect, "", opts).clicked;
                        let _ = label;
                        let ink = Color(255, 255, 255, if enabled { 255 } else { 100 });
                        let line = |x1, y1, x2, y2| DrawCommand::Line {
                            from: [x + x1, y + y1], to: [x + x2, y + y2],
                            width: 2.5 * 20.0 / 24.0, color: ink,
                        };
                        if id == 117 {
                            f.replay_paint(&[line(13.0,13.0,23.0,23.0), line(13.0,23.0,23.0,13.0)]);
                        } else {
                            let dy = if id == 115 { 2.5 } else { -2.5 };
                            f.replay_paint(&[line(13.0,18.0+dy,18.0,18.0-dy), line(18.0,18.0-dy,23.0,18.0+dy)]);
                        }
                        f.pop_transform();
                        f.pop_layer();
                        if clicked {
                            match id {
                                115 => self.acc_single.open_previous(items.len()),
                                116 => self.acc_single.open_next(items.len()),
                                _ => self.acc_single.close_all(),
                            }
                        }
                    }
                }

                f.within_unclipped(Rect { x: list_x, y: list_y, width: list_w, height: 544.0 }, |inner| {
                    inner.glass_accordion(&items, &mut self.acc_single, GlassAccordionOptions { tempo, ..Default::default() });
                });
            }
            // 12: GlassToaster — matches `glass-toast-basic.tsx` ("🔔 Notify" + NEWS sequence)
            12 => {
                let news = [
                    ("Event created", "Friday, June 12 at 10:00", "Undo"),
                    ("Message sent", "To the whole design team", "Undo"),
                    ("Hollis joined the board", "They can edit the launch plan", "Open"),
                    ("Invoice sent", "Inès Moreau · $240.00", "View"),
                ];
                if f.glass_button_layer_at(
                    120,
                    center_rect(124.0, 48.0),
                    "Notify",
                    Some(GlassIcon::BellOff),
                    0.35,
                    &mut self.btn_layer,
                    GlassButtonOptions { size: GlassButtonSize::Lg, material: GlassMaterial::Clear, tempo, ..Default::default() },
                ).clicked {
                    let (t, d, a) = news[self.toast_count % news.len()];
                    self.toast_count += 1;
                    self.toaster.push(t, Some(d.into()), GlassToastKind::Info, Some(a.into()), now, Some(5.0));
                }
                let res = f.glass_toaster(viewport, &mut self.toaster, tempo);
                if let Some(id) = res.action_clicked { self.toaster.dismiss(id); }
            }
            // 13: GlassDateReel — matches `glass-date-reel-basic.tsx` (floating 6-column DateTime reel + 3 preset pills + formatted date line)
            13 => {
                let _ = f.glass_date_reel_at(
                    131,
                    Rect { x: cx - 128.5, y: cy - 167.0, width: 257.0, height: 242.0 },
                    &mut self.reel_date,
                    GlassDateReelOptions { mode: GlassDateReelMode::DateTime, tempo, ..Default::default() },
                );
                let by = cy + 95.0;
                if f.glass_button_at(1310, Rect { x: cx - 172.0, y: by, width: 102.0, height: 32.0 }, "In an hour", GlassButtonOptions { size: GlassButtonSize::Sm, material: GlassMaterial::Tinted, tint: Some(Color(249, 115, 22, 255)), tempo, ..Default::default() }).clicked {
                    self.reel_date.day = 11;
                    self.reel_date.hour = (self.reel_date.hour + 1) % 24;
                    self.reel_date.minute = 0;
                }
                if f.glass_button_at(1311, Rect { x: cx - 62.0, y: by, width: 124.0, height: 32.0 }, "Tomorrow, 9:00", GlassButtonOptions { size: GlassButtonSize::Sm, material: GlassMaterial::Clear, tempo, ..Default::default() }).clicked {
                    self.reel_date.month = 12;
                    self.reel_date.day = 12;
                    self.reel_date.year = 2026;
                    self.reel_date.hour = 9;
                    self.reel_date.minute = 0;
                }
                if f.glass_button_at(1312, Rect { x: cx + 70.0, y: by, width: 112.0, height: 32.0 }, "Monday, 9:00", GlassButtonOptions { size: GlassButtonSize::Sm, material: GlassMaterial::Tinted, tint: Some(Color(147, 51, 234, 255)), tempo, ..Default::default() }).clicked {
                    self.reel_date.month = 12;
                    self.reel_date.day = 14;
                    self.reel_date.year = 2026;
                    self.reel_date.hour = 9;
                    self.reel_date.minute = 0;
                }
            }
            // 14: sweepPage — matches `glass-sweep-basic.tsx` ("$48.00", white->green "Pay now" / "Paid ✓", full-viewport green ring wave)
            14 => {
                let green_wave = SweepPalette([
                    Color(0, 150, 70, 255),
                    Color(53, 186, 0, 255),
                    Color(140, 235, 90, 255),
                    Color(196, 255, 120, 255),
                ]);
                if self.sweep_action == GlassActionState::Pending && now - self.sweep_action_at >= 0.6 {
                    self.sweep_action = GlassActionState::Done;
                    self.sweep_paid = true;
                    self.sweep.duration = 3.93;
                    self.sweep.source = center_rect(114.0, 48.0);
                    self.sweep.trigger(SweepFrom::Center, green_wave, now);
                }
                let mut sweep = self.sweep;
                let was_sweeping = sweep.phase == SweepPhase::Sweeping;
                let paid = self.sweep_paid;
                let action_state = self.sweep_action;
                let clicked_pay = std::cell::Cell::new(false);
                let clicked_back = std::cell::Cell::new(false);
                let draw_order_ui = |inner: &mut Frame<'_>, is_paid: bool, act: GlassActionState| {
                    inner.styled_text(
                        Rect { x: cx - 120.0, y: cy - 92.0, width: 240.0, height: 42.0 },
                        if is_paid { "Paid" } else { "$48.00" },
                        Color(255, 255, 255, 255),
                        TextStyle { size: 36.0, weight: 600, align: 1, ..TextStyle::default() },
                    );
                    let is_done = act == GlassActionState::Done || is_paid;
                    let btn_tint = if is_done { Color(48, 209, 88, 255) } else { Color(248, 249, 252, 255) };
                    let btn_r = center_rect(220.0, 48.0);
                    if inner.glass_action_button_at(
                        141,
                        btn_r,
                        act,
                        GlassActionButtonOptions {
                            idle_label: "Pay now",
                            pending_label: "Paying",
                            done_label: "Paid",
                            material: GlassMaterial::Tinted,
                            tint: Some(btn_tint),
                            enabled: true,
                            arrow_up: true,
                            tempo,
                        },
                    ).clicked && act == GlassActionState::Idle && !is_paid {
                        clicked_pay.set(true);
                    }
                    let sub_r = Rect { x: cx - 140.0, y: cy + 48.0, width: 280.0, height: 28.0 };
                    if is_paid {
                        let back_r = Rect { x: cx - 64.0, y: cy + 48.0, width: 128.0, height: 26.0 };
                        if inner.glass_button_at(142, back_r, "", GlassButtonOptions { size: GlassButtonSize::Sm, material: GlassMaterial::Clear, tint: Some(Color(10, 10, 10, 255)), tempo, ..Default::default() }).clicked {
                            clicked_back.set(true);
                        }
                        inner.paint_rect(back_r, 0.0, Color(10, 10, 10, 255));
                        inner.styled_text(back_r, "Back to the order", Color(163, 163, 163, 255), TextStyle { size: 14.0, weight: 400, align: 1, ..TextStyle::default() });
                        inner.paint_line([cx - 56.0, cy + 70.0], [cx + 56.0, cy + 70.0], 1.0, Color(163, 163, 163, 180));
                    } else {
                        inner.styled_text(sub_r, "Two tickets, Friday at 20:00", Color(163, 163, 163, 255), TextStyle { size: 14.0, weight: 400, align: 1, ..TextStyle::default() });
                    }
                };
                let phase = f.glass_sweep_page(
                    viewport,
                    &mut sweep,
                    tempo,
                    |inner, _vp| draw_order_ui(inner, paid, action_state),
                    |inner, _vp| draw_order_ui(inner, true, GlassActionState::Done),
                );
                if clicked_pay.get() {
                    self.sweep_action = GlassActionState::Pending;
                    self.sweep_action_at = now;
                    sweep.source = center_rect(158.0, 48.0);
                    sweep.begin_lean(SweepFrom::Center, green_wave, now);
                }
                if clicked_back.get() {
                    self.sweep_paid = false;
                    self.sweep_action = GlassActionState::Idle;
                    sweep.reset();
                }
                if was_sweeping && phase == SweepPhase::Complete {
                    self.sweep_paid = true;
                    sweep.reset();
                }
                self.sweep = sweep;
            }
            // 15: RangeSlider — exact `range-slider.tsx` (max-w-sm 384px, "Brightness" + value readout + moon/sun icons)
            15 => {
                let w = 384.0_f32.min(viewport.width - 32.0);
                let x0 = cx - w * 0.5;
                let hdr_y = cy - 30.5;
                f.styled_text(
                    Rect { x: x0 + 4.0, y: hdr_y, width: w - 44.0, height: 19.5 },
                    "Brightness",
                    Color(255, 255, 255, 255),
                    TextStyle { size: 13.0, weight: 500, align: 0, ..TextStyle::default() },
                );
                let val_str = format!("{}", self.slider_a.round() as i32);
                f.styled_text(
                    Rect { x: x0 + w - 52.0, y: hdr_y, width: 48.0, height: 19.5 },
                    &val_str,
                    Color(142, 142, 142, 255),
                    TextStyle { size: 13.0, weight: 500, align: 2, ..TextStyle::default() },
                );
                let icon_col = Color(142, 142, 142, 255);
                GlassIcon::Moon.paint(f, Rect { x: x0, y: cy + 5.8, width: 16.0, height: 16.0 }, icon_col);
                GlassIcon::Sun.paint(f, Rect { x: x0 + w - 16.0, y: cy + 5.8, width: 16.0, height: 16.0 }, icon_col);
                let slider_r = Rect { x: x0 + 22.0, y: cy - 3.0, width: w - 44.0, height: 33.5 };
                let _ = f.glass_range_slider_at(150, slider_r, "Brightness", &mut self.slider_a, GlassRangeSliderOptions { tempo, ..Default::default() });
            }
            // 16: Switch — exact `switch.tsx` ("Notifications" / "Banners and sounds", centered at cx - 91.6)
            16 => {
                let r = Rect { x: cx - 91.6, y: cy - 19.0, width: 183.2, height: 37.5 };
                let _ = f.glass_switch_at(160, r, "", &mut self.sw_a, GlassSwitchOptions { tempo, ..Default::default() });
                f.styled_text(
                    Rect { x: r.x + 76.0, y: r.y, width: 120.0, height: 19.5 },
                    "Notifications",
                    Color(255, 255, 255, 255),
                    TextStyle { size: 13.0, weight: 500, align: 0, ..TextStyle::default() },
                );
                f.styled_text(
                    Rect { x: r.x + 76.0, y: r.y + 19.5, width: 130.0, height: 18.0 },
                    "Banners and sounds",
                    Color(142, 142, 142, 255),
                    TextStyle { size: 12.0, weight: 400, align: 0, ..TextStyle::default() },
                );
            }
            // 17: Checkbox — exact `checkbox.tsx` ("Remember this device" + "Circle", centered at cx - 80.1)
            17 => {
                let r1 = Rect { x: cx - 80.1, y: cy - 30.0, width: 180.0, height: 22.0 };
                let r2 = Rect { x: cx - 80.1, y: cy + 8.0, width: 180.0, height: 22.0 };
                let _ = f.glass_checkbox_at(170, r1, "Remember this device", &mut self.cb_a, GlassCheckboxOptions { tempo, ..Default::default() });
                let _ = f.glass_checkbox_at(171, r2, "Circle", &mut self.cb_b, GlassCheckboxOptions { circle: true, tempo, ..Default::default() });
            }
            // 18: GlassSearch — matches `glass-search-basic.tsx` (4 layers: Apps, Files, People, Actions)
            18 => {
                let layers = [
                    GlassSearchLayer { id: 181, label: "Apps", badge: "⊞" },
                    GlassSearchLayer { id: 182, label: "Files", badge: "📁" },
                    GlassSearchLayer { id: 183, label: "People", badge: "👤" },
                    GlassSearchLayer { id: 184, label: "Actions", badge: "⚡" },
                ];
                let items = [
                    GlassSearchItem { id: 185, title: "Calendar", subtitle: "", layer_index: 0 },
                    GlassSearchItem { id: 186, title: "Maps", subtitle: "", layer_index: 0 },
                    GlassSearchItem { id: 187, title: "Notes", subtitle: "", layer_index: 0 },
                    GlassSearchItem { id: 188, title: "Prayer times", subtitle: "", layer_index: 0 },
                    GlassSearchItem { id: 189, title: "Qibla", subtitle: "", layer_index: 0 },
                    GlassSearchItem { id: 190, title: "Quran", subtitle: "", layer_index: 0 },
                    GlassSearchItem { id: 191, title: "Friday khutbah notes.md", subtitle: "Documents", layer_index: 1 },
                    GlassSearchItem { id: 192, title: "Hajj checklist.pdf", subtitle: "Documents", layer_index: 1 },
                    GlassSearchItem { id: 193, title: "Nawawi forty hadith.pdf", subtitle: "Documents", layer_index: 1 },
                    GlassSearchItem { id: 194, title: "Ramadan plan.md", subtitle: "Documents", layer_index: 1 },
                    GlassSearchItem { id: 195, title: "Sirah reading list.md", subtitle: "Documents", layer_index: 1 },
                    GlassSearchItem { id: 196, title: "Zakat sheet.xlsx", subtitle: "Documents", layer_index: 1 },
                    GlassSearchItem { id: 197, title: "Bilal ibn Rabah", subtitle: "The first muezzin", layer_index: 2 },
                    GlassSearchItem { id: 198, title: "Muadh ibn Jabal", subtitle: "Teacher of Yemen", layer_index: 2 },
                    GlassSearchItem { id: 199, title: "Musab ibn Umayr", subtitle: "Envoy to Medina", layer_index: 2 },
                    GlassSearchItem { id: 200, title: "Umar ibn al-Khattab", subtitle: "Al-Faruq", layer_index: 2 },
                    GlassSearchItem { id: 201, title: "New note", subtitle: "", layer_index: 3 },
                    GlassSearchItem { id: 202, title: "Give sadaqah", subtitle: "", layer_index: 3 },
                    GlassSearchItem { id: 203, title: "Mute for prayer", subtitle: "", layer_index: 3 },
                    GlassSearchItem { id: 204, title: "Night mode", subtitle: "", layer_index: 3 },
                ];
                let placeholder_owned;
                let placeholder = if let Some(picked) = self.search_picked {
                    placeholder_owned = format!("Opened {picked}. Search again");
                    placeholder_owned.as_str()
                } else {
                    "Search"
                };
                let sw = (viewport.width - 72.0).clamp(240.0, 448.0);
                f.within(Rect { x: cx - sw * 0.5, y: cy - 24.0, width: sw, height: 280.0 }, |inner| {
                    if let Some(i) = inner.glass_search(
                        180,
                        &mut self.search,
                        &layers,
                        &items,
                        GlassSearchOptions { placeholder, max_results: 3, tempo, ..Default::default() },
                    ) {
                        self.search_picked = Some(items[i].title);
                    }
                });
            }
            // 19: GlassInput — exact `glass-input-basic.tsx` (responsive: <640px column with centered Subscribe & 44px error shift; >=640px row)
            19 => {
                let wide = viewport.width >= 640.0;
                let total_w = (viewport.width - 72.0).clamp(260.0, 448.0);
                let btn_w = 121.6;
                let x0 = cx - total_w * 0.5;
                let has_err = self.input.error_visible();
                let err_shift = f
                    .animate_spring(
                        192,
                        251,
                        if !wide && has_err { 44.0 } else { 0.0 },
                        0.0,
                        Spring::from_omega_zeta(22.0, 0.92),
                    )
                    .value;
                let (inp_w, y0, btn_r) = if wide {
                    let iw = total_w - btn_w - 8.0;
                    let y = cy - 24.0;
                    (iw, y, Rect { x: x0 + iw + 8.0, y, width: btn_w, height: 48.0 })
                } else {
                    let y = cy - 52.0;
                    (total_w, y, Rect { x: cx - btn_w * 0.5, y: y + 56.0 + err_shift, width: btn_w, height: 48.0 })
                };
                f.styled_text(Rect { x: x0 + 16.0, y: y0 - 28.0, width: inp_w, height: 20.0 }, "Email", Color(255, 255, 255, 255), TextStyle { size: 14.0, weight: 500, align: 0, ..TextStyle::default() });
                f.within(Rect { x: x0, y: y0, width: inp_w, height: 110.0 }, |inner| {
                    let _ = inner.glass_input(190, &mut self.input, GlassInputOptions { placeholder: "✉  you@example.com", size: GlassInputSize::Lg, clearable: false, tempo, ..Default::default() });
                });
                let sub_label = if self.input_subscribed { "Subscribed" } else { "Subscribe" };
                if f.glass_button_layer_at(
                    191,
                    btn_r,
                    sub_label,
                    None,
                    0.85,
                    &mut self.btn_layer,
                    GlassButtonOptions { size: GlassButtonSize::Lg, material: GlassMaterial::Tinted, tint: Some(Color(50, 145, 255, 255)), tempo, ..Default::default() },
                ).clicked {
                    if self.input.value.trim().is_empty() {
                        self.input.set_error("Enter your email address.");
                        self.input_subscribed = false;
                    } else if !self.input.value.contains('@') {
                        self.input.set_error("Enter a valid email address.");
                        self.input_subscribed = false;
                    } else {
                        self.input.clear_error();
                        self.input_subscribed = true;
                    }
                }
            }
            // 20: GlassSelect — matches `glass-select-basic.tsx` (unclipped, "Delivery" label, "Choose a speed", Standard/Express/Same day/Pickup)
            _ => {
                let opts = [
                    GlassSelectOption::new(201, "Standard"),
                    GlassSelectOption::new(202, "Express"),
                    GlassSelectOption::new(203, "Same day"),
                    GlassSelectOption { id: 204, label: "Pickup (closed today)", disabled: true },
                ];
                let width = 256.0_f32.min(viewport.width);
                let anchor = Rect { x: cx - width * 0.5, y: cy - 10.0, width, height: 48.0 };
                f.styled_text(
                    Rect { x: anchor.x, y: anchor.y - 28.0, width, height: 20.0 },
                    "Delivery",
                    Color(255, 255, 255, 255),
                    TextStyle { size: 14.0, weight: 500, align: 0, padding: 0.0, ..Default::default() },
                );
                let _ = f.glass_select_at(
                    200,
                    anchor,
                    &opts,
                    &mut self.select_idx,
                    &mut self.select_popup,
                    GlassSelectOptions { placeholder: "Choose a speed", tempo, ..Default::default() },
                );
            }
        }
    }
}

fn scene_meta(scene: u32) -> (&'static str, &'static str) {
    match scene {
        0 => ("GlassButton", "Press · swells with asymmetric liquid wobble"),
        1 => ("GlassActionButton", "Merge · arrow droplet melts into body on deploy"),
        2 => ("GlassTabs & GlassLens", "Travel · selection glides as a magnifying lens"),
        3 => ("GlassBadge", "Flow · text flows through glass & speeds on hover"),
        4 => ("GlassSlideToConfirm", "Drag · slide thumb to end to confirm"),
        5 => ("GlassCard", "Hold · frosted container with specular rim bevel"),
        6 => ("GlassButtonGroup", "Share · related actions in one glass body"),
        7 => ("GlassDropdownMenu", "Open · swells out of its trigger on a neck"),
        8 => ("GlassPopover", "Unfold · morphs into a surface over its button"),
        9 => ("GlassMenu", "Grow · directional menu with checks, radios & shortcuts"),
        10 => ("GlassDialog", "Rise · frosted modal pane over a dimmed scrim"),
        11 => ("GlassAccordion", "Part · glass tiles step apart & spring open"),
        12 => ("GlassToaster", "Arrive · stacked frosted toasts with expand & clear"),
        13 => ("GlassDateReel", "Spin · drum-wheel date/time picker with snap springs"),
        14 => ("sweepPage", "Turn · whole-page 4-color wave band transition"),
        15 => ("RangeSlider", "Slide · frosted pill opens into a clear lens while held"),
        16 => ("Switch", "Flip · knob swells into clear glass as it crosses"),
        17 => ("Checkbox", "Tick · clear glass cap at rest with spring checkmark"),
        18 => ("GlassSearch", "Find · filter layers bud as droplets; grows into results"),
        19 => ("GlassInput", "Type · clear droplet pinches off; shakes on error"),
        _ => ("GlassSelect", "Stretch · option list swells out on a stretching neck"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_preview_scenes_render_and_click_without_panic() {
        for s in 0..=20u32 {
            lg_reset(100 + s);
            let _ = lg_frame(100 + s, 720.0, 800.0, 1.0, 360.0, 400.0, 0, 0, 0.0, 0);
            let _ = lg_frame(100 + s, 720.0, 800.0, 1.05, 360.0, 400.0, 1, 0, 0.0, 0);
            let _ = lg_frame(100 + s, 720.0, 800.0, 1.10, 360.0, 400.0, 2, 0, 0.0, 0);
            let _ = lg_frame(100 + s, 720.0, 800.0, 1.80, 360.0, 400.0, 0, 0, 0.0, 0);
            let _ = lg_frame(100 + s, 720.0, 800.0, 2.50, 360.0, 400.0, 0, 0, 0.0, 0);
        }
    }
}
