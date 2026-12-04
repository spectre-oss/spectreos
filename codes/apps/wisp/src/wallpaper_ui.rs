use super::*;
use crate::wallpaper::{self, Destination, Pending, Source};
use std::sync::mpsc;

const ID: u64 = LAUNCHER_ID + 6000;

fn rect(parent: Rect, x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x: parent.x + x,
        y: parent.y + y,
        width,
        height,
    }
}

fn button(f: &mut Frame<'_>, id: u64, b: Rect, label: &str, active: bool, p: Palette) -> bool {
    let response = f.target(ID + id, b, label, true, Role::Button);
    let foreground = if active {
        p.on_primary_container
    } else {
        p.on_surface
    };
    f.paint_rect(
        b,
        b.height.min(54.0) * 0.5,
        if active {
            p.primary_container
        } else {
            p.card_elevated
        },
    );
    f.state_layer(response, b.height.min(54.0) * 0.5, foreground);
    f.styled_text(b.inset(4.0), label, foreground, text_style(14.0, 600, 1));
    response.clicked
}

fn line(f: &mut Frame<'_>, b: Rect, label: &str, color: Color, size: f32, font: usize) {
    f.styled_text(
        b,
        label,
        color,
        wallpaper::customize_font(text_style(size, 500, 0), font),
    );
}

fn caption(f: &mut Frame<'_>, b: Rect, label: &str, color: Color) {
    f.styled_text(b, label, color, text_style(14.0, 600, 1));
}

fn overlay_preview(
    clock: ClockReading,
    f: &mut Frame<'_>,
    b: Rect,
    lock: bool,
    p: Palette,
    sys: &SystemState,
    font: usize,
) {
    let white = Color(255, 255, 255, 255);
    f.paint_rect(
        rect(b, 0.0, 0.0, b.width, b.height * 0.15),
        0.0,
        Color(0, 0, 0, 34),
    );
    let s = (b.width / 160.0).clamp(0.6, 2.0);
    if lock {
        line(
            f,
            rect(b, 10.0 * s, b.height * 0.087, b.width - 20.0 * s, 16.0 * s),
            "Lock screen",
            white,
            11.0 * s,
            font,
        );
        f.styled_text(
            rect(b, 0.0, b.height * 0.30, b.width, b.height * 0.20),
            &clock.hm(),
            white,
            wallpaper::customize_font(text_style(31.0 * s, 600, 1), font),
        );
        paint_preview_shortcuts(f, b, sys);
    } else {
        let (columns, rows) = sys.grid_dims();
        let cw = b.width / columns as f32;
        let ch = b.height * 0.65 / rows as f32;
        let apps = [
            AppId::Files,
            AppId::Clock,
            AppId::Settings,
            AppId::Calculator,
            AppId::Camera,
        ];
        let icon_size = cw.min(ch) * 0.62;
        for (i, app) in apps
            .iter()
            .cycle()
            .take((columns * 2).min(columns * rows))
            .enumerate()
        {
            let x = (i % columns) as f32 * cw + (cw - icon_size) * 0.5;
            let y = b.height * 0.76 - (i / columns + 1) as f32 * ch;
            icons::paint_styled_app_icon(
                clock,
                f,
                rect(b, x, y, icon_size, icon_size),
                *app,
                sys.themed_icons,
                &p,
                sys.icon_shape,
            );
        }
        let pill = rect(
            b,
            b.width * 0.31,
            b.height - 9.0 * s,
            b.width * 0.38,
            2.0 * s,
        );
        f.paint_rect(pill, 3.0, white);
    }
}

fn paint_preview_shortcuts(f: &mut Frame<'_>, bounds: Rect, sys: &SystemState) {
    let scale = (bounds.width / 160.0).clamp(0.6, 2.0);
    let size = 22.0 * scale;
    let margin = 12.0 * scale;
    for (side, shortcut) in sys.lock_shortcuts.into_iter().enumerate() {
        let Some(icon) = super::lockscreen::shortcut_icon(shortcut) else {
            continue;
        };
        let x = if side == 0 {
            margin
        } else {
            bounds.width - margin - size
        };
        let circle = rect(bounds, x, bounds.height - 39.0 * scale, size, size);
        f.paint_rect(circle, size * 0.5, Color(28, 33, 43, 210));
        paint_wallpaper_system_icon(
            f,
            circle.inset(size * 0.23),
            icon,
            Color(255, 255, 255, 255),
            sys.icon_style,
        );
    }
}

impl<E: EmbeddedApps> LauncherDemo<E> {
    fn preview_wallpaper(&mut self, source: Source, from: LauncherSub, lock: bool, now: f64) {
        self.wallpaper_pending = Some(Pending::new(source, from, lock));
        self.wallpaper_load = None;
        self.ime_target = None;
        self.ime_anim.set(0.0, now, 0.20, 0.18);
        self.set_launcher_sub(LauncherSub::WallpaperPreview, true, now);
    }

    pub(super) fn paint_wallpaper_page(
        &mut self,
        f: &mut Frame<'_>,
        sub: LauncherSub,
        content: Rect,
        phone: Rect,
        now: f64,
    ) {
        let p = self.sys.palette();
        match sub {
            LauncherSub::WallpaperStyle => self.paint_style(f, content, phone, p, now),
            LauncherSub::WallpaperPicker => self.paint_wallpaper_picker(f, content, p, now),
            LauncherSub::WallpaperFiles => self.paint_wallpaper_files(f, content, p, now),
            LauncherSub::WallpaperPreview => {
                self.paint_wallpaper_preview(f, content, phone, p, now)
            }
            LauncherSub::WallpaperSettings(AppearancePage::Grid) => {
                self.paint_grid_picker(f, content, phone, p, now)
            }
            LauncherSub::WallpaperSettings(AppearancePage::Shortcuts) => {
                self.paint_shortcuts(f, content, phone, p)
            }
            LauncherSub::WallpaperSettings(AppearancePage::Font) => {
                self.paint_font_picker(f, content, p, now)
            }
            LauncherSub::WallpaperSettings(AppearancePage::Icon) => {
                self.paint_icon_picker(f, content, p)
            }
            LauncherSub::WallpaperSettings(AppearancePage::Shape) => {
                self.paint_shape_picker(f, content, p)
            }
            _ => {}
        }
    }

