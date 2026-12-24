//! `GlassButtonGroup` (Share) — related actions sharing one unified body of glass.
//! Ported from bilalgursen/liquid-glass (`glass-button-group.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, DrawCommand, Frame, Rect, Response, Role, TextStyle,
    systems::liquid_glass::{
        icons::GlassIcon,
        layer::{GlassLayerState, GlassRevealState, GlassSurface},
        tokens::{GlassMaterial, GlassTempo},
    },
};

/// Orientation of `GlassButtonGroup`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassButtonGroupOrientation {
    #[default]
    Horizontal,
    Vertical,
}

/// Entry inside a `GlassButtonGroup`.
#[derive(Clone, Copy, Debug)]
pub enum GlassButtonGroupItem<'a> {
    Action {
        id: u64,
        label: &'a str,
        enabled: bool,
        selected: bool,
    },
    Text(&'a str),
    Separator,
}

/// Options for `GlassButtonGroup`.
#[derive(Clone, Copy, Debug)]
pub struct GlassButtonGroupOptions {
    pub orientation: GlassButtonGroupOrientation,
    pub material: GlassMaterial,
    pub tint: Option<Color>,
    pub tempo: GlassTempo,
}

impl Default for GlassButtonGroupOptions {
    fn default() -> Self {
        Self {
            orientation: GlassButtonGroupOrientation::Horizontal,
            material: GlassMaterial::Clear,
            tint: None,
            tempo: GlassTempo::Default,
        }
    }
}

/// An icon action inside a `GlassButtonGroup` that optionally reveals its word (`reveal`) on
/// hover or when `always_open` (`--glass-open: 1`) is active, growing the glass body seamlessly.
#[derive(Clone, Copy, Debug)]
pub struct GlassRevealItem<'a> {
    pub id: u64,
    pub icon: GlassIcon,
    pub reveal: &'a str,
    /// Measured width (px) of `reveal` at `14px/600` (`text-sm font-semibold`).
    pub word_width: f32,
    /// Keeps the word revealed regardless of hover (mirrors `--glass-open: 1`).
    pub always_open: bool,
    pub enabled: bool,
}

/// Persistent per-body state for a single glass body inside a `GlassButtonGroup` toolbar.
#[derive(Clone, Copy, Debug, Default)]
pub struct GlassButtonGroupBodyState {
    pub layer: GlassLayerState,
    pub reveals: [GlassRevealState; 4],
    pub hovered_item: Option<usize>,
    last_item_rects: [Rect; 4],
    last_item_count: u8,
}

/// Visual options for one glass body rendered via [`Frame::glass_reveal_group_body`].
#[derive(Clone, Copy, Debug)]
pub struct GlassRevealGroupOptions {
    pub material: GlassMaterial,
    pub tint: Option<Color>,
    /// Text/icon color inside the pill.
    pub foreground: Color,
    /// Clear-glass frost tint cover (`0.6` default matching `GlassLayer`).
    pub clear_frost: f32,
    /// Outer border inset (`1.0` for `material="clear"` fallback border `42×42`, `0.0` for `tinted` `40×40`).
    pub border_pad: f32,
    pub pull: bool,
}

impl Default for GlassRevealGroupOptions {
    fn default() -> Self {
        Self {
            material: GlassMaterial::Tinted,
            tint: Some(Color(255, 255, 255, 255)),
            foreground: Color(23, 23, 23, 255),
            clear_frost: 0.6,
            border_pad: 0.0,
            pull: true,
        }
    }
}

