//! Interactive showcase of all 21 Liquid Glass UI components in `libbhoo`.
//! Ported from bilalgursen/liquid-glass (Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License).
use bhoo::systems::liquid_glass::*;
use bhoo::*;

pub struct LiquidGlassDemo {
    pub dark: bool,
    pub quick: bool,
    pub page_b: bool,
    pub scroll_y: f32,
    drag_last_y: Option<f32>,
    pub press_count: u32,
    pub action_state: GlassActionState,
    pub action_started: f64,
    pub active_tab: usize,
    pub group_selected: usize,
    pub slide_state: GlassSlideToConfirmState,
    pub slide_started: f64,
    pub slider_val: f32,
    pub switch_on: bool,
    pub checkbox_on: bool,
    pub search_state: GlassSearchState,
    pub input_state: GlassInputState,
    pub accordion_state: GlassAccordionState,
    pub reel_state: GlassDateReelState,
    pub dropdown_state: GlassPopupState,
    pub dropdown_last: Option<&'static str>,
    pub popover_state: GlassPopupState,
    pub menu_state: GlassPopupState,
    pub menu_grid: bool,
    pub menu_radio: usize,
    pub select_state: GlassPopupState,
    pub select_idx: Option<usize>,
    pub dialog_state: GlassDialogState,
    pub dialog_kind: GlassDialogKind,
    pub toaster_state: GlassToasterState,
    pub sweep_state: SweepPageState,
}

impl Default for LiquidGlassDemo {
    fn default() -> Self {
        let mut input_state = GlassInputState::default();
        input_state.value = "liquid@glass.dev".to_string();
        Self {
            dark: true,
            quick: false,
            page_b: false,
            scroll_y: 0.0,
            drag_last_y: None,
            press_count: 0,
            action_state: GlassActionState::Idle,
            action_started: 0.0,
            active_tab: 0,
            group_selected: 0,
            slide_state: GlassSlideToConfirmState::default(),
            slide_started: 0.0,
            slider_val: 58.0,
            switch_on: true,
            checkbox_on: true,
            search_state: GlassSearchState::default(),
            input_state,
            accordion_state: GlassAccordionState::single(Some(0)),
            reel_state: GlassDateReelState::default(),
            dropdown_state: GlassPopupState::default(),
            dropdown_last: None,
            popover_state: GlassPopupState::default(),
            menu_state: GlassPopupState::default(),
            menu_grid: true,
            menu_radio: 0,
            select_state: GlassPopupState::default(),
            select_idx: Some(0),
            dialog_state: GlassDialogState::default(),
            dialog_kind: GlassDialogKind::Standard,
            toaster_state: GlassToasterState::default(),
            sweep_state: SweepPageState::default(),
        }
    }
}