    fn paint_style(&mut self, f: &mut Frame<'_>, content: Rect, phone: Rect, p: Palette, now: f64) {
        const CARD_MARGIN: f32 = 24.0;
        const CARD_PADDING: f32 = 16.0;
        const CARD_TOP: f32 = 10.0;
        const ACTION_HEIGHT: f32 = 64.0;
        let card_width = (content.width - 2.0 * CARD_MARGIN).max(0.0);
        let preview_width = ((card_width - 3.0 * CARD_PADDING) * 0.5).max(0.0);
        let preview_height = preview_width * phone.height / phone.width.max(1.0);
        let card_height = CARD_PADDING + preview_height + ACTION_HEIGHT;
        let card_bottom = CARD_TOP + card_height;
        let tabs_y = card_bottom + 16.0;
        let swatches_y = tabs_y + 56.0 + 24.0;
        let swatch_tile = ((card_width - 9.0 * 4.0) / 4.0).clamp(0.0, 82.0);
        let indicator_y = swatches_y + swatch_tile + 16.0;
        let switches_y = indicator_y + 21.0;
        let appearance_y = switches_y + 115.0;
        const TILE_SIZE: f32 = 82.0;
        const ROW_SPACING: f32 = TILE_SIZE + 16.0;
        let style_height = appearance_y + ROW_SPACING * AppearancePage::ALL.len() as f32;
        let max_scroll = (style_height - content.height).max(0.0);
        self.last_scroll_max[3] = max_scroll;
        // The shell routes pointer drags. Apply only wheel input here so a
        // touch swipe in the pager cannot also move the vertical viewport.
        let input = f.input();
        let horizontal_wheel = self.wallpaper_tab_basic
            && f.pointer_in(self.wallpaper_palette_bounds)
            && input.scroll[0].abs() > input.scroll[1].abs();
        let wheel = if horizontal_wheel {
            0.0
        } else {
            f.scroll_y(content)
        };
        let clamped = self.wallpaper_scroll.clamp(0.0, max_scroll);
        if clamped != self.wallpaper_scroll {
            self.wallpaper_wheel.cancel();
            self.wallpaper_scroll = clamped;
        }
        if wheel != 0.0 {
            self.scroll_fling = None;
            self.wallpaper_wheel.offset = self.wallpaper_scroll;
            self.wallpaper_wheel.wheel(
                wheel,
                max_scroll,
                f.reduced_motion() || self.sys.anim_scale() == 0.0,
            );
            self.wallpaper_scroll = self.wallpaper_wheel.offset;
            f.continuous(content);
        }
        let canvas = Rect {
            y: content.y - self.wallpaper_scroll,
            ..content
        };
        f.within(content, |f| {
            let card = rect(canvas, CARD_MARGIN, CARD_TOP, card_width, card_height);
            f.paint_rect(card, 28.0, p.card_pure);
            for slot in 0..2 {
                let lock = slot == 0;
                let name = if lock { "Lock screen" } else { "Home screen" };
                let bounds = rect(
                    card,
                    CARD_PADDING + slot as f32 * (preview_width + CARD_PADDING),
                    CARD_PADDING,
                    preview_width,
                    preview_height,
                );
                let current = if lock {
                    &self.wallpapers.lock
                } else {
                    &self.wallpapers.home
                };
                let response = f.target(ID + 2 + slot as u64, bounds, name, true, Role::Button);
                f.within_rounded_layer(bounds, 12.0, |f| {
                    current.paint(f, bounds, self.sys.wallpaper_idx);
                    overlay_preview(
                        self.clock,
                        f,
                        bounds,
                        lock,
                        p,
                        &self.sys,
                        self.sys.font_style,
                    );
                });
                f.state_layer(response, 12.0, p.on_surface);
                if response.clicked {
                    self.preview_wallpaper(
                        Source::Current(current.clone()),
                        LauncherSub::WallpaperStyle,
                        lock,
                        now,
                    );
                }
            }
            let action = rect(
                card,
                CARD_PADDING,
                card_height - ACTION_HEIGHT + 8.0,
                card_width - 2.0 * CARD_PADDING,
                ACTION_HEIGHT - 16.0,
            );
            let label = "Change wallpaper";
            let response = f.target(ID + 4, action, label, true, Role::Button);
            f.state_layer(response, 16.0, p.primary);
            let style = text_style(14.0, 600, 1);
            let label_width = f.text_width(label, style);
            let start = (action.width - label_width - 28.0) * 0.5;
            f.paint_material_icon(
                rect(action, start, (action.height - 20.0) * 0.5, 20.0, 20.0),
                MaterialIcon::Image,
                p.primary,
            );
            f.styled_text(
                rect(action, start + 28.0, 0.0, label_width, action.height),
                label,
                p.primary,
                style,
            );
            if response.clicked {
                self.wallpaper_picker_scroll = 0.0;
                self.set_launcher_sub(LauncherSub::WallpaperPicker, true, now);
            }

            let tab_width = (card_width - 8.0) * 0.5;
            for (i, name) in ["Wallpaper colors", "Basic colors"].into_iter().enumerate() {
                let tab = rect(
                    canvas,
                    CARD_MARGIN + i as f32 * (tab_width + 8.0),
                    tabs_y,
                    tab_width,
                    56.0,
                );
                let active = self.wallpaper_tab_basic == (i == 1);
                let (fill, ink) = if active {
                    (p.primary_container, p.on_primary_container)
                } else {
                    (p.card_pure, p.on_surface_variant)
                };
                let response = f.target(ID + 5 + i as u64, tab, name, true, Role::Tab);
                f.paint_rect(tab, 12.0, fill);
                f.state_layer(response, 12.0, ink);
                f.styled_text(tab.inset(4.0), name, ink, text_style(14.0, 600, 1));
                if response.clicked {
                    self.wallpaper_tab_basic = i == 1;
                    self.wallpaper_color_pager = bhoo::CarouselState::default();
                }
            }
            const BASIC: [[u8; 3]; 12] = [
                [67, 94, 145],
                [56, 106, 77],
                [101, 90, 149],
                [140, 98, 38],
                [147, 75, 110],
                [155, 57, 58],
                [83, 109, 28],
                [12, 106, 112],
                [36, 104, 152],
                [104, 76, 56],
                [111, 88, 109],
                [83, 87, 100],
            ];
            let dynamic = self.wallpapers.home_swatch_colors(self.sys.wallpaper_idx);
            let row = rect(canvas, CARD_MARGIN, swatches_y, card_width, swatch_tile);
            self.wallpaper_palette_bounds = row.intersect(content);
            let page_count = if self.wallpaper_tab_basic {
                BASIC.len() / 4
            } else {
                1
            };
            let mut pager = std::mem::take(&mut self.wallpaper_color_pager);
            f.carousel_pages(row, page_count, &mut pager, |f, page, row| {
                let slot_width = row.width / 4.0;
                for i in 0..4 {
                    let index = page * 4 + i;
                    let color = if self.wallpaper_tab_basic {
                        let [r, g, b] = BASIC[index];
                        Color(r, g, b, 255)
                    } else {
                        dynamic[i]
                    };
                    let label = if self.wallpaper_tab_basic {
                        "Basic color"
                    } else {
                        "Wallpaper color"
                    };
                    let tile = rect(
                        row,
                        i as f32 * slot_width + (slot_width - swatch_tile) * 0.5,
                        0.0,
                        swatch_tile,
                        swatch_tile,
                    );
                    let response =
                        f.target(ID + 500 + index as u64, tile, label, true, Role::Radio);
                    let chip = tile.inset(swatch_tile * (12.0 / 82.0));
                    let active = if self.wallpaper_tab_basic && index < 4 {
                        self.sys.wallpaper_color_slot.is_none()
                            && self.sys.accent_rgb.is_none()
                            && self.sys.accent_idx == index
                    } else {
                        let matches = self.sys.accent_rgb == Some([color.0, color.1, color.2]);
                        matches
                            && (self.sys.wallpaper_color_slot
                                == (!self.wallpaper_tab_basic).then_some(i))
                    };
                    f.paint_rect(tile, 20.0, p.card_pure);
                    f.state_layer(response, 20.0, p.on_surface);
                    let white = Color(255, 255, 255, 255);
                    let black = Color(0, 0, 0, 255);
                    if self.wallpaper_tab_basic {
                        f.paint_rect(chip, chip.width * 0.5, color.mix(white, 0.14));
                    } else {
                        let half = chip.width * 0.5;
                        f.within_rounded_layer(chip, half, |f| {
                            for (i, tone) in [
                                color.mix(white, 0.45),
                                color.mix(white, 0.23),
                                color,
                                color.mix(black, 0.18),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let x = (i % 2) as f32 * half;
                                let y = (i / 2) as f32 * half;
                                f.paint_rect(rect(chip, x, y, half, half), 0.0, tone);
                            }
                        });
                    }
                    if active {
                        let badge = chip.inset(chip.width * (13.0 / 58.0));
                        f.paint_rect(badge, badge.width * 0.5, color.mix(black, 0.24));
                        f.paint_material_icon(
                            badge.inset(badge.width * 0.28),
                            MaterialIcon::Check,
                            white,
                        );
                    }
                    if response.clicked {
                        self.sys.wallpaper_color_slot = (!self.wallpaper_tab_basic).then_some(i);
                        self.sys.accent_rgb = if self.wallpaper_tab_basic && index < 4 {
                            self.sys.accent_idx = index;
                            None
                        } else {
                            Some([color.0, color.1, color.2])
                        };
                        self.sys.save_persisted_settings();
                    }
                }
            });
            if page_count > 1
                && self.wallpaper_palette_swipe
                && input.released
                && !input.cancelled
                && !input.blurred
                && let Some(pointer) = input.pointer
            {
                let dx = pointer[0] - self.press_origin[0];
                // Use a fixed short swipe for this compact palette, while
                // leaving the shared carousel in charge of tracking and settling.
                if dx <= -24.0 {
                    pager.next();
                    f.continuous(row);
                } else if dx >= 24.0 {
                    pager.previous();
                    f.continuous(row);
                }
                self.wallpaper_palette_swipe = false;
            }
            self.wallpaper_color_pager = pager;
            if page_count > 1 {
                // WallpaperPicker2 draws 5.5dp circles 10dp apart in an
                // 8dp strip. ThemePicker places it 16dp below the swatches.
                let indicator = rect(canvas, 0.0, indicator_y, canvas.width, 8.0);
                f.page_indicator(
                    ID + 16,
                    indicator,
                    page_count,
                    self.wallpaper_color_pager.index() as f32,
                    bhoo::PageIndicatorOptions {
                        dot_size: 5.5,
                        gap: 10.0,
                        active_color: Some(p.primary),
                        inactive_color: Some(p.primary.opacity(0.42)),
                        ..Default::default()
                    },
                );
                let first_x = indicator.x + (indicator.width - page_count as f32 * 10.0) * 0.5;
                for i in 0..page_count {
                    let hit = Rect {
                        x: first_x + i as f32 * 10.0,
                        y: indicator.y - 8.0,
                        width: 10.0,
                        height: 24.0,
                    };
                    if f.target(
                        ID + 17 + i as u64,
                        hit,
                        "Basic colors page",
                        true,
                        Role::Tab,
                    )
                    .clicked
                    {
                        self.wallpaper_color_pager.go_to(i);
                        f.continuous(hit);
                    }
                }
            }
            for (i, name) in ["Dark theme", "Themed icons"].into_iter().enumerate() {
                let mut value = if i == 0 {
                    self.sys.dark_theme
                } else {
                    self.sys.themed_icons
                };
                if paint_pref_switch(
                    f,
                    ID + 24 + i as u64,
                    rect(
                        canvas,
                        20.0,
                        switches_y + 55.0 * i as f32,
                        canvas.width - 40.0,
                        50.0,
                    ),
                    name,
                    None,
                    &mut value,
                    &p,
                ) {
                    if i == 0 {
                        self.sys.dark_theme = value;
                    } else {
                        self.sys.themed_icons = value;
                    }
                    self.sys.save_persisted_settings();
                }
            }
            let (cols, rows) = self.sys.grid_dims();
            let grid = format!("{cols}x{rows}");
            let shortcuts: Vec<_> = self
                .sys
                .lock_shortcuts
                .iter()
                .copied()
                .filter(|&shortcut| shortcut != 0)
                .filter_map(|shortcut| wallpaper::SHORTCUTS.get(shortcut).copied())
                .collect();
            let shortcuts = if shortcuts.is_empty() {
                "None".into()
            } else {
                shortcuts.join(", ")
            };
            let options = [
                ("App grid", grid.as_str()),
                ("Shortcuts", shortcuts.as_str()),
                (
                    "Icon",
                    wallpaper::ICON_STYLES
                        [self.sys.icon_style.min(wallpaper::ICON_STYLES.len() - 1)],
                ),
                (
                    "Font",
                    wallpaper::FONT_STYLES
                        [self.sys.font_style.min(wallpaper::FONT_STYLES.len() - 1)],
                ),
                (
                    "Shape",
                    wallpaper::ICON_SHAPES
                        [self.sys.icon_shape.min(wallpaper::ICON_SHAPES.len() - 1)],
                ),
            ];
            for (i, (kind, (title, subtitle))) in
                AppearancePage::ALL.into_iter().zip(options).enumerate()
            {
                let row = rect(
                    canvas,
                    24.0,
                    appearance_y + ROW_SPACING * i as f32,
                    canvas.width - 48.0,
                    TILE_SIZE,
                );
                let hit = Rect {
                    x: canvas.x,
                    width: canvas.width,
                    ..row
                };
                let response = f.target(ID + 30 + i as u64, hit, title, true, Role::Button);
                let tile = rect(row, row.width - TILE_SIZE, 0.0, TILE_SIZE, TILE_SIZE);
                f.paint_rect(tile, 20.0, p.card_pure);
                f.state_layer(response, 0.0, p.primary);
                let text_width = (row.width - TILE_SIZE - 16.0).max(0.0);
                line(
                    f,
                    rect(row, 0.0, 19.0, text_width, 24.0),
                    title,
                    p.on_surface,
                    20.0,
                    self.sys.font_style,
                );
                f.styled_text(
                    rect(row, 0.0, 43.0, text_width, 20.0),
                    subtitle,
                    p.on_surface_variant,
                    wallpaper::customize_font(text_style(14.0, 400, 0), self.sys.font_style),
                );
                let icon = tile.inset((TILE_SIZE - 24.0) * 0.5);
                match kind {
                    AppearancePage::Grid => {
                        for offset in [8.0, 16.0] {
                            f.paint_line(
                                [icon.x + offset, icon.y + 2.0],
                                [icon.x + offset, icon.y + 22.0],
                                2.0,
                                p.on_surface,
                            );
                            f.paint_line(
                                [icon.x + 2.0, icon.y + offset],
                                [icon.x + 22.0, icon.y + offset],
                                2.0,
                                p.on_surface,
                            );
                        }
                    }
                    AppearancePage::Shortcuts => {
                        let icons: Vec<_> = self
                            .sys
                            .lock_shortcuts
                            .iter()
                            .copied()
                            .filter_map(super::lockscreen::shortcut_icon)
                            .collect();
                        let start = icon.x - (icons.len().saturating_sub(1) as f32) * 17.0;
                        for (i, glyph) in icons.into_iter().enumerate() {
                            paint_sys_icon(
                                f,
                                Rect {
                                    x: start + i as f32 * 34.0,
                                    ..icon
                                },
                                glyph,
                                p.on_surface,
                            );
                        }
                    }
                    AppearancePage::Icon => paint_wallpaper_system_icon(
                        f,
                        icon,
                        SysIcon::Wifi,
                        p.on_surface,
                        self.sys.icon_style,
                    ),
                    AppearancePage::Font => f.styled_text(
                        tile,
                        "Aa",
                        p.on_surface,
                        wallpaper::customize_font(text_style(34.0, 500, 1), self.sys.font_style),
                    ),
                    AppearancePage::Shape => {
                        super::icons::paint_app_icon_shape(
                            f,
                            icon,
                            self.sys.icon_shape,
                            p.on_surface,
                        );
                    }
                }
                if response.clicked {
                    self.wallpaper_shortcut_side = 0;
                    self.wallpaper_shortcut_scroll = None;
                    self.wallpaper_grid_pending = None;
                    self.wallpaper_font_pending = None;
                    self.wallpaper_icon_pending = None;
                    self.wallpaper_icon_scroll =
                        self.sys.icon_style.saturating_sub(3) as f32 * 90.0;
                    f.cancel_scroll(ID + 115);
                    self.wallpaper_grid_scroll = 0.0;
                    f.cancel_scroll(ID + 90);
                    self.set_launcher_sub(LauncherSub::WallpaperSettings(kind), true, now);
                }
            }
        });
    }

