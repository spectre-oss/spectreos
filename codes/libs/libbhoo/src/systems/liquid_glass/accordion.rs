//! `GlassAccordion` (Part) — block of glass tiles that physically part when one opens,
//! rounding corners and springing open past target height while content reveals.
//! Ported from bilalgursen/liquid-glass (`glass-accordion.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, Frame, Rect, Role, TextStyle,
    systems::liquid_glass::{
        layer::GlassSurface,
        tokens::{GlassMaterial, GlassTempo},
    },
};

/// One item in a `GlassAccordion`.
#[derive(Clone, Copy, Debug)]
pub struct GlassAccordionItem<'a> {
    pub id: u64,
    pub title: &'a str,
    pub content: &'a str,
    pub content_height: f32,
}

/// Caller-owned state for `GlassAccordion`.
#[derive(Clone, Debug, Default)]
pub struct GlassAccordionState {
    pub open_indices: Vec<usize>,
    pub multiple: bool,
}

impl GlassAccordionState {
    pub fn single(initial: Option<usize>) -> Self {
        Self {
            open_indices: initial.into_iter().collect(),
            multiple: false,
        }
    }
    pub fn multiple(initial: Vec<usize>) -> Self {
        Self {
            open_indices: initial,
            multiple: true,
        }
    }
    pub fn is_open(&self, index: usize) -> bool {
        self.open_indices.contains(&index)
    }
    pub fn toggle(&mut self, index: usize) {
        if let Some(pos) = self.open_indices.iter().position(|&i| i == index) {
            self.open_indices.remove(pos);
        } else {
            if !self.multiple {
                self.open_indices.clear();
            }
            self.open_indices.push(index);
        }
    }
    pub fn open_next(&mut self, len: usize) {
        if len == 0 {
            return;
        }
        let next = self.open_indices.last().map(|&i| (i + 1) % len).unwrap_or(0);
        self.open_indices.clear();
        self.open_indices.push(next);
    }
    pub fn open_previous(&mut self, len: usize) {
        if len == 0 {
            return;
        }
        let prev = self
            .open_indices
            .last()
            .map(|&i| (i + len - 1) % len)
            .unwrap_or(len - 1);
        self.open_indices.clear();
        self.open_indices.push(prev);
    }
    pub fn close_all(&mut self) {
        self.open_indices.clear();
    }
}

/// Options for `GlassAccordion`.
#[derive(Clone, Copy, Debug)]
pub struct GlassAccordionOptions {
    pub tint: Option<Color>,
    pub tempo: GlassTempo,
}

impl Default for GlassAccordionOptions {
    fn default() -> Self {
        Self {
            tint: None,
            tempo: GlassTempo::Default,
        }
    }
}