impl LiquidGlassDemo {
    pub fn show(&mut self, f: &mut Frame<'_>, width: f32, height: f32, input: Input) {
        let now = f.time();
        let tempo = if self.quick {
            GlassTempo::Quick
        } else {
            GlassTempo::Default
        };

        // Auto-advance async demo states (GlassActionButton & GlassSlideToConfirm).
        if self.action_state == GlassActionState::Pending && now - self.action_started >= 1.1 {
            self.action_state = GlassActionState::Done;
        }
        if self.slide_state.state == GlassSlideState::Pending && now - self.slide_started >= 1.0 {
            self.slide_state.mark_done();
        }

        // Scroll handling (mouse wheel + touch drag when no modal/slider drag is active).
        let max_scroll = (1820.0 - height).max(0.0);
        if !self.dialog_state.open {
            if input.scroll[1].abs() > 0.01 {
                self.scroll_y = (self.scroll_y + input.scroll[1]).clamp(0.0, max_scroll);
            }
            if input.pointer_kind == PointerKind::Touch {
                if input.pressed {
                    self.drag_last_y = input.pointer.map(|p| p[1]);
                } else if input.released || input.cancelled {
                    self.drag_last_y = None;
                } else if let (Some(prev), Some(ptr)) = (self.drag_last_y, input.pointer) {
                    let dy = prev - ptr[1];
                    if dy.abs() > 0.5 && self.slide_state.state != GlassSlideState::Dragging {
                        self.scroll_y = (self.scroll_y + dy).clamp(0.0, max_scroll);
                    }
                    self.drag_last_y = Some(ptr[1]);
                }
            }
        }

        let viewport = Rect {
            x: 0.0,
            y: 0.0,
            width,
            height,
        };

        // Paint colorful ambient backdrop so frosted & clear glass optics stand out.
        let bg = if self.dark {
            Color(16, 19, 28, 255)
        } else {
            Color(232, 236, 244, 255)
        };
        f.paint_rect(viewport, 0.0, bg);
        let orb1 = Rect {
            x: -60.0,
            y: -40.0 - self.scroll_y * 0.12,
            width: 280.0,
            height: 280.0,
        };
        let orb2 = Rect {
            x: width - 200.0,
            y: 180.0 - self.scroll_y * 0.16,
            width: 300.0,
            height: 300.0,
        };
        let orb3 = Rect {
            x: width * 0.25,
            y: 520.0 - self.scroll_y * 0.14,
            width: 320.0,
            height: 320.0,
        };
        let orb_alpha = if self.dark { 0.32 } else { 0.24 };
        f.paint_rect(orb1, orb1.width * 0.5, Color(50, 145, 255, 255).opacity(orb_alpha));
        f.paint_rect(orb2, orb2.width * 0.5, Color(168, 85, 247, 255).opacity(orb_alpha));
        f.paint_rect(orb3, orb3.width * 0.5, Color(16, 185, 129, 255).opacity(orb_alpha));

        // Wrap main page inside `sweepPage` (Turn).
        let mut sweep = self.sweep_state;
        let was_sweeping = sweep.phase == SweepPhase::Sweeping;
        let dark = self.dark;
        let phase = f.glass_sweep_page(
            viewport,
            &mut sweep,
            tempo,
            |inner, vp| self.paint_page(inner, vp, tempo, false),
            |inner, vp| {
                let tokens = if dark { GlassTokens::DARK } else { GlassTokens::LIGHT };
                let card = Rect {
                    x: vp.x + 24.0,
                    y: vp.y + 40.0,
                    width: (vp.width - 48.0).max(160.0),
                    height: 160.0,
                };
                inner.glass_card_at(card, GlassCardOptions { live: true, ..Default::default() }, |cf, r| {
                    cf.styled_text(
                        r,
                        "Swept to next page!",
                        tokens.text,
                        TextStyle { size: 20.0, weight: 700, align: 1, ..TextStyle::default() },
                    );
                });
            },
        );
        if was_sweeping && phase == SweepPhase::Complete {
            self.page_b = !self.page_b;
            sweep.reset();
        }
        self.sweep_state = sweep;

        // Top-level overlays: GlassDialog (Rise) & GlassToaster (Arrive).
        let mut close_dlg = false;
        let mut dlg = self.dialog_state;
        let dlg_kind = self.dialog_kind;
        f.glass_dialog(
            90_100,
            viewport,
            &mut dlg,
            GlassDialogOptions {
                kind: dlg_kind,
                title: if dlg_kind == GlassDialogKind::Alert {
                    "Delete workspace?"
                } else {
                    "Liquid Glass Dialog"
                },
                description: if dlg_kind == GlassDialogKind::Alert {
                    "Alert dialogs require an explicit button choice."
                } else {
                    "Frosted glass pane rising over a dimmed scrim."
                },
                size: [340.0, 190.0],
                tempo,
                ..GlassDialogOptions::default()
            },
            |df, body| {
                let row = Rect {
                    x: body.x,
                    y: body.y + body.height - 42.0,
                    width: body.width,
                    height: 40.0,
                };
                let left = Rect {
                    x: row.x,
                    y: row.y,
                    width: (row.width - 10.0) * 0.5,
                    height: 40.0,
                };
                let right = Rect {
                    x: left.x + left.width + 10.0,
                    y: row.y,
                    width: left.width,
                    height: 40.0,
                };
                if df
                    .glass_button_at(
                        90_101,
                        left,
                        "Cancel",
                        GlassButtonOptions {
                            material: GlassMaterial::Clear,
                            tempo,
                            ..GlassButtonOptions::default()
                        },
                    )
                    .clicked
                {
                    close_dlg = true;
                }
                if df
                    .glass_button_at(
                        90_102,
                        right,
                        "Confirm",
                        GlassButtonOptions {
                            material: GlassMaterial::Tinted,
                            tint: Some(if dlg_kind == GlassDialogKind::Alert {
                                Color(220, 38, 38, 255)
                            } else {
                                Color(50, 145, 255, 255)
                            }),
                            tempo,
                            ..GlassButtonOptions::default()
                        },
                    )
                    .clicked
                {
                    close_dlg = true;
                    self.toaster_state.push(
                        "Confirmed",
                        Some("Dialog action completed".into()),
                        GlassToastKind::Success,
                        None,
                        now,
                        Some(4.0),
                    );
                }
            },
        );
        if close_dlg {
            dlg.close();
        }
        self.dialog_state = dlg;

        let toast_res = f.glass_toaster(viewport, &mut self.toaster_state, tempo);
        if let Some(id) = toast_res.action_clicked {
            self.toaster_state.dismiss(id);
        }
    }