    fn paint_wallpaper_picker(&mut self, f: &mut Frame<'_>, content: Rect, p: Palette, now: f64) {
        let max_scroll = (642.0 - content.height).max(0.0);
        self.last_scroll_max[3] = max_scroll;
        self.wallpaper_picker_scroll = self.wallpaper_picker_scroll.clamp(0.0, max_scroll);
        f.scroll_viewport(
            ID + 39,
            content,
            &mut self.wallpaper_picker_scroll,
            max_scroll,
        );
        let canvas = Rect {
            y: content.y - self.wallpaper_picker_scroll,
            ..content
        };
        f.within(content, |f| {
            if button(
                f,
                40,
                rect(canvas, 20.0, 8.0, canvas.width - 40.0, 60.0),
                "My photos  ·  Browse Files",
                true,
                p,
            ) {
                self.wallpaper_files
                    .set_picker(spectre_files::PickerRequest::Open {
                        filter: spectre_files::Filter::Images,
                        multiple: false,
                    });
                self.set_launcher_sub(LauncherSub::WallpaperFiles, true, now);
            }
            line(
                f,
                rect(canvas, 20.0, 78.0, canvas.width - 40.0, 32.0),
                "On-device wallpapers",
                p.on_surface,
                17.0,
                self.sys.font_style,
            );
            let width = (canvas.width - 56.0) / 3.0;
            for (index, name) in wallpaper::PRESETS.into_iter().enumerate() {
                let bounds = rect(
                    canvas,
                    18.0 + (index % 3) as f32 * (width + 10.0),
                    121.0 + (index / 3) as f32 * 170.0,
                    width,
                    142.0,
                );
                let r = f.target(ID + 41 + index as u64, bounds, name, true, Role::Button);
                f.within(bounds, |f| paint_wallpaper(f, bounds, index));
                mask_rounded_corners(f, bounds, 16.0, p.settings_bg);
                f.state_layer(r, 16.0, Color(255, 255, 255, 255));
                if self
                    .wallpapers
                    .home
                    .uses_preset(index, self.sys.wallpaper_idx)
                {
                    f.paint_material_icon(
                        rect(bounds, bounds.width - 26.0, 7.0, 19.0, 19.0),
                        MaterialIcon::Check,
                        Color(255, 255, 255, 255),
                    );
                }
                caption(f, rect(bounds, 0.0, 143.0, width, 23.0), name, p.on_surface);
                if r.clicked {
                    self.preview_wallpaper(
                        Source::Preset(index),
                        LauncherSub::WallpaperPicker,
                        false,
                        now,
                    );
                }
            }
        });
    }

