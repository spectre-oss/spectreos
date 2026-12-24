//! `GlassSearch` (Find) — multi-layer search field whose filter layers bud off its trailing
//! end as a chain of gooey droplets when empty, and melt back while growing down into results when typed in.
//! Ported from bilalgursen/liquid-glass (`glass-search.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, DrawCommand, Frame, Key, Rect, Role, Spring, TextStyle,
    systems::liquid_glass::{
        layer::GlassSurface,
        tokens::{GlassMaterial, GlassTempo},
    },
};

/// One filter layer that buds off the trailing end of `GlassSearch` when the query is empty.
#[derive(Clone, Copy, Debug)]
pub struct GlassSearchLayer<'a> {
    pub id: u64,
    pub label: &'a str,
    pub badge: &'a str,
}

/// One searchable result item.
#[derive(Clone, Copy, Debug)]
pub struct GlassSearchItem<'a> {
    pub id: u64,
    pub title: &'a str,
    pub subtitle: &'a str,
    pub layer_index: usize,
}

/// Caller-owned state for `GlassSearch`.
#[derive(Clone, Debug, Default)]
pub struct GlassSearchState {
    pub query: String,
    pub active_layer: Option<usize>,
    pub focused: bool,
}

/// Options for `GlassSearch`.
#[derive(Clone, Copy, Debug)]
pub struct GlassSearchOptions<'a> {
    pub placeholder: &'a str,
    pub tint: Option<Color>,
    pub max_results: usize,
    pub tempo: GlassTempo,
}

impl Default for GlassSearchOptions<'_> {
    fn default() -> Self {
        Self {
            placeholder: "Search…",
            tint: None,
            max_results: 5,
            tempo: GlassTempo::Default,
        }
    }
}