    fn paint_page(&mut self, f: &mut Frame<'_>, viewport: Rect, tempo: GlassTempo, swapped: bool) {
        let now = f.time();
        let tokens = if self.dark {
            GlassTokens::DARK
        } else {
            GlassTokens::LIGHT
        };
        let pad = 16.0;
        let col_w = (viewport.width - pad * 2.0).min(520.0).max(240.0);
        let col_x = viewport.x + (viewport.width - col_w) * 0.5;
        let content_rect = Rect {
            x: col_x,
            y: viewport.y + 16.0 - self.scroll_y,
            width: col_w,
            height: 2400.0,
        };

        let is_alt = self.page_b ^ swapped;

        f.within(content_rect, |f| {
            // Header
            let title = if is_alt {
                "Liquid Glass UI · Page B (Swept!)"
            } else {
                "Liquid Glass UI · libbhoo Demo"
            };
            let title_r = f.reserve(30.0);
            f.styled_text(
                title_r,
                title,
                tokens.text,
                TextStyle {
                    size: 20.0,
                    weight: 700,
                    align: 0,
                    ..TextStyle::default()
                },
            );
            let sub_r = f.reserve(20.0);
            f.styled_text(
                sub_r,
                "All 21 bilalgursen/liquid-glass components · MIT · Scroll to explore",
                tokens.text_muted,
                TextStyle {
                    size: 12.5,
                    weight: 400,
                    align: 0,
                    ..TextStyle::default()
                },
            );

            // Theme + Tempo + Sweep bar
            let bar = f.reserve(42.0);
            let w3 = (bar.width - 16.0) / 3.0;
            if f.glass_button_at(
                1001,
                Rect { x: bar.x, y: bar.y, width: w3, height: 38.0 },
                if self.dark { "Light mode" } else { "Dark mode" },
                GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() },
            )
            .clicked
            {
                self.dark = !self.dark;
            }
            if f.glass_button_at(
                1002,
                Rect { x: bar.x + w3 + 8.0, y: bar.y, width: w3, height: 38.0 },
                if self.quick { "Tempo: Quick" } else { "Tempo: Default" },
                GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() },
            )
            .clicked
            {
                self.quick = !self.quick;
            }
            if f.glass_button_at(
                1003,
                Rect { x: bar.x + (w3 + 8.0) * 2.0, y: bar.y, width: w3, height: 38.0 },
                "Sweep Page",
                GlassButtonOptions {
                    size: GlassButtonSize::Sm,
                    material: GlassMaterial::Tinted,
                    tint: Some(Color(236, 72, 153, 255)),
                    tempo,
                    ..Default::default()
                },
            )
            .clicked
            {
                self.sweep_state.trigger(
                    if is_alt { SweepFrom::Left } else { SweepFrom::Right },
                    if is_alt { SweepPalette::OCEAN } else { SweepPalette::SUNSET },
                    now,
                );
            }

            // 1. Press, Merge, Flow, Share
            section_heading(f, tokens, "1. Press · Merge · Flow · Share");
            let row = f.reserve(44.0);
            let half = (row.width - 10.0) * 0.5;
            if f.glass_button_at(
                1010,
                Rect { x: row.x, y: row.y, width: half, height: 42.0 },
                &format!("GlassButton ({})", self.press_count),
                GlassButtonOptions { material: GlassMaterial::Clear, tempo, ..Default::default() },
            )
            .clicked
            {
                self.press_count += 1;
            }
            if f.glass_button_at(
                1011,
                Rect { x: row.x + half + 10.0, y: row.y, width: half, height: 42.0 },
                "Tinted Glass",
                GlassButtonOptions {
                    material: GlassMaterial::Tinted,
                    tint: Some(tokens.accent),
                    tempo,
                    ..Default::default()
                },
            )
            .clicked
            {
                self.press_count += 1;
            }

            if f.glass_action_button(
                1012,
                self.action_state,
                GlassActionButtonOptions { tempo, ..Default::default() },
            )
            .clicked
            {
                match self.action_state {
                    GlassActionState::Idle => {
                        self.action_state = GlassActionState::Pending;
                        self.action_started = now;
                    }
                    GlassActionState::Done => self.action_state = GlassActionState::Idle,
                    GlassActionState::Pending => {}
                }
            }

            let badge_row = f.reserve(32.0);
            let _ = f.glass_badge_at(
                1013,
                Rect { x: badge_row.x, y: badge_row.y, width: 124.0, height: 28.0 },
                "Liquid Glass",
                GlassBadgeOptions { tempo, ..Default::default() },
            );
            let _ = f.glass_badge_at(
                1014,
                Rect { x: badge_row.x + 134.0, y: badge_row.y, width: 112.0, height: 28.0 },
                "Hover Fast",
                GlassBadgeOptions {
                    material: GlassMaterial::Tinted,
                    tint: Some(Color(16, 185, 129, 255)),
                    tempo,
                    ..Default::default()
                },
            );

            let group_items = [
                GlassButtonGroupItem::Action { id: 1020, label: "Day", enabled: true, selected: self.group_selected == 0 },
                GlassButtonGroupItem::Separator,
                GlassButtonGroupItem::Action { id: 1021, label: "Week", enabled: true, selected: self.group_selected == 2 },
                GlassButtonGroupItem::Separator,
                GlassButtonGroupItem::Text("UTC"),
            ];
            let (_, gclick) = f.glass_button_group(1019, &group_items, GlassButtonGroupOptions { tempo, ..Default::default() });
            if let Some(i) = gclick {
                self.group_selected = i;
            }

            // 2. Travel, Slide, Flip, Tick
            section_heading(f, tokens, "2. Travel · Slide · Flip · Tick");
            let tabs = [
                GlassTabOption::new("Optics"),
                GlassTabOption::new("Springs"),
                GlassTabOption::new("Cohesion"),
            ];
            let _ = f.glass_tabs(1030, &tabs, &mut self.active_tab, GlassTabsOptions { tempo, ..Default::default() });
            let _ = f.glass_range_slider(1031, "Refraction", &mut self.slider_val, GlassRangeSliderOptions { tempo, ..Default::default() });
            let _ = f.glass_switch(1032, "Clear glass knob on travel", &mut self.switch_on, GlassSwitchOptions { tempo, ..Default::default() });
            let _ = f.glass_checkbox(1033, "Clear glass cap at rest", &mut self.checkbox_on, GlassCheckboxOptions { tempo, ..Default::default() });

            // 3. Drag & Spin
            section_heading(f, tokens, "3. Drag · Spin");
            let (_, confirmed) = f.glass_slide_to_confirm(
                1040,
                &mut self.slide_state,
                GlassSlideToConfirmOptions { tempo, ..Default::default() },
            );
            if confirmed {
                self.slide_started = now;
            }
            if self.slide_state.state == GlassSlideState::Done {
                if f.glass_button_with(1041, "Reset slide", GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() }).clicked {
                    self.slide_state.reset();
                }
            }
            let _ = f.glass_date_reel(
                1045,
                &mut self.reel_state,
                GlassDateReelOptions { mode: GlassDateReelMode::DateTime, tempo, ..Default::default() },
            );