    fn paint_wallpaper_files(&mut self, f: &mut Frame<'_>, content: Rect, p: Palette, now: f64) {
        if self.wallpaper_load.is_some() && self.launcher_sub == LauncherSub::WallpaperFiles {
            let ready = self.wallpaper_load.as_ref().unwrap().try_recv();
            match ready {
                Ok(Ok(source)) => {
                    self.preview_wallpaper(source, LauncherSub::WallpaperFiles, false, now);
                    return;
                }
                Ok(Err(error)) => {
                    self.wallpaper_load = None;
                    self.wallpaper_files
                        .report(format!("Could not open image: {error}"));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.wallpaper_load = None;
                    self.wallpaper_files.report("Could not prepare image");
                }
                Err(mpsc::TryRecvError::Empty) => {
                    caption(f, content, "Loading image…", p.on_surface);
                    f.continuous(content);
                    return;
                }
            }
        }
        match self
            .wallpaper_files
            .show(f, content, apps::files_appearance(&p))
        {
            spectre_files::Action::Selected(paths) => {
                if let Some(path) = paths.into_iter().next() {
                    let (send, receive) = mpsc::channel();
                    self.wallpaper_load = Some(receive);
                    std::thread::spawn(move || {
                        let _ = send.send(Pending::load(&path));
                    });
                    f.continuous(content);
                }
            }
            spectre_files::Action::Focus(id) => self.open_ime_for(id),
            spectre_files::Action::Blur => self.blur_app_text_field(now),
            spectre_files::Action::Cancelled => self.leave_wallpaper_files(now),
            _ => {}
        }
    }

    pub(super) fn leave_wallpaper_files(&mut self, now: f64) {
        self.wallpaper_load = None;
        self.set_launcher_sub(LauncherSub::WallpaperPicker, false, now);
    }

