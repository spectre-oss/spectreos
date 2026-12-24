//! `GlassMenu` (Grow) — rich menu growing out of its trigger on any side, with groups,
//! labels, shortcuts, checkbox items, radio items, separators, and submenu triggers.
//! Ported from bilalgursen/liquid-glass (`glass-menu.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, DrawCommand, Frame, Rect, Role, TextStyle,
    systems::liquid_glass::{
        button::GlassButtonOptions,
        icons::GlassIcon,
        layer::GlassSurface,
        popup::{GlassPopupAlign, GlassPopupOpening, GlassPopupSide, GlassPopupState},
        tokens::{GlassMaterial, GlassTempo},
    },
};

/// Entry inside a `GlassMenu`.
#[derive(Clone, Copy, Debug)]
pub enum GlassMenuEntry<'a> {
    Item {
        id: u64,
        label: &'a str,
        shortcut: Option<&'a str>,
        disabled: bool,
    },
    Checkbox {
        id: u64,
        label: &'a str,
        checked: bool,
        disabled: bool,
    },
    Radio {
        id: u64,
        label: &'a str,
        selected: bool,
        disabled: bool,
    },
    SubTrigger {
        id: u64,
        label: &'a str,
        disabled: bool,
    },
    Label(&'a str),
    Separator,
}

/// Outline marks for common menu actions.
#[derive(Clone, Copy, Debug)]
pub enum MenuMark { Heart, Share, Download, Folder, Trash, None }

impl MenuMark {
    fn paint(self, f: &mut Frame<'_>, x: f32, y: f32, ink: Color) {
        let paths: &[&[(u8,u8)]] = match self {
            Self::Heart => &[&[(8,14),(2,8),(1,5),(2,3),(4,2),(6,2),(8,4),(10,2),(12,2),(14,3),(15,5),(14,8),(8,14)]],
            Self::Share => &[&[(4,8),(11,4)], &[(4,8),(11,12)]],
            Self::Download => &[&[(8,1),(8,10)], &[(4,7),(8,11),(12,7)], &[(1,11),(2,14),(14,14),(15,11)]],
            Self::Folder => &[&[(1,7),(1,3),(6,3),(8,5),(15,5),(14,14),(2,14),(1,12)], &[(1,9),(8,9)], &[(6,7),(8,9),(6,11)]],
            Self::Trash => &[&[(1,4),(15,4)], &[(5,4),(6,2),(10,2),(11,4)], &[(3,5),(4,14),(12,14),(13,5)], &[(6,7),(6,11)], &[(10,7),(10,11)]],
            Self::None => &[],
        };
        for path in paths {
            for pair in path.windows(2) {
                let point = |(a,b): (u8,u8)| [x+a as f32,y+b as f32];
                f.paint_line(point(pair[0]),point(pair[1]),1.2,ink);
            }
        }
        if matches!(self, Self::Share) {
            for (dx,dy) in [(3.,8.),(12.,3.),(12.,13.)] {
                f.commands.push(DrawCommand::Outline { bounds: Rect { x:x+dx-2., y:y+dy-2., width:4., height:4. }, radius:2., width:1.2, color:ink });
            }
        }
    }
}

/// Options for `GlassMenu`.
#[derive(Clone, Copy, Debug)]
pub struct GlassMenuOptions {
    pub leading_marks: &'static [MenuMark],
    pub destructive: Option<usize>,
    pub side: GlassPopupSide,
    pub material: GlassMaterial,
    pub tint: Option<Color>,
    pub width: f32,
    pub tempo: GlassTempo,
}

impl Default for GlassMenuOptions {
    fn default() -> Self {
        Self {
            side: GlassPopupSide::Bottom,
            material: GlassMaterial::Frosted,
            tint: None,
            width: 240.0,
            leading_marks: &[],
            destructive: None,
            tempo: GlassTempo::Default,
        }
    }
}

/// Entry inside a growing [`GlassMenu`] (`Frame::glass_menu_grow_at`).
#[derive(Clone, Copy, Debug)]
pub enum GlassMenuGrowItem<'a> {
    Action {
        id: u64,
        icon: Option<GlassIcon>,
        label: &'a str,
        destructive: bool,
        disabled: bool,
    },
    Submenu {
        id: u64,
        icon: Option<GlassIcon>,
        label: &'a str,
        items: &'a [&'a str],
        disabled: bool,
    },
    Separator,
}