impl Frame<'_> {
    /// Part: pill-to-card glass accordion matching `glass-accordion.tsx`.
    /// Closed items are compact pills (`56px` tall) with a leading `⊕` circle-plus;
    /// opening one springs its width and height into a wide frosted card (`radius = 28px`).
    pub fn glass_accordion(
        &mut self,
        items: &[GlassAccordionItem<'_>],
        state: &mut GlassAccordionState,
        options: GlassAccordionOptions,
    ) {
        let tokens = self.glass_tokens();
        let quick = matches!(options.tempo, GlassTempo::Quick);
        // Exact upstream `MORPH` for `pills` variant (glass-accordion.tsx lines 85-100):
        // 450ms cubic-bezier(0.645, 0.045, 0.355, 1) width & height together (quick: 300ms open / 250ms close).
        let morph_ease = crate::timing::Easing::Cubic([0.645, 0.045, 0.355, 1.0]);
        let morph_open = crate::timing::TweenSpec::new(if quick { 0.30 } else { 0.45 }, morph_ease);
        let morph_close = crate::timing::TweenSpec::new(if quick { 0.25 } else { 0.45 }, morph_ease);
        let label_ease = crate::timing::Easing::Cubic([0.0, 0.0, 0.58, 1.0]);
        let label_leave = crate::timing::TweenSpec::new(if quick { 0.12 } else { 0.15 }, label_ease);
        let label_return = crate::timing::TweenSpec {
            delay: if quick { 0.15 } else { 0.20 },
            duration: if quick { 0.15 } else { 0.30 },
            easing: label_ease,
        };
        let pill_h = 56.0;

        for (idx, item) in items.iter().enumerate() {
            let is_open = state.is_open(idx);
            let open_t = self
                .animate_tween(item.id, 231, f32::from(is_open), f32::from(is_open), morph_open, morph_close)
                .clamp(0.0, 1.0);
            let open_clamped = open_t;
            let card_h = (pill_h + item.content_height.max(46.0)).max(98.0);
            let tile_h = (pill_h + (card_h - pill_h) * open_t).max(pill_h);

            let slot = self.allocate(tile_h);
            let title_style = TextStyle {
                size: 16.0,
                weight: 500,
                align: 0,
                ..TextStyle::default()
            };
            let closed_w = (self.ui.text_metrics.width(item.title, title_style) + 86.0)
                .min(slot.width);
            let open_w = slot.width;
            let tile_w = (closed_w + (open_w - closed_w) * open_t).max(closed_w);
            let bounds = Rect {
                x: slot.x,
                y: slot.y,
                width: tile_w,
                height: tile_h,
            };

            let resp = self.interact(item.id, bounds, true);
            if resp.clicked {
                state.toggle(idx);
            }

            let bg = self.ui.theme.background;
            let is_light = (0.2126 * bg.0 as f32 + 0.7152 * bg.1 as f32 + 0.0722 * bg.2 as f32) > 128.0;
            let tile_tint = options.tint.unwrap_or(if is_light {
                Color(255, 255, 255, 255)
            } else {
                Color(0, 0, 0, 255)
            });
            let radius = 27.0 + 1.0 * open_clamped;
            let mut lens = self.build_glass_lens(
                bounds,
                GlassSurface {
                    material: GlassMaterial::Clear,
                    tint: Some(tile_tint),
                    radius,
                    frost: 0.60,
                    strength: 0.0,
                    elevation: 0.85 + 0.65 * open_clamped,
                    pointer_glow: self.input.pointer.filter(|p| bounds.contains(*p)),
                    glow_amount: if resp.hovered { 0.22 } else { 0.0 },
                    enabled: true,
                },
            );
            // Exact upstream surface optics (same as glass-toast / glass-accordion): dark glass, crisp thin rim.
            lens.frost_blur = 10.25;
            lens.frost_mix = 0.89;
            lens.frost_edge = 1.15;
            lens.saturation = 1.5;
            lens.bend_curve = 12.0;
            lens.bend_depth = 0.7;
            lens.dispersion = 0.0;
            lens.shadow = 0.0;
            lens.rim = 0.0;
            lens.caustic = 0.0;
            lens.inner = 0.0;
            lens.reflection = 0.0;
            lens.fresnel = 0.0;
            lens.border = Color(255, 255, 255, 255);
            lens.border_alpha = if is_light { 0.08 } else { 0.79 };
            lens.border_width = 0.3;
            // Subtle opening illumination matching upstream `lightGlass` during pill->card morph.
            if is_open && open_t > 0.01 && open_t < 0.99 {
                let flash = (4.0 * open_t * (1.0 - open_t)).powf(0.8) * 0.42;
                lens.glow = [0.0, 0.0, bounds.width.max(bounds.height) * 0.9, flash];
            }
            self.paint_glass_lens(lens);

            // Closed pill view: leaves in 150ms (scale 1->0.9, origin-left), returns over 300ms after 200ms delay.
            let closed_alpha = self
                .animate_tween(
                    item.id,
                    233,
                    f32::from(!is_open),
                    f32::from(!is_open),
                    label_return,
                    label_leave,
                )
                .clamp(0.0, 1.0);
            if closed_alpha > 0.02 {
                let l_scale = 0.9 + 0.1 * closed_alpha;
                let pivot = [bounds.x, bounds.y + pill_h * 0.5];
                self.push_transform(pivot, [0.0, 0.0], [l_scale, l_scale], 0.0);
                let unit = 28.0 / 24.0;
                let cx = bounds.x + 28.0;
                let cy = bounds.y + pill_h * 0.5;
                let r = 10.0 * unit;
                let ink = tokens.text.opacity(closed_alpha);
                self.commands.push(crate::DrawCommand::Outline {
                    bounds: Rect { x: cx-r, y: cy-r, width: 2.0*r, height: 2.0*r },
                    radius: r,
                    width: 1.5 * unit,
                    color: ink,
                });
                for (dx, dy) in [(4.0 * unit, 0.0), (0.0, 4.0 * unit)] {
                    self.commands.push(crate::DrawCommand::Line {
                        from: [cx-dx, cy-dy], to: [cx+dx, cy+dy],
                        width: 1.5 * unit, color: ink,
                    });
                }
                self.styled_text(
                    Rect {
                        x: bounds.x + 54.0,
                        y: bounds.y,
                        width: (closed_w - 62.0).max(10.0),
                        height: pill_h,
                    },
                    item.title,
                    tokens.text.opacity(closed_alpha),
                    title_style,
                );
                self.pop_transform();
            }

            // Expanded card view: laid out at fixed `open_w` so text NEVER re-wraps while shrinking on close!
            let ease = crate::timing::Easing::Cubic(if quick { [0.23, 1.0, 0.32, 1.0] } else { [0.0, 0.0, 0.58, 1.0] });
            let enter = crate::timing::TweenSpec {
                delay: if quick { 0.1 } else { 0.15 },
                duration: if quick { 0.2 } else { 0.4 },
                easing: ease,
            };
            let exit = crate::timing::TweenSpec::new(if quick { 0.12 } else { 0.15 }, ease);
            let body_alpha = self.animate_tween(item.id, 232, f32::from(is_open), f32::from(is_open), enter, exit);
            if body_alpha > 0.02 {
                let lead = format!("{}. ", item.title);
                let full_text = format!("{lead}{}", item.content);
                let bold_style = TextStyle {
                    size: 14.5,
                    weight: 600,
                    align: 0,
                    ..TextStyle::default()
                };
                let body_style = TextStyle {
                    size: 14.5,
                    weight: 400,
                    align: 0,
                    ..TextStyle::default()
                };
                let max_w = (open_w - 56.0).max(40.0);
                let mut lines_vec = Vec::new();
                self.ui.text_metrics.lines(&full_text, max_w, body_style, |line| {
                    lines_vec.push(line.to_string());
                });
                let lead_w = self.ui.text_metrics.width(&lead, bold_style);
                let line_h = 24.0;
                let total_h = lines_vec.len() as f32 * line_h;
                let start_y = bounds.y + ((card_h - total_h) * 0.5).max(20.0);
                let rise = 16.0 * (1.0 - body_alpha);
                let soft_fg = if is_light {
                    Color(40, 40, 46, 255)
                } else {
                    Color(218, 218, 224, 255)
                };
                self.within_rounded_layer(bounds, radius, |f| {
                    for (li, line) in lines_vec.iter().enumerate() {
                        let ly = start_y + li as f32 * line_h + rise;
                        if li == 0 && line.starts_with(&lead) {
                            let rest = &line[lead.len()..];
                            f.styled_text(
                                Rect { x: bounds.x + 28.0, y: ly, width: lead_w + 4.0, height: line_h },
                                &lead,
                                tokens.text.opacity(body_alpha),
                                bold_style,
                            );
                            f.styled_text(
                                Rect { x: bounds.x + 28.0 + lead_w, y: ly, width: (max_w - lead_w).max(10.0), height: line_h },
                                rest,
                                soft_fg.opacity(body_alpha),
                                body_style,
                            );
                        } else {
                            f.styled_text(
                                Rect {
                                    x: bounds.x + 28.0,
                                    y: ly,
                                    width: max_w,
                                    height: line_h,
                                },
                                line,
                                soft_fg.opacity(body_alpha),
                                body_style,
                            );
                        }
                    }
                });
            }

            self.focus_ring(resp);
            self.semantic(resp, Role::Button, item.title, is_open, None, None, None);
        }
    }
}