    fn paint_wallpaper_preview(
        &mut self,
        f: &mut Frame<'_>,
        content: Rect,
        phone: Rect,
        p: Palette,
        now: f64,
    ) {
        let Some(pending) = self.wallpaper_pending.as_mut() else {
            return;
        };
        let mut apply = None;
        let aspect = phone.width / phone.height.max(1.0);
        let w = (content.width - 36.0).min((content.height - 198.0).max(48.0) * aspect);
        let screen = rect(content, (content.width - w) / 2.0, 56.0, w, w / aspect);
        f.without_input(pending.show_apply, |f| {
            for (i, label) in ["Home screen", "Lock screen"].into_iter().enumerate() {
                let width = (content.width - 48.0) * 0.5;
                if button(
                    f,
                    51 + i as u64,
                    rect(content, 20.0 + i as f32 * (width + 8.0), 3.0, width, 42.0),
                    label,
                    pending.lock_tab == (i == 1),
                    p,
                ) {
                    pending.lock_tab = i == 1;
                }
            }
            f.within(screen, |f| {
                pending.paint(f, screen, self.sys.wallpaper_idx, aspect);
                overlay_preview(
                    self.clock,
                    f,
                    screen,
                    pending.lock_tab,
                    p,
                    &self.sys,
                    self.sys.font_style,
                );
            });
            mask_rounded_corners(f, screen, 22.0, p.settings_bg);
            let base = screen.y + screen.height - content.y;
            let control_width = (content.width - 56.0) / 3.0;
            let editable = matches!(pending.source, Source::Photo { .. });
            if button(
                f,
                53,
                rect(content, 20.0, base + 12.0, control_width, 40.0),
                "Info",
                pending.show_info,
                p,
            ) {
                pending.show_info = !pending.show_info;
                pending.edit = false;
            }
            if editable
                && button(
                    f,
                    54,
                    rect(
                        content,
                        28.0 + control_width,
                        base + 12.0,
                        control_width,
                        40.0,
                    ),
                    "Edit",
                    pending.edit,
                    p,
                )
            {
                pending.edit = !pending.edit;
                pending.show_info = false;
            }
            if button(
                f,
                55,
                rect(
                    content,
                    36.0 + 2.0 * control_width,
                    base + 12.0,
                    control_width,
                    40.0,
                ),
                "Apply",
                true,
                p,
            ) {
                pending.show_apply = true;
                pending.drag = None;
            }
            if pending.show_info {
                caption(
                    f,
                    rect(content, 10.0, base + 62.0, content.width - 20.0, 34.0),
                    &pending.info(),
                    p.on_surface,
                );
            }
            if pending.edit {
                let zone = f.target(
                    ID + 56,
                    screen,
                    "Move photo within crop",
                    true,
                    Role::Button,
                );
                let input = f.input();
                if zone.pressed && !pending.show_apply {
                    if let Some(position) = input.pointer {
                        if let Some(old) = pending.drag.replace(position) {
                            pending.pan(
                                [old[0] - position[0], old[1] - position[1]],
                                screen,
                                aspect,
                            );
                        }
                    }
                } else {
                    pending.drag = None;
                }
                for (i, (label, delta)) in [("Zoom out", -0.18_f32), ("Zoom in", 0.18)]
                    .into_iter()
                    .enumerate()
                {
                    let width = (content.width - 48.0) * 0.5;
                    if button(
                        f,
                        57 + i as u64,
                        rect(
                            content,
                            20.0 + i as f32 * (width + 8.0),
                            base + 61.0,
                            width,
                            42.0,
                        ),
                        label,
                        false,
                        p,
                    ) {
                        pending.zoom = (pending.zoom + delta).clamp(1.0, 4.0);
                    }
                }
            }
        });
        if pending.show_apply {
            f.paint_rect(content, 0.0, Color(0, 0, 0, 130));
            let dialog = rect(
                content,
                20.0,
                (content.height - 272.0) * 0.54,
                content.width - 40.0,
                266.0,
            );
            f.paint_rect(dialog, 26.0, p.settings_bg);
            line(
                f,
                rect(dialog, 21.0, 12.0, dialog.width - 42.0, 48.0),
                "Set wallpaper on",
                p.on_surface,
                21.0,
                self.sys.font_style,
            );
            for (i, (label, destination)) in [
                ("Home screen", Destination::Home),
                ("Lock screen", Destination::Lock),
                ("Home and lock screens", Destination::Both),
            ]
            .into_iter()
            .enumerate()
            {
                if button(
                    f,
                    59 + i as u64,
                    rect(
                        dialog,
                        18.0,
                        62.0 + 48.0 * i as f32,
                        dialog.width - 36.0,
                        43.0,
                    ),
                    label,
                    false,
                    p,
                ) {
                    apply = Some(destination);
                }
            }
            if button(
                f,
                62,
                rect(dialog, 18.0, 212.0, dialog.width - 36.0, 40.0),
                "Cancel",
                false,
                p,
            ) {
                pending.show_apply = false;
            }
        }
        if let Some(destination) = apply {
            let prev_home = self.wallpapers.home.clone();
            let prev_lock = self.wallpapers.lock.clone();
            match self.wallpapers.apply(pending, destination, aspect) {
                Ok(()) => {
                    if destination != Destination::Lock
                        && !prev_home.same_visual(&self.wallpapers.home)
                    {
                        self.home_prev_wallpaper =
                            Some(wallpaper::WallpaperTransition::new(prev_home, now));
                    }
                    if destination != Destination::Home
                        && !prev_lock.same_visual(&self.wallpapers.lock)
                    {
                        self.lock_prev_wallpaper =
                            Some(wallpaper::WallpaperTransition::new(prev_lock, now));
                    }
                    self.wallpapers
                        .persist_runtime_state(self.sys.wallpaper_idx, self.wallpaper_dimensions);
                    if let Some(index) = self.sys.wallpaper_color_slot {
                        let Color(r, g, b, _) =
                            self.wallpapers.home_swatch_colors(self.sys.wallpaper_idx)[index];
                        self.sys.accent_rgb = Some([r, g, b]);
                        self.sys.save_persisted_settings();
                    }
                    self.wallpaper_pending = None;
                    self.set_launcher_sub(LauncherSub::WallpaperStyle, false, now);
                    self.show_toast("Wallpaper applied", now);
                }
                Err(error) => {
                    pending.show_apply = false;
                    self.show_toast(format!("Could not set wallpaper: {error}"), now);
                }
            }
        }
    }