/// Options for [`Frame::glass_menu_grow_at`] (`opening: 'grow'`, `glass-menu.tsx`).
#[derive(Clone, Copy, Debug)]
pub struct GlassMenuGrowOptions {
    pub side: GlassPopupSide,
    pub align: GlassPopupAlign,
    pub side_offset: f32,
    pub min_width: f32,
    pub anchor_fill: Option<Color>,
    pub trigger_icon: GlassIcon,
    pub trigger_fg: Color,
    pub tempo: GlassTempo,
}

impl Default for GlassMenuGrowOptions {
    fn default() -> Self {
        Self {
            side: GlassPopupSide::Bottom,
            align: GlassPopupAlign::End,
            side_offset: 8.0,
            min_width: 176.0, // min-w-44
            anchor_fill: Some(Color(255, 255, 255, 255)),
            trigger_icon: GlassIcon::Ellipsis,
            trigger_fg: Color(23, 23, 23, 255),
            tempo: GlassTempo::Default,
        }
    }
}

impl Frame<'_> {
    /// Grow: unified `GlassMenu` (`opening: 'grow'`, `glass-menu.tsx` + `glass-popup.tsx`) whose
    /// anchor glass pill pours seamlessly into the menu card and reverses on close.
    /// Returns the index of any activated item.
    pub fn glass_menu_grow_at(
        &mut self,
        id: u64,
        anchor: Rect,
        trigger_label: &str,
        items: &[GlassMenuGrowItem<'_>],
        state: &mut GlassPopupState,
        options: GlassMenuGrowOptions,
    ) -> Option<usize> {
        let row_h = 40.0;
        let sep_h = 9.0; // my-1 (4+4) + h-px (1)
        let total_h: f32 = 12.0
            + items
                .iter()
                .map(|it| match it {
                    GlassMenuGrowItem::Separator => sep_h,
                    GlassMenuGrowItem::Action { .. } | GlassMenuGrowItem::Submenu { .. } => row_h,
                })
                .sum::<f32>();
        let panel_w = options.min_width.max(anchor.width);
        let mut activated: Option<usize> = None;

        // Note: `GlassMenuTrigger` sits 4px inside its `GlassButtonGroup` pill (`p-1`), so
        // `align="end"` & `sideOffset=8` from the trigger button aligns 4px inside anchor right/bottom!
        let align_anchor = Rect {
            x: anchor.x + 4.0,
            y: anchor.y + 4.0,
            width: (anchor.width - 8.0).max(4.0),
            height: (anchor.height - 8.0).max(4.0),
        };
        let panel_x_end = align_anchor.x + align_anchor.width - panel_w;
        let panel_y_bot = align_anchor.y + align_anchor.height + options.side_offset;
        // Adjust side_offset so `glass_popup_grow` (which measures from `anchor`) lands on exact `panel_y_bot`.
        let effective_offset = match options.side {
            GlassPopupSide::Bottom => panel_y_bot - (anchor.y + anchor.height),
            _ => options.side_offset,
        };
        let effective_align = options.align;
        let _ = panel_x_end;

        // Zero-frame pointerup commit on open menu item (matching Base UI synchronous click close).
        if state.open && self.input.released {
            let panel_x = match effective_align {
                GlassPopupAlign::Start => anchor.x,
                GlassPopupAlign::Center => anchor.x + (anchor.width - panel_w) * 0.5,
                GlassPopupAlign::End => align_anchor.x + align_anchor.width - panel_w,
            };
            let panel_y = anchor.y + anchor.height + effective_offset;
            if let Some(p) = self.input.pointer {
                let mut y = panel_y + 6.0;
                for (idx, item) in items.iter().enumerate() {
                    match *item {
                        GlassMenuGrowItem::Separator => y += sep_h,
                        GlassMenuGrowItem::Action { disabled, .. } => {
                            let r = Rect { x: panel_x + 6.0, y, width: panel_w - 12.0, height: row_h };
                            if !disabled && r.contains(p) {
                                activated = Some(idx);
                                state.open = false;
                                break;
                            }
                            y += row_h;
                        }
                        GlassMenuGrowItem::Submenu { items: sub_items, disabled, .. } => {
                            if !disabled && !sub_items.is_empty() {
                                let sub_w = 152.0_f32;
                                let sub_h = 12.0 + sub_items.len() as f32 * row_h;
                                let sub_rect = Rect {
                                    x: panel_x + panel_w + 8.0,
                                    y: y - 6.0,
                                    width: sub_w,
                                    height: sub_h,
                                };
                                if sub_rect.contains(p) {
                                    activated = Some(idx);
                                    state.open = false;
                                    break;
                                }
                            }
                            y += row_h;
                        }
                    }
                }
            }
        }

        // Shift anchor alignment by -4px for `align="end"` so the menu's right edge aligns with
        // the inner trigger button (`anchor.right - 4`, matching `GlassMenuTrigger` inside `p-1` group).
        let align_offset = match effective_align {
            GlassPopupAlign::End => -4.0,
            GlassPopupAlign::Start => 4.0,
            GlassPopupAlign::Center => 0.0,
        };
        let menu_target = [panel_w, total_h];
        let mut sub_paint: Option<(usize, u64, Rect, &[&str], f32, bool, bool)> = None;

        self.glass_popup_grow(
            id,
            anchor,
            menu_target,
            effective_offset,
            align_offset,
            effective_align,
            state,
            options.side,
            options.anchor_fill,
            true,
            options.tempo,
            trigger_label,
            |f, trig_r, label_alpha| {
                let icon_r = Rect {
                    x: trig_r.x + (trig_r.width - 16.0) * 0.5,
                    y: trig_r.y + (trig_r.height - 16.0) * 0.5,
                    width: 16.0,
                    height: 16.0,
                };
                options.trigger_icon.paint(f, icon_r, options.trigger_fg.opacity(label_alpha));
            },
            |f, cstate| {
                let base_fg = if cstate.is_light {
                    Color(23, 23, 23, 255)
                } else {
                    Color(255, 255, 255, 255)
                };
                let red_fg = if cstate.is_light {
                    Color(220, 38, 38, 255) // text-red-600
                } else {
                    Color(248, 113, 113, 255) // text-red-400
                };
                let mut y = cstate.bounds.y + 6.0;
                let mut close_now = false;
                for (idx, item) in items.iter().enumerate() {
                    match *item {
                        GlassMenuGrowItem::Separator => {
                            // `mx-3.5 my-1 h-px bg-current/15` -> 6px pad + 14px margin = 20px inset!
                            f.paint_rect(
                                Rect {
                                    x: cstate.bounds.x + 20.0,
                                    y: y + 4.0,
                                    width: (cstate.bounds.width - 40.0).max(4.0),
                                    height: 1.0,
                                },
                                0.0,
                                base_fg.opacity(0.15 * cstate.alpha),
                            );
                            y += sep_h;
                        }
                        GlassMenuGrowItem::Submenu {
                            id: item_id,
                            icon,
                            label,
                            items: sub_items,
                            disabled,
                        } => {
                            let r = Rect {
                                x: cstate.bounds.x + 6.0,
                                y,
                                width: (cstate.bounds.width - 12.0).max(4.0),
                                height: row_h,
                            };
                            let interactive = !disabled && activated.is_none() && cstate.alpha > 0.5;
                            let sub_w = 152.0_f32;
                            let sub_h = 12.0 + sub_items.len() as f32 * row_h;
                            let sub_x = cstate.bounds.x + cstate.bounds.width + 8.0;
                            let sub_y = y - 6.0;
                            let sub_rect = Rect { x: sub_x, y: sub_y, width: sub_w, height: sub_h };
                            let sub_open = interactive
                                && f.input.pointer.is_some_and(|p| {
                                    r.contains(p)
                                        || sub_rect.contains(p)
                                        || (p[0] >= r.x + r.width
                                            && p[0] <= sub_x
                                            && p[1] >= r.y
                                            && p[1] <= r.y + row_h)
                                });
                            let resp = f.interact(item_id, r, interactive);
                            let fg = if disabled {
                                base_fg.opacity(0.4 * cstate.alpha)
                            } else {
                                base_fg.opacity(cstate.alpha)
                            };
                            if (resp.hovered || sub_open) && interactive {
                                f.commands.push(DrawCommand::RoundedRect {
                                    bounds: r,
                                    radius: 16.0,
                                    color: base_fg.opacity(0.10 * cstate.alpha),
                                });
                            }
                            if let Some(ic) = icon {
                                ic.paint(
                                    f,
                                    Rect {
                                        x: r.x + 14.0,
                                        y: r.y + (row_h - 16.0) * 0.5,
                                        width: 16.0,
                                        height: 16.0,
                                    },
                                    fg,
                                );
                            }
                            let text_x = if icon.is_some() { r.x + 40.0 } else { r.x + 14.0 };
                            f.styled_text(
                                Rect {
                                    x: text_x,
                                    y: r.y,
                                    width: (r.x + r.width - text_x - 28.0).max(4.0),
                                    height: r.height,
                                },
                                label,
                                fg,
                                TextStyle {
                                    size: 15.0,
                                    weight: 500,
                                    align: 0,
                                    padding: 0.0,
                                    ..TextStyle::default()
                                },
                            );
                            // Trailing `>` chevron (`M9 6l6 6-6 6`, opacity 0.50, matching `GlassMenuSubTrigger`).
                            let chev_x = r.x + r.width - 17.0;
                            let chev_y = r.y + row_h * 0.5;
                            let chev_col = fg.opacity(0.50);
                            f.paint_line([chev_x - 2.0, chev_y - 4.0], [chev_x + 2.0, chev_y], 1.5, chev_col);
                            f.paint_line([chev_x + 2.0, chev_y], [chev_x - 2.0, chev_y + 4.0], 1.5, chev_col);
                            f.semantic(resp, Role::MenuItem, label, false, None, None, None);
                            if !sub_items.is_empty() {
                                sub_paint = Some((idx, item_id, sub_rect, sub_items, cstate.alpha, cstate.is_light, sub_open));
                            }
                            y += row_h;
                        }
                        GlassMenuGrowItem::Action {
                            id: item_id,
                            icon,
                            label,
                            destructive,
                            disabled,
                        } => {
                            let r = Rect {
                                x: cstate.bounds.x + 6.0,
                                y,
                                width: (cstate.bounds.width - 12.0).max(4.0),
                                height: row_h,
                            };
                            let interactive = !disabled && activated.is_none() && cstate.alpha > 0.5;
                            let resp = f.interact(item_id, r, interactive);
                            let fg_raw = if destructive { red_fg } else { base_fg };
                            let fg = if disabled {
                                fg_raw.opacity(0.4 * cstate.alpha)
                            } else {
                                fg_raw.opacity(cstate.alpha)
                            };
                            if resp.hovered && interactive {
                                f.commands.push(DrawCommand::RoundedRect {
                                    bounds: r,
                                    radius: 16.0, // rounded-2xl
                                    color: fg_raw.opacity(0.10 * cstate.alpha), // bg-current/10
                                });
                            }
                            if let Some(ic) = icon {
                                ic.paint(
                                    f,
                                    Rect {
                                        x: r.x + 14.0, // px-3.5 = 14px
                                        y: r.y + (row_h - 16.0) * 0.5,
                                        width: 16.0,
                                        height: 16.0,
                                    },
                                    fg,
                                );
                            }
                            let text_x = if icon.is_some() { r.x + 40.0 } else { r.x + 14.0 }; // 14 + 16 + 10 (gap-2.5)
                            f.styled_text(
                                Rect {
                                    x: text_x,
                                    y: r.y,
                                    width: (r.x + r.width - text_x - 10.0).max(4.0),
                                    height: r.height,
                                },
                                label,
                                fg,
                                TextStyle {
                                    size: 15.0,
                                    weight: 500,
                                    align: 0,
                                    padding: 0.0,
                                    ..TextStyle::default()
                                },
                            );
                            f.semantic(resp, Role::MenuItem, label, false, None, None, None);
                            if resp.clicked {
                                activated = Some(idx);
                                close_now = true;
                            }
                            y += row_h;
                        }
                    }
                }
                close_now
            },
        );
        // Paint any open submenu card outside the parent menu's clip (`GlassMenuSubContent`).
        if let Some((parent_idx, item_id, sub_rect, sub_items, parent_alpha, is_light, sub_open)) = sub_paint {
            let sub_t = self.animate_tween(
                item_id,
                210,
                f32::from(sub_open),
                0.0,
                crate::timing::TweenSpec::new(0.15, crate::timing::Easing::Cubic([0.23, 1.0, 0.32, 1.0])),
                crate::timing::TweenSpec::new(0.10, crate::timing::Easing::Cubic([0.23, 1.0, 0.32, 1.0])),
            );
            if sub_t > 0.01 {
                let sub_alpha = sub_t * parent_alpha;
                let sub_scale = 0.97 + 0.03 * sub_t;
                let base_fg = if is_light { Color(23, 23, 23, 255) } else { Color(255, 255, 255, 255) };
                self.push_layer(sub_rect.inset(-12.0), sub_alpha);
                self.push_transform(
                    [sub_rect.x, sub_rect.y + row_h * 0.5],
                    [0.0, 0.0],
                    [sub_scale, sub_scale],
                    0.0,
                );
                let mut sub_lens = self.build_glass_lens(
                    sub_rect,
                    GlassSurface {
                        material: GlassMaterial::Clear,
                        tint: Some(if is_light { Color(255, 255, 255, 255) } else { Color(0, 0, 0, 255) }),
                        radius: 22.0,
                        frost: 0.60,
                        strength: 0.0,
                        elevation: 1.0,
                        pointer_glow: None,
                        glow_amount: 0.0,
                        enabled: true,
                    },
                );
                sub_lens.frost_blur = 10.25;
                sub_lens.frost_mix = 0.89;
                sub_lens.saturation = 1.5;
                sub_lens.bend_curve = 12.0;
                sub_lens.bend_depth = 0.7;
                sub_lens.dispersion = 0.0;
                sub_lens.shadow = 0.0;
                sub_lens.rim = 0.0;
                sub_lens.caustic = 0.0;
                sub_lens.inner = 0.0;
                sub_lens.reflection = 0.0;
                sub_lens.fresnel = 0.0;
                sub_lens.border = if is_light { Color(0, 0, 0, 255) } else { Color(255, 255, 255, 255) };
                sub_lens.border_alpha = if is_light { 0.08 } else { 0.36 };
                sub_lens.border_width = 0.55;
                self.paint_glass_lens(sub_lens);

                let mut sy = sub_rect.y + 6.0;
                for (si, &sub_label) in sub_items.iter().enumerate() {
                    let sr = Rect {
                        x: sub_rect.x + 6.0,
                        y: sy,
                        width: sub_rect.width - 12.0,
                        height: row_h,
                    };
                    let sresp = self.interact(item_id.wrapping_add(50 + si as u64), sr, sub_t > 0.5);
                    if sresp.hovered {
                        self.commands.push(DrawCommand::RoundedRect {
                            bounds: sr,
                            radius: 16.0,
                            color: base_fg.opacity(0.10),
                        });
                    }
                    self.styled_text(
                        Rect {
                            x: sr.x + 14.0,
                            y: sr.y,
                            width: (sr.width - 28.0).max(4.0),
                            height: sr.height,
                        },
                        sub_label,
                        base_fg,
                        TextStyle {
                            size: 15.0,
                            weight: 500,
                            align: 0,
                            padding: 0.0,
                            ..TextStyle::default()
                        },
                    );
                    if sresp.clicked {
                        activated = Some(parent_idx);
                        state.open = false;
                    }
                    self.semantic(sresp, Role::MenuItem, sub_label, false, None, None, None);
                    sy += row_h;
                }
                self.pop_transform();
                self.pop_layer();
            }
        }
        activated
    }

    /// Grow: rich directional menu with groups, shortcuts, checkable/radio items, and submenus.
    /// Returns the index of any activated entry.
    pub fn glass_menu(
        &mut self,
        id: u64,
        trigger_label: &str,
        entries: &[GlassMenuEntry<'_>],
        state: &mut GlassPopupState,
        options: GlassMenuOptions,
    ) -> Option<usize> {
        let trigger = self.glass_button_with(
            id,
            trigger_label,
            GlassButtonOptions {
                material: GlassMaterial::Clear,
                tint: options.tint,
                tempo: options.tempo,
                ..GlassButtonOptions::default()
            },
        );
        if trigger.clicked {
            state.toggle();
        }
        self.glass_menu_for_anchor(id.wrapping_add(12_000), trigger.bounds, entries, state, options)
    }

    /// Grow a `GlassMenu` from an explicit `anchor` rect (avoids parent `within` clipping).
    pub fn glass_menu_for_anchor(
        &mut self,
        id: u64,
        anchor: Rect,
        entries: &[GlassMenuEntry<'_>],
        state: &mut GlassPopupState,
        options: GlassMenuOptions,
    ) -> Option<usize> {
        let tokens = self.glass_tokens();
        let row_h = 40.0;
        let label_h = 24.0;
        let sep_h = 9.0;
        let total_h: f32 = 12.0
            + entries
                .iter()
                .map(|e| match e {
                    GlassMenuEntry::Label(_) => label_h,
                    GlassMenuEntry::Separator => sep_h,
                    _ => row_h,
                })
                .sum::<f32>();

        let mut activated = None;
        let mut close_after = false;

        self.glass_popup_surface(
            id,
            anchor,
            [options.width.max(anchor.width), total_h],
            state,
            GlassPopupOpening::Grow,
            options.side,
            options.material,
            options.tint,
            options.tempo,
            |f, bounds, alpha| {
                let mut y = bounds.y + 6.0;
                for (idx, entry) in entries.iter().enumerate() {
                    match *entry {
                        GlassMenuEntry::Separator => {
                            f.commands.push(DrawCommand::Line {
                                from: [bounds.x + 12.0, y + sep_h * 0.5],
                                to: [bounds.x + bounds.width - 12.0, y + sep_h * 0.5],
                                width: 1.0,
                                color: tokens.rim_light.opacity(0.22 * alpha),
                            });
                            y += sep_h;
                        }
                        GlassMenuEntry::Label(text) => {
                            let r = Rect {
                                x: bounds.x + 12.0,
                                y,
                                width: (bounds.width - 24.0).max(4.0),
                                height: label_h,
                            };
                            f.styled_text(
                                r,
                                text,
                                tokens.text_muted.opacity(alpha),
                                TextStyle {
                                    size: 11.5,
                                    weight: 600,
                                    align: 0,
                                    ..TextStyle::default()
                                },
                            );
                            y += label_h;
                        }
                        GlassMenuEntry::Item {
                            id: item_id,
                            label,
                            shortcut,
                            disabled,
                        } => {
                            let r = Rect {
                                x: bounds.x + 6.0,
                                y,
                                width: (bounds.width - 12.0).max(4.0),
                                height: row_h,
                            };
                            let resp = f.interact(item_id, r, !disabled && alpha > 0.5);
                            if resp.hovered {
                                f.commands.push(DrawCommand::RoundedRect {
                                    bounds: r,
                                    radius: 10.0,
                                    color: tokens.rim_light.opacity(0.15 * alpha),
                                });
                            }
                            let fg = if disabled {
                                tokens.text_muted.opacity(0.45 * alpha)
                            } else {
                                tokens.text.opacity(alpha)
                            };
                            let fg = if options.destructive == Some(idx) && !disabled { Color(255, 75, 85, 255).opacity(alpha) } else { fg };
                            let mut label_rect = r;
                            if let Some(mark) = options.leading_marks.get(idx) {
                                mark.paint(f, r.x + 14.0, r.y + (row_h - 16.0) * 0.5, fg);
                                label_rect.x += 30.0;
                                label_rect.width -= 30.0;
                            }
                            f.styled_text(
                                label_rect,
                                label,
                                fg,
                                TextStyle {
                                    size: 15.0,
                                    weight: 500,
                                    align: 0,
                                    padding: 10.0,
                                    ..TextStyle::default()
                                },
                            );
                            if let Some(sc) = shortcut {
                                f.styled_text(
                                    r,
                                    sc,
                                    tokens.text_muted.opacity(0.85 * alpha),
                                    TextStyle {
                                        size: 12.0,
                                        weight: 400,
                                        align: 2,
                                        padding: 10.0,
                                        ..TextStyle::default()
                                    },
                                );
                            }
                            f.semantic(resp, Role::MenuItem, label, false, None, None, None);
                            if resp.clicked {
                                activated = Some(idx);
                                close_after = true;
                            }
                            y += row_h;
                        }
                        GlassMenuEntry::Checkbox {
                            id: item_id,
                            label,
                            checked,
                            disabled,
                        } => {
                            let r = Rect {
                                x: bounds.x + 6.0,
                                y,
                                width: (bounds.width - 12.0).max(4.0),
                                height: row_h,
                            };
                            let resp = f.interact(item_id, r, !disabled && alpha > 0.5);
                            if resp.hovered {
                                f.commands.push(DrawCommand::RoundedRect {
                                    bounds: r,
                                    radius: 10.0,
                                    color: tokens.rim_light.opacity(0.15 * alpha),
                                });
                            }
                            let fg = if disabled {
                                tokens.text_muted.opacity(0.45 * alpha)
                            } else {
                                tokens.text.opacity(alpha)
                            };
                            let text = if checked {
                                format!("✓  {label}")
                            } else {
                                format!("    {label}")
                            };
                            f.styled_text(
                                r,
                                &text,
                                fg,
                                TextStyle {
                                    size: 15.0,
                                    weight: 500,
                                    align: 0,
                                    padding: 10.0,
                                    ..TextStyle::default()
                                },
                            );
                            f.semantic(resp, Role::MenuItem, label, checked, None, None, None);
                            if resp.clicked {
                                activated = Some(idx);
                            }
                            y += row_h;
                        }
                        GlassMenuEntry::Radio {
                            id: item_id,
                            label,
                            selected,
                            disabled,
                        } => {
                            let r = Rect {
                                x: bounds.x + 6.0,
                                y,
                                width: (bounds.width - 12.0).max(4.0),
                                height: row_h,
                            };
                            let resp = f.interact(item_id, r, !disabled && alpha > 0.5);
                            if resp.hovered {
                                f.commands.push(DrawCommand::RoundedRect {
                                    bounds: r,
                                    radius: 10.0,
                                    color: tokens.rim_light.opacity(0.15 * alpha),
                                });
                            }
                            let fg = if disabled {
                                tokens.text_muted.opacity(0.45 * alpha)
                            } else {
                                tokens.text.opacity(alpha)
                            };
                            let text = if selected {
                                format!("●  {label}")
                            } else {
                                format!("○  {label}")
                            };
                            f.styled_text(
                                r,
                                &text,
                                fg,
                                TextStyle {
                                    size: 15.0,
                                    weight: 500,
                                    align: 0,
                                    padding: 10.0,
                                    ..TextStyle::default()
                                },
                            );
                            f.semantic(resp, Role::MenuItem, label, selected, None, None, None);
                            if resp.clicked {
                                activated = Some(idx);
                            }
                            y += row_h;
                        }
                        GlassMenuEntry::SubTrigger {
                            id: item_id,
                            label,
                            disabled,
                        } => {
                            let r = Rect {
                                x: bounds.x + 6.0,
                                y,
                                width: (bounds.width - 12.0).max(4.0),
                                height: row_h,
                            };
                            let resp = f.interact(item_id, r, !disabled && alpha > 0.5);
                            if resp.hovered {
                                f.commands.push(DrawCommand::RoundedRect {
                                    bounds: r,
                                    radius: 10.0,
                                    color: tokens.rim_light.opacity(0.15 * alpha),
                                });
                            }
                            let fg = if disabled {
                                tokens.text_muted.opacity(0.45 * alpha)
                            } else {
                                tokens.text.opacity(alpha)
                            };
                            let fg = if options.destructive == Some(idx) && !disabled { Color(255, 75, 85, 255).opacity(alpha) } else { fg };
                            let mut label_rect = r;
                            if let Some(mark) = options.leading_marks.get(idx) {
                                mark.paint(f, r.x + 14.0, r.y + (row_h - 16.0) * 0.5, fg);
                                label_rect.x += 30.0;
                                label_rect.width -= 30.0;
                            }
                            f.styled_text(
                                label_rect,
                                label,
                                fg,
                                TextStyle {
                                    size: 15.0,
                                    weight: 500,
                                    align: 0,
                                    padding: 10.0,
                                    ..TextStyle::default()
                                },
                            );
                            f.styled_text(
                                r,
                                "›",
                                tokens.text_muted.opacity(alpha),
                                TextStyle {
                                    size: 15.0,
                                    weight: 600,
                                    align: 2,
                                    padding: 10.0,
                                    ..TextStyle::default()
                                },
                            );
                            f.semantic(resp, Role::MenuItem, label, false, None, None, None);
                            if resp.clicked {
                                activated = Some(idx);
                            }
                            y += row_h;
                        }
                    }
                }
            },
        );
        if close_after {
            state.close();
        }
        activated
    }
}