impl Frame<'_> {
    /// Find: multi-layer Liquid Glass search field. Returns the selected item index if clicked.
    pub fn glass_search(
        &mut self,
        id: u64,
        state: &mut GlassSearchState,
        layers: &[GlassSearchLayer<'_>],
        items: &[GlassSearchItem<'_>],
        options: GlassSearchOptions<'_>,
    ) -> Option<usize> {
        let query_lower = state.query.to_lowercase();
        let has_query = !state.query.is_empty();
        let matches: Vec<usize> = if has_query {
            items
                .iter()
                .enumerate()
                .filter(|(_, item)| {
                    state.active_layer.is_none_or(|l| item.layer_index == l)
                        && (item.title.to_lowercase().contains(&query_lower)
                            || item.subtitle.to_lowercase().contains(&query_lower))
                })
                .map(|(i, _)| i)
                .take(options.max_results.max(1))
                .collect()
        } else {
            Vec::new()
        };

        let bar_h = 48.0;
        let row_h = 44.0;
        let target_results_h = if has_query {
            if matches.is_empty() {
                68.0
            } else {
                (matches.len() as f32) * row_h + 16.0
            }
        } else {
            0.0
        };
        // Upstream SEARCH opening (`mass 7, stiffness 586, damping 132`) / closing (`mass 4, stiffness 307, damping 132`)
        // or SEARCH_QUICK (`stiffness 545, damping 47` / `841, 58`).
        let grow_spring = match options.tempo {
            GlassTempo::Quick => {
                if has_query {
                    Spring::from_stiffness_damping(545.0, 47.0, 1.0)
                } else {
                    Spring::from_stiffness_damping(841.0, 58.0, 1.0)
                }
            }
            GlassTempo::Default => {
                if has_query {
                    Spring::from_stiffness_damping(586.0, 132.0, 7.0)
                } else {
                    Spring::from_stiffness_damping(307.0, 132.0, 4.0)
                }
            }
        };
        let results_h = self
            .animate_spring(id, 246, target_results_h, target_results_h, grow_spring)
            .value
            .max(0.0);

        let bounds = self.allocate(bar_h + results_h);
        let tokens = self.glass_tokens();

        // Wait ~0.75s after focus before budding layer droplets when empty and no layer is chosen.
        let focus_elapsed = if state.focused && !has_query && state.active_layer.is_none() {
            self.animate_elapsed(id, 248) as f32
        } else {
            0.0
        };
        let show_droplets =
            state.focused && !has_query && state.active_layer.is_none() && focus_elapsed >= 0.75;
        let bud_spring = options
            .tempo
            .spring(Spring::from_stiffness_damping(545.0, 47.0, 1.0));
        let bud_t = self
            .animate_spring(
                id,
                247,
                f32::from(show_droplets),
                f32::from(show_droplets),
                bud_spring,
            )
            .value
            .clamp(0.0, 1.0);

        let droplet_count = layers.len().min(4);
        let drop_d = 42.0;
        let drop_gap = 8.0;
        let reserve_w = if droplet_count > 0 {
            (droplet_count as f32 * (drop_d + drop_gap)) * bud_t
        } else {
            0.0
        };
        let field_rect = Rect {
            x: bounds.x,
            y: bounds.y,
            width: (bounds.width - reserve_w).max(120.0),
            height: bar_h + results_h,
        };
        let bar_rect = Rect {
            x: field_rect.x,
            y: field_rect.y,
            width: field_rect.width,
            height: bar_h,
        };

        let resp = self.interact(id, bar_rect, true);
        if resp.clicked {
            state.focused = true;
        } else if state.focused && self.input.pressed {
            if let Some(ptr) = self.input.pointer {
                let total_row = Rect { x: bounds.x, y: bounds.y, width: bounds.width, height: bar_h + results_h };
                if !total_row.contains(ptr) {
                    state.focused = false;
                }
            }
        }
        let mut selected = None;
        if (resp.focused || state.focused) && !self.key_consumed {
            if let Some(key) = self.input.key {
                if key.pressed {
                    match key.key {
                        Key::Character('\u{8}') => {
                            if state.query.is_empty() {
                                state.active_layer = None;
                            } else {
                                state.query.pop();
                            }
                            self.key_consumed = true;
                        }
                        Key::Space => {
                            state.query.push(' ');
                            self.key_consumed = true;
                        }
                        Key::Character(c) if !c.is_control() => {
                            state.query.push(c);
                            self.key_consumed = true;
                        }
                        Key::Tab | Key::Right => {
                            if has_query {
                                if let Some(&top_idx) = matches.first() {
                                    let title = items[top_idx].title;
                                    if title.to_lowercase().starts_with(&query_lower) {
                                        state.query = title.to_string();
                                        self.key_consumed = true;
                                    }
                                }
                            }
                        }
                        Key::Enter => {
                            if let Some(&top_idx) = matches.first() {
                                selected = Some(top_idx);
                                state.query.clear();
                                self.key_consumed = true;
                            }
                        }
                        Key::Escape => {
                            if !state.query.is_empty() {
                                state.query.clear();
                            } else if state.active_layer.is_some() {
                                state.active_layer = None;
                            } else {
                                state.focused = false;
                            }
                            self.key_consumed = true;
                        }
                        _ => {}
                    }
                }
            }
        }

        let bg = self.ui.theme.background;
        let is_light = (0.2126 * bg.0 as f32 + 0.7152 * bg.1 as f32 + 0.0722 * bg.2 as f32) > 128.0;
        let field_tint = options.tint.unwrap_or(if is_light {
            Color(255, 255, 255, 255)
        } else {
            Color(0, 0, 0, 255)
        });
        let mut lens = self.build_glass_lens(
            field_rect,
            GlassSurface {
                material: GlassMaterial::Clear,
                tint: Some(field_tint),
                radius: 24.0,
                frost: 0.60,
                strength: 1.0,
                elevation: 1.0,
                pointer_glow: None,
                glow_amount: 0.0,
                enabled: true,
            },
        );
        let click_light = self
            .animate_spring(
                id,
                249,
                if resp.pressed { 1.0 } else { 0.0 },
                0.0,
                options.tempo.spring(Spring::from_omega_zeta(11.0, 1.0)),
            )
            .value
            .clamp(0.0, 1.0);
        if click_light > 0.01 {
            let fcx = field_rect.x + field_rect.width * 0.5;
            let fcy = field_rect.y + field_rect.height * 0.5;
            let px = self.input.pointer.map_or(fcx, |p| p[0]);
            let py = self.input.pointer.map_or(fcy, |p| p[1]);
            lens.pointer_light = [px - fcx, py - fcy, 150.0, click_light * 0.28];
        }
        lens.fresnel = 0.0;
        lens.rim = 0.0;
        lens.inner = 0.0;
        lens.reflection = 0.0;
        lens.shadow = 0.0;
        lens.border = if is_light { Color(0, 0, 0, 255) } else { Color(255, 255, 255, 255) };
        lens.border_width = 0.3;
        lens.border_alpha = if is_light { 0.08 } else { 0.79 };
        let mut drop_rects = Vec::new();
        if bud_t > 0.04 && droplet_count > 0 {
            let fcx = field_rect.x + field_rect.width * 0.5;
            let fcy = field_rect.y + field_rect.height * 0.5;
            let drop_r = drop_d * 0.5;
            let k = (bar_h * 0.30 * (1.0 - (bud_t - 0.8).max(0.0) * 4.0)).max(2.0);
            for (i, layer) in layers.iter().take(4).enumerate() {
                let x = bar_rect.x + bar_rect.width + drop_gap * bud_t + i as f32 * (drop_d + drop_gap) * bud_t;
                let dr = Rect {
                    x,
                    y: bar_rect.y + (bar_h - drop_d) * 0.5,
                    width: drop_d,
                    height: drop_d,
                };
                lens.droplets[i] = [
                    (dr.x + drop_r) - fcx,
                    (dr.y + drop_r) - fcy,
                    drop_r * bud_t,
                    k,
                ];
                drop_rects.push((i, *layer, dr));
            }
            lens.droplet_count = drop_rects.len() as u8;
        }
        self.paint_glass_lens(lens);

        for (i, layer, dr) in drop_rects {
            let active = state.active_layer == Some(i);
            let lresp = self.interact(layer.id, dr, bud_t > 0.5);
            if lresp.clicked {
                state.active_layer = if active { None } else { Some(i) };
            }
            if active {
                self.commands.push(DrawCommand::Ellipse {
                    bounds: dr.inset(3.0),
                    color: options.tint.unwrap_or(tokens.accent).opacity(0.45 * bud_t),
                });
            }
            self.styled_text(
                dr,
                layer.badge,
                if active {
                    Color(255, 255, 255, 255)
                } else {
                    tokens.text.opacity(bud_t)
                },
                TextStyle {
                    size: 12.5,
                    weight: 600,
                    align: 1,
                    ..TextStyle::default()
                },
            );
            self.semantic(lresp, Role::Button, layer.label, active, None, None, None);
        }

        // Leading magnifying-glass icon matching upstream `Search01Icon`.
        let icx = bar_rect.x + 22.0;
        let icy = bar_rect.y + bar_h * 0.5 - 1.0;
        let ic_col = tokens.text_muted;
        self.commands.push(DrawCommand::Arc {
            bounds: Rect { x: icx - 5.5, y: icy - 5.5, width: 11.0, height: 11.0 },
            start: 0.0,
            sweep: std::f32::consts::TAU,
            stroke: 1.6,
            rounded: true,
            color: ic_col,
        });
        self.commands.push(DrawCommand::Line {
            from: [icx + 4.0, icy + 4.0],
            to: [icx + 7.5, icy + 7.5],
            width: 1.6,
            color: ic_col,
        });

        // Active layer chip inside the bar when a layer droplet was chosen.
        let mut text_left = bar_rect.x + 38.0;
        if let Some(li) = state.active_layer {
            if let Some(layer) = layers.get(li) {
                let chip_style = TextStyle {
                    size: 13.0,
                    weight: 500,
                    align: 1,
                    ..TextStyle::default()
                };
                let chip_w = self.text_width(layer.label, chip_style) + 22.0;
                let chip_r = Rect {
                    x: text_left,
                    y: bar_rect.y + 10.0,
                    width: chip_w,
                    height: 28.0,
                };
                let cresp = self.interact(id.wrapping_add(90), chip_r, true);
                self.commands.push(DrawCommand::RoundedRect {
                    bounds: chip_r,
                    radius: 14.0,
                    color: if cresp.hovered {
                        Color(255, 255, 255, 38)
                    } else {
                        Color(255, 255, 255, 26)
                    },
                });
                self.styled_text(chip_r, layer.label, tokens.text, chip_style);
                if cresp.clicked {
                    state.active_layer = None;
                }
                text_left += chip_w + 8.0;
            }
        }

        let text_style = TextStyle {
            size: 15.5,
            weight: if state.query.is_empty() { 400 } else { 500 },
            align: 0,
            ..TextStyle::default()
        };
        let display_text = if state.query.is_empty() {
            options.placeholder
        } else {
            &state.query
        };
        self.styled_text(
            Rect {
                x: text_left,
                y: bar_rect.y,
                width: (bar_rect.x + bar_rect.width - text_left - 14.0).max(4.0),
                height: bar_rect.height,
            },
            display_text,
            if state.query.is_empty() {
                tokens.text_muted
            } else {
                tokens.text
            },
            text_style,
        );
        // Inline ghost completion (`no[tes] — Apps`) matching upstream `glass-search.tsx`.
        if has_query {
            if let Some(&top_idx) = matches.first() {
                let top = &items[top_idx];
                if top.title.len() > state.query.len()
                    && top.title.to_lowercase().starts_with(&query_lower)
                {
                    let suffix = &top.title[state.query.len()..];
                    let q_w = self.text_width(&state.query, text_style);
                    let suf_w = self.text_width(suffix, text_style);
                    let sx = text_left + q_w;
                    let max_x = bar_rect.x + bar_rect.width - 14.0;
                    if sx + suf_w < max_x {
                        self.commands.push(DrawCommand::RoundedRect {
                            bounds: Rect {
                                x: sx,
                                y: bar_rect.y + 13.0,
                                width: suf_w + 4.0,
                                height: 22.0,
                            },
                            radius: 5.0,
                            color: Color(255, 255, 255, 36),
                        });
                        self.styled_text(
                            Rect {
                                x: sx + 2.0,
                                y: bar_rect.y,
                                width: (max_x - sx).max(4.0),
                                height: bar_rect.height,
                            },
                            suffix,
                            tokens.text,
                            text_style,
                        );
                        if let Some(layer) = layers.get(top.layer_index) {
                            let tag = format!(" — {}", layer.label);
                            let lx = sx + suf_w + 5.0;
                            if lx + 20.0 < max_x {
                                self.styled_text(
                                    Rect {
                                        x: lx,
                                        y: bar_rect.y,
                                        width: (max_x - lx).max(4.0),
                                        height: bar_rect.height,
                                    },
                                    &tag,
                                    tokens.text_muted,
                                    TextStyle {
                                        size: 15.0,
                                        weight: 400,
                                        align: 0,
                                        ..TextStyle::default()
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }
        if state.focused {
            self.request_animation();
            let blink = ((self.input.time * 2.0) as i64) % 2 == 0;
            if blink {
                let cx_caret = if !state.query.is_empty() {
                    text_left + self.text_width(&state.query, text_style) + 1.0
                } else {
                    text_left
                };
                self.commands.push(DrawCommand::RoundedRect {
                    bounds: Rect { x: cx_caret, y: bar_rect.y + 15.0, width: 1.5, height: 18.0 },
                    radius: 0.75,
                    color: Color(255, 255, 255, 230),
                });
            }
        }

        if results_h > 8.0 {
            self.commands.push(DrawCommand::Line {
                from: [field_rect.x + 16.0, bar_rect.y + bar_h],
                to: [field_rect.x + field_rect.width - 16.0, bar_rect.y + bar_h],
                width: 1.0,
                color: Color(255, 255, 255, 26),
            });
            self.within_rounded_layer(field_rect, 24.0, |f| {
                if matches.is_empty() {
                    // Centered "No results" matching upstream `CommandEmpty`.
                    f.styled_text(
                        Rect {
                            x: field_rect.x + 16.0,
                            y: bar_rect.y + bar_h,
                            width: (field_rect.width - 32.0).max(4.0),
                            height: results_h,
                        },
                        "No results",
                        tokens.text_muted,
                        TextStyle {
                            size: 14.0,
                            weight: 400,
                            align: 1,
                            ..TextStyle::default()
                        },
                    );
                } else {
                    let mut y = bar_rect.y + bar_h + 8.0;
                    for (rank_i, &item_idx) in matches.iter().enumerate() {
                        let item = &items[item_idx];
                        let r = Rect {
                            x: field_rect.x + 8.0,
                            y,
                            width: (field_rect.width - 16.0).max(4.0),
                            height: row_h,
                        };
                        let iresp = f.interact(item.id, r, true);
                        if iresp.hovered || rank_i == 0 {
                            f.commands.push(DrawCommand::RoundedRect {
                                bounds: r,
                                radius: 16.0,
                                color: Color(255, 255, 255, if iresp.hovered { 30 } else { 22 }),
                            });
                        }
                        if let Some(layer) = layers.get(item.layer_index) {
                            f.styled_text(
                                Rect {
                                    x: r.x + 10.0,
                                    y: r.y,
                                    width: 24.0,
                                    height: r.height,
                                },
                                layer.badge,
                                tokens.text,
                                TextStyle {
                                    size: 14.0,
                                    weight: 500,
                                    align: 1,
                                    ..TextStyle::default()
                                },
                            );
                            if state.active_layer.is_none() {
                                f.styled_text(
                                    Rect {
                                        x: r.x + r.width - 68.0,
                                        y: r.y,
                                        width: 58.0,
                                        height: r.height,
                                    },
                                    layer.label,
                                    tokens.text_muted,
                                    TextStyle {
                                        size: 12.0,
                                        weight: 400,
                                        align: 2,
                                        ..TextStyle::default()
                                    },
                                );
                            }
                        }
                        let has_sub = !item.subtitle.is_empty();
                        f.styled_text(
                            Rect {
                                x: r.x + 42.0,
                                y: if has_sub { r.y + 5.0 } else { r.y },
                                width: (r.width - 114.0).max(4.0),
                                height: if has_sub { 19.0 } else { r.height },
                            },
                            item.title,
                            tokens.text,
                            TextStyle {
                                size: 15.0,
                                weight: 500,
                                align: 0,
                                ..TextStyle::default()
                            },
                        );
                        if has_sub {
                            f.styled_text(
                                Rect {
                                    x: r.x + 42.0,
                                    y: r.y + 23.0,
                                    width: (r.width - 114.0).max(4.0),
                                    height: 16.0,
                                },
                                item.subtitle,
                                tokens.text_muted,
                                TextStyle {
                                    size: 12.0,
                                    weight: 400,
                                    align: 0,
                                    ..TextStyle::default()
                                },
                            );
                        }
                        if iresp.clicked {
                            selected = Some(item_idx);
                            state.query.clear();
                        }
                        f.semantic(iresp, Role::MenuItem, item.title, false, None, None, None);
                        y += row_h;
                    }
                }
            });
        }

        self.focus_ring(resp);
        self.semantic(resp, Role::TextField, options.placeholder, false, None, None, None);
        selected
    }
}