    fn paint_grid_picker(
        &mut self,
        f: &mut Frame<'_>,
        content: Rect,
        phone: Rect,
        p: Palette,
        now: f64,
    ) {
        const TILE: f32 = 80.0;
        const GAP: f32 = 8.0;
        // Keep the launcher’s stored indices, with the captured options first.
        const OPTIONS: [(usize, usize, usize); 6] = [
            (4, 2, 2),
            (3, 3, 3),
            (1, 4, 5),
            (0, 5, 5),
            (5, 5, 6),
            (2, 4, 4),
        ];
        let row = rect(
            content,
            24.0,
            (content.height - 176.0).max(0.0),
            content.width - 24.0,
            106.0,
        );
        let aspect = phone.width / phone.height.max(1.0);
        let preview_width =
            ((row.y - content.y - 44.0).max(0.0) * aspect).min(content.width - 48.0);
        let preview = rect(
            content,
            (content.width - preview_width) * 0.5,
            20.0,
            preview_width,
            preview_width / aspect.max(f32::EPSILON),
        );
        let maximum = (OPTIONS.len() as f32 * (TILE + GAP) - GAP + 24.0 - row.width).max(0.0);
        f.scroll_viewport_horizontal(ID + 90, row, &mut self.wallpaper_grid_scroll, maximum);
        f.within(row, |f| {
            for (i, (index, columns, rows)) in OPTIONS.into_iter().enumerate() {
                let tile = rect(
                    row,
                    i as f32 * (TILE + GAP) - self.wallpaper_grid_scroll,
                    0.0,
                    TILE,
                    TILE,
                );
                let label = format!("{columns}x{rows}");
                let response = f.target(
                    ID + 92 + i as u64,
                    Rect {
                        height: row.height,
                        ..tile
                    },
                    &label,
                    true,
                    Role::Radio,
                );
                if response.clicked {
                    self.wallpaper_grid_pending = Some(index);
                }
                let selected = self.wallpaper_grid_pending.unwrap_or(self.sys.grid_idx) == index;
                let ink = if selected {
                    p.on_surface
                } else {
                    p.on_surface_variant
                };
                f.paint_rect(tile, 20.0, p.card_pure);
                f.state_layer(response, 20.0, ink);
                let squares = tile.inset(12.0);
                let step = (squares.width / columns as f32).min(squares.height / rows as f32);
                let dot = step * 0.78;
                for col in 0..columns {
                    for row in 0..rows {
                        let mark = rect(
                            tile,
                            (TILE - columns as f32 * step + step - dot) * 0.5 + col as f32 * step,
                            (TILE - rows as f32 * step + step - dot) * 0.5 + row as f32 * step,
                            dot,
                            dot,
                        );
                        f.paint_rect(mark, dot * 0.5, ink);
                    }
                }
                if selected {
                    let badge = tile.inset(24.0);
                    f.paint_rect(badge, 16.0, p.primary);
                    f.paint_material_icon(badge.inset(7.0), MaterialIcon::Check, p.on_primary);
                }
                f.styled_text(
                    rect(tile, 0.0, 82.0, TILE, 22.0),
                    &label,
                    p.on_surface,
                    text_style(12.0, 500, 1),
                );
            }
        });
        if preview.height > 0.0 {
            f.within_rounded_layer(preview, 12.0, |f| {
                self.wallpapers
                    .home
                    .paint(f, preview, self.sys.wallpaper_idx);
                let selected = self.wallpaper_grid_pending.unwrap_or(self.sys.grid_idx);
                let (_, columns, rows) = OPTIONS
                    .into_iter()
                    .find(|(index, _, _)| *index == selected)
                    .unwrap_or((0, 5, 5));
                let current = self.sys.grid_dims();
                let cell_w = preview.width * 0.96 / columns as f32;
                let cell_h = preview.height * 0.76 / rows as f32;
                let size = (cell_w * 0.56).min(cell_h * 0.6);
                let positions = if current == (columns, rows) {
                    self.home_icons
                        .iter()
                        .zip(&self.home_icon_pages)
                        .map(|((col, row, _), page)| (*col, *row, *page))
                        .collect()
                } else {
                    self.home_grid_positions(current, (columns, rows))
                };
                for ((_, _, app), (col, row, page)) in
                    self.home_icons.clone().into_iter().zip(positions)
                {
                    if page != self.home_page
                        || matches!(app, HomeApp::Builtin(app) if self.is_app_hidden(app))
                    {
                        continue;
                    }
                    let bounds = rect(
                        preview,
                        preview.width * 0.02 + (col as f32 + 0.5) * cell_w - size * 0.5,
                        preview.height * 0.08 + (row as f32 + 0.5) * cell_h - size * 0.5,
                        size,
                        size,
                    );
                    self.paint_home_shortcut(f, bounds, &app, &p);
                }
                let visible = self.visible_dock_slots();
                let step = preview.width * 0.96 / visible.len().max(1) as f32;
                let icon = step * 0.64;
                for (i, slot) in visible.into_iter().enumerate() {
                    let Some(app) = self.home_dock[slot].clone() else {
                        continue;
                    };
                    let bounds = rect(
                        preview,
                        preview.width * 0.02 + (i as f32 + 0.5) * step - icon * 0.5,
                        preview.height * 0.91 - icon * 0.5,
                        icon,
                        icon,
                    );
                    self.paint_home_shortcut(f, bounds, &app, &p);
                }
            });
        }
        if let Some(index) = self.wallpaper_grid_pending
            && button(
                f,
                99,
                rect(
                    content,
                    24.0,
                    content.height - 58.0,
                    content.width - 48.0,
                    46.0,
                ),
                "Apply",
                true,
                p,
            )
        {
            let previous = self.sys.grid_dims();
            if self.sys.grid_idx != index {
                self.sys.grid_idx = index;
                self.reflow_home_grid(previous);
                self.sys.save_persisted_settings();
                self.save_home_layout(now);
            }
            self.wallpaper_grid_pending = None;
            self.go_home(now);
        }
    }