            // 4. Find & Type
            section_heading(f, tokens, "4. Find · Type");
            let layers = [
                GlassSearchLayer { id: 1051, label: "Docs", badge: "D" },
                GlassSearchLayer { id: 1052, label: "Code", badge: "C" },
                GlassSearchLayer { id: 1053, label: "UI", badge: "U" },
            ];
            let search_items = [
                GlassSearchItem { id: 1054, title: "GlassButton", subtitle: "Press · liquid wobble", layer_index: 2 },
                GlassSearchItem { id: 1055, title: "GlassTabs", subtitle: "Travel · magnifying lens", layer_index: 2 },
                GlassSearchItem { id: 1056, title: "GlassSearch", subtitle: "Find · budding droplets", layer_index: 1 },
                GlassSearchItem { id: 1057, title: "sweepPage", subtitle: "Turn · 4-color wave", layer_index: 0 },
            ];
            if let Some(idx) = f.glass_search(1050, &mut self.search_state, &layers, &search_items, GlassSearchOptions { tempo, ..Default::default() }) {
                self.toaster_state.push(search_items[idx].title, Some(search_items[idx].subtitle.into()), GlassToastKind::Info, None, now, Some(3.5));
            }
            let _ = f.glass_input(1060, &mut self.input_state, GlassInputOptions { tempo, ..Default::default() });
            let val_row = f.reserve(36.0);
            let half_v = (val_row.width - 8.0) * 0.5;
            if f.glass_button_at(1061, Rect { x: val_row.x, y: val_row.y, width: half_v, height: 34.0 }, "Trigger Shake Error", GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() }).clicked {
                self.input_state.set_error("Value failed validation!");
            }
            if f.glass_button_at(1062, Rect { x: val_row.x + half_v + 8.0, y: val_row.y, width: half_v, height: 34.0 }, "Clear Error", GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() }).clicked {
                self.input_state.clear_error();
            }

            // 5. Hold & Part
            section_heading(f, tokens, "5. Hold · Part");
            let _ = f.glass_card(GlassCardOptions { height: 92.0, live: true, ..Default::default() }, |cf, inner| {
                cf.styled_text(
                    Rect { x: inner.x, y: inner.y, width: inner.width, height: 22.0 },
                    "GlassCard (Hold)",
                    tokens.text,
                    TextStyle { size: 15.0, weight: 600, align: 0, ..TextStyle::default() },
                );
                cf.styled_text(
                    Rect { x: inner.x, y: inner.y + 26.0, width: inner.width, height: 34.0 },
                    "Frosted container with specular rim bevel and live backdrop glow.",
                    tokens.text_muted,
                    TextStyle { size: 12.5, weight: 400, align: 0, ..TextStyle::default() },
                );
            });
            let acc_items = [
                GlassAccordionItem { id: 1070, title: "How do tiles part?", content: "Opening a tile steps it away, rounds its corners, and springs open past target height.", content_height: 48.0 },
                GlassAccordionItem { id: 1071, title: "What powers the springs?", content: "Unclamped closed-form damped oscillators in libbhoo::motion.", content_height: 44.0 },
            ];
            f.glass_accordion(&acc_items, &mut self.accordion_state, GlassAccordionOptions { tempo, ..Default::default() });

            // 6. Open, Unfold, Grow, Stretch, Rise, Arrive
            section_heading(f, tokens, "6. Open · Unfold · Grow · Stretch · Rise · Arrive");
            let dd_items = [
                GlassDropdownItem::Action { id: 1081, label: "Duplicate", destructive: false, disabled: false },
                GlassDropdownItem::Action { id: 1082, label: "Share link", destructive: false, disabled: false },
                GlassDropdownItem::Separator,
                GlassDropdownItem::Action { id: 1083, label: "Delete", destructive: true, disabled: false },
            ];
            let dd_label = self.dropdown_last.unwrap_or("GlassDropdownMenu");
            if let Some(i) = f.glass_dropdown_menu(1080, dd_label, &dd_items, &mut self.dropdown_state, GlassDropdownMenuOptions { tempo, ..Default::default() }) {
                if let GlassDropdownItem::Action { label, .. } = dd_items[i] {
                    self.dropdown_last = Some(label);
                }
            }
            let mut close_pop = false;
            let _ = f.glass_popover(
                1085,
                "GlassPopover (Unfold)",
                &mut self.popover_state,
                GlassPopoverOptions { title: "Unfolded Surface", description: "Morphs right over its trigger.", tempo, ..Default::default() },
                |pf, body| {
                    if pf.glass_button_at(1086, Rect { x: body.x, y: body.y + 4.0, width: 110.0, height: 34.0 }, "Close", GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() }).clicked {
                        close_pop = true;
                    }
                },
            );
            if close_pop {
                self.popover_state.close();
            }
            let menu_entries = [
                GlassMenuEntry::Label("Display"),
                GlassMenuEntry::Checkbox { id: 1091, label: "Show grid", checked: self.menu_grid, disabled: false },
                GlassMenuEntry::Radio { id: 1092, label: "Compact", selected: self.menu_radio == 0, disabled: false },
                GlassMenuEntry::Radio { id: 1093, label: "Comfortable", selected: self.menu_radio == 1, disabled: false },
                GlassMenuEntry::Separator,
                GlassMenuEntry::Item { id: 1094, label: "Refresh", shortcut: Some("Ctrl+R"), disabled: false },
            ];
            if let Some(idx) = f.glass_menu(1090, "GlassMenu (Grow)", &menu_entries, &mut self.menu_state, GlassMenuOptions { tempo, ..Default::default() }) {
                match idx {
                    1 => self.menu_grid = !self.menu_grid,
                    2 => self.menu_radio = 0,
                    3 => self.menu_radio = 1,
                    _ => {}
                }
            }
            let sel_opts = [
                GlassSelectOption::new(1096, "Clear Glass"),
                GlassSelectOption::new(1097, "Tinted Glass"),
                GlassSelectOption::new(1098, "Frosted Glass"),
            ];
            let _ = f.glass_select(1095, &sel_opts, &mut self.select_idx, &mut self.select_state, GlassSelectOptions { tempo, ..Default::default() });

            let ov_row = f.reserve(42.0);
            let w3 = (ov_row.width - 16.0) / 3.0;
            if f.glass_button_at(1100, Rect { x: ov_row.x, y: ov_row.y, width: w3, height: 38.0 }, "Dialog", GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() }).clicked {
                self.dialog_kind = GlassDialogKind::Standard;
                self.dialog_state.show();
            }
            if f.glass_button_at(1101, Rect { x: ov_row.x + w3 + 8.0, y: ov_row.y, width: w3, height: 38.0 }, "Alert Dialog", GlassButtonOptions { size: GlassButtonSize::Sm, tempo, ..Default::default() }).clicked {
                self.dialog_kind = GlassDialogKind::Alert;
                self.dialog_state.show();
            }
            if f.glass_button_at(1102, Rect { x: ov_row.x + (w3 + 8.0) * 2.0, y: ov_row.y, width: w3, height: 38.0 }, "Push Toast", GlassButtonOptions { size: GlassButtonSize::Sm, material: GlassMaterial::Tinted, tint: Some(tokens.success), tempo, ..Default::default() }).clicked {
                self.toaster_state.push("Liquid Glass Toast", Some("Tap pile to expand".into()), GlassToastKind::Success, Some("Undo".into()), now, Some(6.0));
            }
        });
    }
}

fn section_heading(f: &mut Frame<'_>, tokens: GlassTokens, text: &str) {
    let _ = f.reserve(8.0);
    let r = f.reserve(22.0);
    f.styled_text(
        r,
        text,
        tokens.text_muted,
        TextStyle {
            size: 12.0,
            weight: 600,
            align: 0,
            ..TextStyle::default()
        },
    );
}