impl GlassButtonGroupBodyState {
    /// Advance reveal transitions for `items` (using previous-frame hover to avoid layout-shift flicker)
    /// and return the exact current body `(width, height)` in px so outer toolbars can re-center
    /// smoothly and push sibling glass bodies with zero lag (`followGlass` parity).
    pub fn measure_and_step(
        &mut self,
        f: &mut Frame<'_>,
        items: &[GlassRevealItem<'_>],
        border_pad: f32,
    ) -> [f32; 2] {
        // Compute current-frame hover IMMEDIATELY against last frame's laid-out item rects (0-frame lag!).
        if self.last_item_count as usize == items.len().min(4) {
            self.hovered_item = f.input.pointer.and_then(|p| {
                self.last_item_rects[..self.last_item_count as usize]
                    .iter()
                    .position(|r| r.width > 0.5 && r.contains(p))
            });
        }
        let mut inner_w = 0.0_f32;
        for (i, item) in items.iter().take(4).enumerate() {
            let shown = self.hovered_item == Some(i) && item.enabled;
            let open = self.reveals[i].step(f, shown, item.always_open);
            // Exact `glass-button-group.tsx` md item width: `max(32, 16 + (2*14 + 8 + word_w) * open)`
            let item_w = (16.0 + (36.0 + item.word_width) * open).max(32.0);
            inner_w += item_w;
        }
        // `p-1` (4px each side) + optional `border` (1px each side for `material="clear"`)
        let pad = 4.0 + border_pad;
        [inner_w + pad * 2.0, 32.0 + pad * 2.0]
    }
}

impl Frame<'_> {
    /// Render one unified `GlassButtonGroup` glass body with verbatim `GlassLayer` wobble/swell/pull/
    /// `GLOW`/`LIGHT`/`MIRROR`/`COHESION` and `GlassReveal` (`320ms cubic-bezier(0.4, 0, 0.6, 1)`).
    /// Call `state.measure_and_step(...)` beforehand to compute exact centered `bounds`.
    /// Returns the index of any clicked item.
    pub fn glass_reveal_group_body(
        &mut self,
        bounds: Rect,
        items: &[GlassRevealItem<'_>],
        state: &mut GlassButtonGroupBodyState,
        options: GlassRevealGroupOptions,
    ) -> Option<usize> {
        let ptr = self.input.pointer;
        let body_hovered = ptr.is_some_and(|p| bounds.contains(p));
        let any_enabled = items.iter().any(|it| it.enabled);
        let layer = self.step_glass_layer(bounds, &mut state.layer, body_hovered, options.pull, any_enabled);

        let radius = layer.bounds.height * 0.5;
        self.paint_glass_layer(
            layer,
            options.material,
            options.tint,
            options.clear_frost,
            radius,
            any_enabled,
        );

        let pad = 4.0 + options.border_pad;
        let cx = bounds.x + bounds.width * 0.5;
        let cy = bounds.y + bounds.height * 0.5;
        let mut cursor_x = bounds.x + pad;
        let item_y = bounds.y + pad;
        let mut next_hover = None;
        let mut clicked = None;

        // Content rides the host CSS scale + pull translation identically to `glass-layer.tsx`!
        let needs_xform = (layer.content_scale[0] - 1.0).abs() > 1e-4
            || (layer.content_scale[1] - 1.0).abs() > 1e-4
            || layer.translate[0].abs() > 1e-3
            || layer.translate[1].abs() > 1e-3;
        if needs_xform {
            self.push_transform([cx, cy], layer.translate, layer.content_scale, 0.0);
        }

        let item_count = items.len().min(4);
        state.last_item_count = item_count as u8;
        for (i, item) in items.iter().take(4).enumerate() {
            let open = state.reveals[i].value();
            let item_w = (16.0 + (36.0 + item.word_width) * open).max(32.0);
            let r = Rect {
                x: cursor_x,
                y: item_y,
                width: item_w,
                height: 32.0,
            };
            cursor_x += item_w;

            // Hit-test in rest coordinates (plus pull translation) for rock-solid hover stability.
            let hit_r = Rect {
                x: r.x + layer.translate[0],
                y: r.y + layer.translate[1],
                width: r.width,
                height: r.height,
            };
            state.last_item_rects[i] = hit_r;
            let resp = self.interact(item.id, hit_r, item.enabled);
            if ptr.is_some_and(|p| hit_r.contains(p)) {
                next_hover = Some(i);
            }
            if resp.clicked {
                clicked = Some(i);
            }

            let fg = if item.enabled {
                options.foreground
            } else {
                options.foreground.opacity(0.4)
            };

            // Center `[16px icon][(8px gap + word_w) * open]` inside `item_w`.
            let word_box_w = (8.0 + item.word_width) * open;
            let content_w = 16.0 + word_box_w;
            let icon_x = r.x + (r.width - content_w) * 0.5;
            let icon_rect = Rect {
                x: icon_x,
                y: r.y + 8.0,
                width: 16.0,
                height: 16.0,
            };
            item.icon.paint(self, icon_rect, fg);

            if open > 0.01 && word_box_w > 0.5 {
                let clip_r = Rect {
                    x: icon_x + 16.0,
                    y: r.y,
                    width: word_box_w,
                    height: r.height,
                };
                self.commands.push(DrawCommand::PushClip(clip_r));
                self.styled_text(
                    Rect {
                        x: icon_x + 24.0,
                        y: r.y,
                        width: item.word_width + 12.0,
                        height: r.height,
                    },
                    item.reveal,
                    fg.opacity(open),
                    TextStyle {
                        size: 14.0,
                        weight: 600,
                        align: 0,
                        padding: 0.0,
                        ..TextStyle::default()
                    },
                );
                self.commands.push(DrawCommand::PopClip);
            }

            self.semantic(resp, Role::Button, item.reveal, false, None, None, None);
        }

        if needs_xform {
            self.pop_transform();
        }
        state.hovered_item = next_hover;
        clicked
    }

    /// Share: unified glass body holding related actions, text segments, and separators.
    /// Returns `(group_bounds, clicked_action_index)`.
    pub fn glass_button_group(
        &mut self,
        id: u64,
        items: &[GlassButtonGroupItem<'_>],
        options: GlassButtonGroupOptions,
    ) -> (Rect, Option<usize>) {
        let action_count = items
            .iter()
            .filter(|i| !matches!(i, GlassButtonGroupItem::Separator))
            .count()
            .max(1);
        let h = match options.orientation {
            GlassButtonGroupOrientation::Horizontal => 42.0,
            GlassButtonGroupOrientation::Vertical => action_count as f32 * 40.0,
        };
        let bounds = self.allocate(h);
        self.glass_button_group_at(id, bounds, items, options)
    }

    pub fn glass_button_group_at(
        &mut self,
        id: u64,
        bounds: Rect,
        items: &[GlassButtonGroupItem<'_>],
        options: GlassButtonGroupOptions,
    ) -> (Rect, Option<usize>) {
        let tokens = self.glass_tokens();
        let ptr_inside = self.input.pointer.is_some_and(|p| bounds.contains(p));
        let group_pressed = ptr_inside && self.input.pressed;
        let wobble = self.sample_glass_wobble(id, bounds, ptr_inside, group_pressed, false, options.tempo);
        let radius = match options.orientation {
            GlassButtonGroupOrientation::Horizontal => wobble.bounds.height * 0.5,
            GlassButtonGroupOrientation::Vertical => 18.0,
        };

        self.paint_glass_surface(
            wobble.bounds,
            GlassSurface {
                material: options.material,
                tint: options.tint,
                radius,
                frost: 0.24,
                strength: 1.0,
                elevation: 0.9 + 0.35 * wobble.hover_y.max(0.0),
                pointer_glow: self.input.pointer.filter(|p| wobble.bounds.contains(*p)),
                glow_amount: if ptr_inside { 0.42 } else { 0.0 },
                enabled: true,
            },
        );

        let slots = items
            .iter()
            .filter(|i| !matches!(i, GlassButtonGroupItem::Separator))
            .count()
            .max(1);
        let mut slot_idx = 0usize;
        let mut clicked = None;

        let is_light_tint = options.material == GlassMaterial::Tinted
            && options.tint.is_some_and(|c| {
                0.2126 * c.0 as f32 + 0.7152 * c.1 as f32 + 0.0722 * c.2 as f32 > 140.0
            });
        let item_fg = if is_light_tint {
            Color(24, 24, 27, 255)
        } else if options.material == GlassMaterial::Tinted {
            Color(255, 255, 255, 255)
        } else {
            tokens.text
        };

        for (i, item) in items.iter().enumerate() {
            match *item {
                GlassButtonGroupItem::Separator => {
                    let frac = slot_idx as f32 / slots as f32;
                    let line_color = if is_light_tint {
                        Color(0, 0, 0, 36)
                    } else {
                        tokens.rim_light.opacity(0.32)
                    };
                    match options.orientation {
                        GlassButtonGroupOrientation::Horizontal => {
                            let x = wobble.bounds.x + wobble.bounds.width * frac;
                            self.commands.push(DrawCommand::Line {
                                from: [x, wobble.bounds.y + 8.0],
                                to: [x, wobble.bounds.y + wobble.bounds.height - 8.0],
                                width: 1.0,
                                color: line_color,
                            });
                        }
                        GlassButtonGroupOrientation::Vertical => {
                            let y = wobble.bounds.y + wobble.bounds.height * frac;
                            self.commands.push(DrawCommand::Line {
                                from: [wobble.bounds.x + 10.0, y],
                                to: [wobble.bounds.x + wobble.bounds.width - 10.0, y],
                                width: 1.0,
                                color: line_color,
                            });
                        }
                    }
                }
                GlassButtonGroupItem::Text(text) => {
                    let r = group_slot_rect(wobble.bounds, options.orientation, slot_idx, slots);
                    slot_idx += 1;
                    self.styled_text(
                        r,
                        text,
                        item_fg.opacity(0.7),
                        TextStyle {
                            size: 13.5,
                            weight: 500,
                            align: 1,
                            padding: 8.0,
                            ..TextStyle::default()
                        },
                    );
                }
                GlassButtonGroupItem::Action {
                    id: item_id,
                    label,
                    enabled,
                    selected,
                } => {
                    let r = group_slot_rect(wobble.bounds, options.orientation, slot_idx, slots);
                    slot_idx += 1;
                    let resp: Response = self.interact(item_id, r, enabled);
                    if resp.clicked {
                        clicked = Some(i);
                    }
                    if selected || resp.hovered {
                        self.commands.push(DrawCommand::RoundedRect {
                            bounds: r.inset(3.0),
                            radius: (r.height.min(r.width) * 0.42).min(18.0),
                            color: if selected {
                                tokens.accent.opacity(if is_light_tint { 0.16 } else { 0.24 })
                            } else if is_light_tint {
                                Color(0, 0, 0, 18)
                            } else {
                                tokens.rim_light.opacity(0.14)
                            },
                        });
                        if selected && is_light_tint {
                            self.commands.push(DrawCommand::Outline {
                                bounds: r.inset(2.0),
                                radius: (r.height.min(r.width) * 0.44).min(19.0),
                                width: 1.5,
                                color: tokens.accent,
                            });
                        }
                    }
                    let fg = if !enabled {
                        item_fg.opacity(0.42)
                    } else {
                        item_fg
                    };
                    self.styled_text(
                        r,
                        label,
                        fg,
                        TextStyle {
                            size: 14.0,
                            weight: if selected { 600 } else { 500 },
                            align: 1,
                            padding: 10.0,
                            ..TextStyle::default()
                        },
                    );
                    self.focus_ring(resp);
                    self.semantic(resp, Role::Button, label, selected, None, None, None);
                }
            }
        }

        (wobble.bounds, clicked)
    }
}

fn group_slot_rect(
    bounds: Rect,
    orientation: GlassButtonGroupOrientation,
    index: usize,
    total: usize,
) -> Rect {
    let n = total.max(1) as f32;
    match orientation {
        GlassButtonGroupOrientation::Horizontal => {
            let w = bounds.width / n;
            Rect {
                x: bounds.x + w * index as f32,
                y: bounds.y,
                width: w,
                height: bounds.height,
            }
        }
        GlassButtonGroupOrientation::Vertical => {
            let h = bounds.height / n;
            Rect {
                x: bounds.x,
                y: bounds.y + h * index as f32,
                width: bounds.width,
                height: h,
            }
        }
    }
}