    fn paint_shortcuts(&mut self, f: &mut Frame<'_>, content: Rect, phone: Rect, p: Palette) {
        const TILE: f32 = 76.0;
        const GAP: f32 = 8.0;
        const ROW_HEIGHT: f32 = TILE + 8.0 + 20.0;
        const ROW_TOP: f32 = 22.0 + 36.0 + 22.0;
        let compact = content.height < 520.0;
        let panel_height = ROW_TOP + ROW_HEIGHT + if compact { 12.0 } else { 62.0 };
        let panel = rect(
            content,
            24.0,
            content.height - panel_height - 28.0,
            content.width - 48.0,
            panel_height,
        );
        let preview_space = (panel.y - content.y - if compact { 32.0 } else { 60.0 }).max(0.0);
        let aspect = phone.width / phone.height.max(1.0);
        let preview_width = (preview_space * aspect).min(panel.width);
        let preview_height = preview_width / aspect.max(f32::EPSILON);
        let preview = rect(
            content,
            (content.width - preview_width) * 0.5,
            20.0,
            preview_width,
            preview_height,
        );
        f.paint_rect(panel, 28.0, p.surface_container);
        f.within_rounded_layer(panel, 28.0, |f| {
            let tab_width = (panel.width * 0.44).min(116.0);
            let tab_left = (panel.width - 2.0 * tab_width - GAP) * 0.5;
            for (side, label) in ["Left shortcut", "Right shortcut"].into_iter().enumerate() {
                let tab = rect(
                    panel,
                    tab_left + side as f32 * (tab_width + GAP),
                    22.0,
                    tab_width,
                    36.0,
                );
                let response = f.target(ID + 63 + side as u64, tab, label, true, Role::Tab);
                let active = self.wallpaper_shortcut_side == side;
                let ink = if active {
                    p.on_primary_container
                } else {
                    p.on_surface
                };
                if active {
                    f.paint_rect(tab, 12.0, p.primary_container);
                }
                f.state_layer(response, 12.0, ink);
                f.styled_text(tab, label, ink, text_style(14.0, 500, 1));
                if response.clicked && !active {
                    self.wallpaper_shortcut_side = side;
                    self.wallpaper_shortcut_scroll = None;
                    f.cancel_scroll(ID + 65);
                }
            }

            let row = rect(panel, 0.0, ROW_TOP, panel.width, ROW_HEIGHT);
            let total_width = 32.0 + (TILE + GAP) * wallpaper::SHORTCUTS.len() as f32 - GAP;
            let max_scroll = (total_width - row.width).max(0.0);
            let selected = self.sys.lock_shortcuts[self.wallpaper_shortcut_side];
            let selected_right = 16.0 + selected as f32 * (TILE + GAP) + TILE;
            let offset = self
                .wallpaper_shortcut_scroll
                .get_or_insert((selected_right + 16.0 - row.width).clamp(0.0, max_scroll));
            f.scroll_viewport_horizontal(ID + 65, row, offset, max_scroll);
            let scroll = *offset;
            f.within(row, |f| {
                for (i, label) in wallpaper::SHORTCUTS.into_iter().enumerate() {
                    let tile = rect(
                        row,
                        16.0 + i as f32 * (TILE + GAP) - scroll,
                        0.0,
                        TILE,
                        TILE,
                    );
                    let response = f.target(
                        ID + 70 + i as u64,
                        Rect {
                            height: ROW_HEIGHT,
                            ..tile
                        },
                        label,
                        true,
                        Role::Radio,
                    );
                    if i == selected {
                        f.paint_rect(tile, 20.0, p.on_surface);
                        f.paint_rect(tile.inset(2.0), 18.0, p.card_pure);
                    } else {
                        f.paint_rect(tile, 20.0, p.card_pure);
                    }
                    // Keep the label tappable, but confine feedback to the icon tile.
                    f.state_layer(
                        bhoo::Response {
                            bounds: tile,
                            ..response
                        },
                        20.0,
                        p.on_surface,
                    );
                    if let Some(icon) = super::lockscreen::shortcut_icon(i) {
                        paint_sys_icon(f, tile.inset((TILE - 24.0) * 0.5), icon, p.on_surface);
                    } else {
                        f.paint_material_icon(
                            tile.inset((TILE - 24.0) * 0.5),
                            MaterialIcon::Close,
                            p.on_surface,
                        );
                    }
                    let caption = match label {
                        "Do Not Disturb" => "Do Not Dist…",
                        "Device controls" => "Device contr…",
                        _ => label,
                    };
                    f.styled_text(
                        rect(tile, 0.0, TILE + 8.0, TILE, 20.0),
                        caption,
                        p.on_surface,
                        text_style(12.0, 500, 1),
                    );
                    if response.clicked {
                        self.sys.lock_shortcuts[self.wallpaper_shortcut_side] = i;
                        self.sys.save_persisted_settings();
                    }
                }
            });
        });

        if preview_height > 0.0 {
            f.within_rounded_layer(preview, 12.0, |f| {
                self.wallpapers
                    .lock
                    .paint(f, preview, self.sys.wallpaper_idx);
                let time = self.clock.hm();
                if let Some((hours, minutes)) = time.split_once(':') {
                    let size = preview.width * 0.46;
                    let clock_style =
                        wallpaper::customize_font(text_style(size, 300, 1), self.sys.font_style);
                    for (i, digits) in [hours, minutes].into_iter().enumerate() {
                        let line = rect(
                            preview,
                            0.0,
                            preview.height * 0.5 + (i as f32 - 1.0) * size,
                            preview.width,
                            size,
                        );
                        f.styled_text(line, digits, Color(255, 255, 255, 255), clock_style);
                    }
                }
                paint_preview_shortcuts(f, preview, &self.sys);
            });
        }
    }

    fn paint_font_picker(&mut self, f: &mut Frame<'_>, content: Rect, p: Palette, now: f64) {
        const GAP: f32 = 8.0;
        let margin = 24.0;
        let size = ((content.width - 2.0 * margin - 3.0 * GAP) / 4.0).clamp(0.0, 82.0);
        let row_width = size * 4.0 + 3.0 * GAP;
        let bottom_margin = if content.height >= 440.0 { 84.0 } else { 52.0 };
        let row = rect(
            content,
            (content.width - row_width) * 0.5,
            content.height - bottom_margin - size - 30.0,
            row_width,
            size + 30.0,
        );
        for (i, label) in wallpaper::FONT_STYLES.into_iter().enumerate() {
            let tile = rect(row, i as f32 * (size + GAP), 0.0, size, size);
            let response = f.target(
                ID + 110 + i as u64,
                Rect {
                    height: row.height,
                    ..tile
                },
                label,
                true,
                Role::Radio,
            );
            if response.clicked {
                self.wallpaper_font_pending = Some(i);
            }
            let selected = self.wallpaper_font_pending.unwrap_or(self.sys.font_style) == i;
            let ink = if selected {
                p.on_surface
            } else {
                p.on_surface_variant
            };
            f.paint_rect(tile, 20.0, p.card_pure);
            f.state_layer(
                bhoo::Response {
                    bounds: tile,
                    ..response
                },
                20.0,
                ink,
            );
            f.styled_text(
                tile,
                "Aa",
                ink,
                wallpaper::customize_font(text_style(size * 0.44, 400, 1), i),
            );
            if selected {
                let badge = rect(tile, size - 21.0, 3.0, 18.0, 18.0);
                f.paint_rect(badge, 9.0, p.primary);
                f.paint_material_icon(badge.inset(3.5), MaterialIcon::Check, p.on_primary);
            }
            f.styled_text(
                rect(tile, -3.0, size + 3.0, size + 6.0, 24.0),
                label,
                ink,
                text_style(12.0, 500, 1),
            );
        }

        let font = self.wallpaper_font_pending.unwrap_or(self.sys.font_style);
        let available = (row.y - content.y - 36.0).max(0.0);
        let height = available.min(276.0);
        if height >= 90.0 {
            let preview = rect(
                content,
                margin,
                (row.y - content.y - height) * 0.5,
                content.width - 2.0 * margin,
                height,
            );
            f.paint_rect(preview, 28.0, p.card_pure);
            f.styled_text(
                rect(preview, 0.0, height * 0.12, preview.width, 42.0),
                "ABC • abc • 123",
                p.on_surface,
                wallpaper::customize_font(text_style(28.0, 400, 1), font),
            );
            f.paint_rect(
                rect(
                    preview,
                    (preview.width - 16.0) * 0.5,
                    height * 0.49,
                    16.0,
                    2.0,
                ),
                0.0,
                p.on_surface,
            );
            for (i, text) in ["Add your favorite fonts", "to every screen"]
                .into_iter()
                .enumerate()
            {
                f.styled_text(
                    rect(
                        preview,
                        0.0,
                        height * 0.59 + i as f32 * 24.0,
                        preview.width,
                        24.0,
                    ),
                    text,
                    p.on_surface,
                    wallpaper::customize_font(text_style(20.0, 400, 1), font),
                );
            }
        }

        if let Some(font) = self.wallpaper_font_pending
            && button(
                f,
                114,
                rect(
                    content,
                    margin,
                    content.height - 48.0,
                    content.width - 2.0 * margin,
                    44.0,
                ),
                "Apply",
                true,
                p,
            )
        {
            self.sys.font_style = font;
            self.sys.save_persisted_settings();
            self.wallpaper_font_pending = None;
            self.go_back(now);
        }
    }

    fn paint_icon_picker(&mut self, f: &mut Frame<'_>, content: Rect, p: Palette) {
        const TILE: f32 = 82.0;
        const PITCH: f32 = TILE + 8.0;
        let bottom_margin = if content.height >= 440.0 { 84.0 } else { 52.0 };
        let options = rect(
            content,
            24.0,
            content.height - bottom_margin - 112.0,
            (content.width - 24.0).max(0.0),
            112.0,
        );
        let max_scroll =
            (PITCH * wallpaper::ICON_STYLES.len() as f32 + 16.0 - options.width).max(0.0);
        self.wallpaper_icon_scroll = self.wallpaper_icon_scroll.clamp(0.0, max_scroll);
        f.scroll_viewport_horizontal(
            ID + 115,
            options,
            &mut self.wallpaper_icon_scroll,
            max_scroll,
        );
        f.within(options, |f| {
            for (i, label) in wallpaper::ICON_STYLES.into_iter().enumerate() {
                let tile = rect(
                    options,
                    i as f32 * PITCH - self.wallpaper_icon_scroll,
                    0.0,
                    TILE,
                    TILE,
                );
                let response = f.target(
                    ID + 116 + i as u64,
                    Rect {
                        height: options.height,
                        ..tile
                    },
                    label,
                    true,
                    Role::Radio,
                );
                if response.clicked {
                    self.wallpaper_icon_pending = Some(i);
                }
                let selected = self.wallpaper_icon_pending.unwrap_or(self.sys.icon_style) == i;
                let ink = if selected {
                    p.on_surface
                } else {
                    p.on_surface_variant
                };
                f.paint_rect(tile, 20.0, p.card_pure);
                f.state_layer(
                    bhoo::Response {
                        bounds: tile,
                        ..response
                    },
                    20.0,
                    ink,
                );
                paint_wallpaper_system_icon(f, tile.inset(25.0), SysIcon::Wifi, ink, i);
                if selected {
                    let badge = rect(tile, TILE - 21.0, 3.0, 18.0, 18.0);
                    f.paint_rect(badge, 9.0, p.primary);
                    f.paint_material_icon(badge.inset(3.5), MaterialIcon::Check, p.on_primary);
                }
                f.styled_text(
                    rect(tile, 0.0, TILE + 3.0, TILE, 24.0),
                    label,
                    ink,
                    text_style(12.0, 500, 1),
                );
            }
        });

        let selected = self.wallpaper_icon_pending.unwrap_or(self.sys.icon_style);
        let height = (options.y - content.y - 36.0).clamp(0.0, 276.0);
        if height >= 90.0 {
            let card = rect(
                content,
                24.0,
                (options.y - content.y - height) * 0.5,
                content.width - 48.0,
                height,
            );
            f.paint_rect(card, 28.0, p.card_pure);
            let icons = [
                SysIcon::Wifi,
                SysIcon::Bluetooth,
                SysIcon::Flashlight,
                SysIcon::Airplane,
                SysIcon::Dnd,
                SysIcon::Settings,
            ];
            let size = 30.0_f32.min(height * 0.26);
            let stride = size * 2.0;
            for (i, icon) in icons.into_iter().enumerate() {
                let x = (card.width - size) * 0.5 + ((i % 3) as f32 - 1.0) * stride;
                let y = card.height * if i < 3 { 0.32 } else { 0.68 } - size * 0.5;
                paint_wallpaper_system_icon(
                    f,
                    rect(card, x, y, size, size),
                    icon,
                    p.on_surface,
                    selected,
                );
            }
        }
        if let Some(style) = self.wallpaper_icon_pending
            && button(
                f,
                123,
                rect(
                    content,
                    24.0,
                    content.height - 48.0,
                    content.width - 48.0,
                    44.0,
                ),
                "Apply",
                true,
                p,
            )
        {
            self.sys.icon_style = style;
            self.sys.save_persisted_settings();
            self.wallpaper_icon_pending = None;
        }
    }

    fn paint_shape_picker(&mut self, f: &mut Frame<'_>, content: Rect, p: Palette) {
        let width = content.width - 40.0;
        let preview = rect(
            content,
            content.width * 0.28,
            8.0,
            content.width * 0.44,
            (content.height * 0.36).clamp(100.0, 246.0),
        );
        f.within(preview, |f| {
            self.wallpapers
                .home
                .paint(f, preview, self.sys.wallpaper_idx);
            overlay_preview(
                self.clock,
                f,
                preview,
                false,
                p,
                &self.sys,
                self.sys.font_style,
            );
        });
        mask_rounded_corners(f, preview, 19.0, p.settings_bg);
        let base = preview.y + preview.height - content.y + 18.0;
        let half = (width - 8.0) * 0.5;
        for (i, label) in wallpaper::ICON_SHAPES.iter().enumerate() {
            let bounds = rect(
                content,
                20.0 + (half + 8.0) * (i % 2) as f32,
                base + 50.0 * (i / 2) as f32,
                half,
                44.0,
            );
            if button(f, 70 + i as u64, bounds, label, self.sys.icon_shape == i, p) {
                self.sys.icon_shape = i;
                self.sys.save_persisted_settings();
            }
        }
    }
}

pub(super) fn paint_wallpaper_system_icon(
    f: &mut Frame<'_>,
    bounds: Rect,
    icon: SysIcon,
    ink: Color,
    style: usize,
) {
    match style {
        1 | 2 | 3 | 4 | 6 => {
            let radius = match style {
                2 => 1.0,
                3 => 6.0,
                4 | 6 => bounds.width.min(bounds.height) * 0.5,
                _ => 4.0,
            };
            f.paint_rect(
                bounds,
                radius,
                ink.opacity(if style == 6 { 0.30 } else { 0.42 }),
            );
            if style != 6 {
                f.paint_rect(
                    bounds.inset(1.3),
                    (radius - 1.0).max(0.0),
                    Color(25, 29, 37, 240),
                );
            }
            paint_sys_icon(f, bounds.inset(bounds.width * 0.19), icon, ink);
        }
        5 => paint_sys_icon(f, bounds.inset(bounds.width * 0.22), icon, ink),
        _ => paint_sys_icon(f, bounds, icon, ink),
    }
}
