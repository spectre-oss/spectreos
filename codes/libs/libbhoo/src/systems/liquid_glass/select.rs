//! `GlassSelect` (Stretch) — select whose option list swells out of its trigger button as one
//! body of liquid glass on a stretching/snapping gooey neck (`GlassPopupOpening::Stretch`).
//! Ported line-by-line from bilalgursen/liquid-glass (`glass-select.tsx`, `glass-popup.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, DrawCommand, Frame, Rect, Role, TextStyle,
    systems::liquid_glass::{
        popup::{GlassPopupOpening, GlassPopupSide, GlassPopupState, GlassStretchPick},
        tokens::{GlassMaterial, GlassTempo},
    },
};

/// One option in `GlassSelect`.
#[derive(Clone, Copy, Debug)]
pub struct GlassSelectOption<'a> {
    pub id: u64,
    pub label: &'a str,
    pub disabled: bool,
}

impl<'a> GlassSelectOption<'a> {
    pub const fn new(id: u64, label: &'a str) -> Self {
        Self {
            id,
            label,
            disabled: false,
        }
    }
}

/// Options for `GlassSelect`.
#[derive(Clone, Copy, Debug)]
pub struct GlassSelectOptions<'a> {
    pub placeholder: &'a str,
    pub side: GlassPopupSide,
    pub tint: Option<Color>,
    pub enabled: bool,
    pub tempo: GlassTempo,
}

impl Default for GlassSelectOptions<'_> {
    fn default() -> Self {
        Self {
            placeholder: "Select…",
            side: GlassPopupSide::Bottom,
            tint: None,
            enabled: true,
            tempo: GlassTempo::Default,
        }
    }
}

impl Frame<'_> {
    /// Stretch: select whose list swells out of its trigger on a gooey stretching neck.
    /// Allocates a `48px`-tall trigger (`h-12`) in the current layout flow.
    /// Returns `true` if `selected` changed this frame.
    pub fn glass_select(
        &mut self,
        id: u64,
        options_list: &[GlassSelectOption<'_>],
        selected: &mut Option<usize>,
        popup: &mut GlassPopupState,
        options: GlassSelectOptions<'_>,
    ) -> bool {
        let anchor = self.allocate(48.0);
        self.glass_select_at(id, anchor, options_list, selected, popup, options)
    }

    /// Stretch: unified `GlassSelect` rendered at explicit `anchor` bounds (`h-12 w-64`),
    /// owning both the clear-glass trigger and the two-material `Stretch` popup surface so
    /// the trigger and panel melt seamlessly as ONE body of glass on open and rewind on close.
    pub fn glass_select_at(
        &mut self,
        id: u64,
        anchor: Rect,
        options_list: &[GlassSelectOption<'_>],
        selected: &mut Option<usize>,
        popup: &mut GlassPopupState,
        options: GlassSelectOptions<'_>,
    ) -> bool {
        let bg = self.ui.theme.background;
        let is_light = (0.2126 * bg.0 as f32 + 0.7152 * bg.1 as f32 + 0.0722 * bg.2 as f32) > 128.0;
        let fg_base = if is_light {
            Color(23, 23, 23, 255)
        } else {
            Color(255, 255, 255, 255)
        };
        let highlight_bg = if is_light {
            Color(0, 0, 0, 20) // bg-black/8
        } else {
            Color(255, 255, 255, 31) // dark:bg-white/12
        };

        let row_h = 40.0; // h-10
        let total_h = 12.0 + options_list.len().max(1) as f32 * row_h; // p-1.5 (6px top + 6px bottom)
        let was_open = popup.open;
        let mut changed = false;

        // Ensure highlighted option starts on selected or first enabled item while open (`@ui-sdk` parity).
        if popup.open && popup.highlighted.is_none() {
            popup.highlighted = selected
                .filter(|&i| options_list.get(i).is_some_and(|o| !o.disabled))
                .or_else(|| options_list.iter().position(|o| !o.disabled));
        }

        // Keyboard navigation while open (ArrowUp / ArrowDown / Enter).
        let mut kb_pick: Option<usize> = None;
        if popup.open {
            if let Some(key) = self.input.key {
                if key.pressed {
                    match key.key {
                        crate::Key::Down => {
                            let n = options_list.len();
                            if n > 0 {
                                let start = popup.highlighted.map_or(0, |i| (i + 1) % n);
                                for step in 0..n {
                                    let idx = (start + step) % n;
                                    if !options_list[idx].disabled {
                                        popup.highlighted = Some(idx);
                                        break;
                                    }
                                }
                                self.key_consumed = true;
                            }
                        }
                        crate::Key::Up => {
                            let n = options_list.len();
                            if n > 0 {
                                let start = popup.highlighted.map_or(n - 1, |i| (i + n - 1) % n);
                                for step in 0..n {
                                    let idx = (start + n - step) % n;
                                    if !options_list[idx].disabled {
                                        popup.highlighted = Some(idx);
                                        break;
                                    }
                                }
                                self.key_consumed = true;
                            }
                        }
                        crate::Key::Enter => {
                            if let Some(idx) = popup.highlighted {
                                if options_list.get(idx).is_some_and(|o| !o.disabled) {
                                    kb_pick = Some(idx);
                                    self.key_consumed = true;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if let Some(idx) = kb_pick {
            *selected = Some(idx);
            popup.open = false;
            popup.highlighted = None;
            changed = true;
        }

        // Determine whether pointer is currently over an enabled option row so `pointerdown`
        // fires `GLOW.select + LIGHT` on frame 0 and `pointerup` commits selection + starts rewind
        // on frame 0 (matching Base UI's synchronous `pointerup` commit before rAF).
        let panel_w = anchor.width.max(160.0);
        let panel_x = anchor.x + (anchor.width - panel_w) * 0.5;
        let panel_y = if matches!(options.side, GlassPopupSide::Top) {
            anchor.y - total_h - 12.0
        } else {
            anchor.y + anchor.height + 12.0
        };
        let ptr_enabled_idx = self.input.pointer.and_then(|p| {
            let mut y = panel_y + 6.0;
            for (idx, opt) in options_list.iter().enumerate() {
                let r = Rect { x: panel_x + 6.0, y, width: (panel_w - 12.0).max(4.0), height: row_h };
                if r.contains(p) {
                    return (!opt.disabled).then_some(idx);
                }
                y += row_h;
            }
            None
        });
        let panel_pick_enabled = ptr_enabled_idx.is_some();
        if popup.open && self.input.released {
            if let Some(idx) = ptr_enabled_idx {
                *selected = Some(idx);
                popup.open = false;
                popup.highlighted = None;
                changed = true;
            }
        }
        let trigger_text = selected
            .and_then(|i| options_list.get(i))
            .map_or(options.placeholder, |o| o.label);
        let mut next_highlight = popup.highlighted;

        self.glass_popup_stretch(
            id,
            anchor,
            [panel_w, total_h],
            options_list.len(),
            popup,
            options.side,
            options.tint,
            options.enabled,
            panel_pick_enabled,
            options.tempo,
            trigger_text,
            |f, trig_bounds, _sway| {
                let text_col = if options.enabled {
                    fg_base
                } else {
                    fg_base.opacity(0.4)
                };
                // `border pl-5 pr-4 text-[15px] font-medium` (glass-select.tsx line 53: 20px + 1px border = 21px)
                f.styled_text(
                    trig_bounds,
                    trigger_text,
                    text_col,
                    TextStyle {
                        size: 15.0,
                        weight: 500,
                        align: 0,
                        padding: 21.0,
                        ..TextStyle::default()
                    },
                );
                // Lucide chevron: `size-4 shrink-0 opacity-60`, `pr-4` -> center at right - 24px, path `m6 9 6 6 6-6`
                let arrow_x = trig_bounds.x + trig_bounds.width - 24.0;
                let arrow_y = trig_bounds.y + trig_bounds.height * 0.5;
                let chev_col = text_col.opacity(0.60);
                f.paint_line([arrow_x - 4.0, arrow_y - 2.0], [arrow_x, arrow_y + 2.0], 1.5, chev_col);
                f.paint_line([arrow_x, arrow_y + 2.0], [arrow_x + 4.0, arrow_y - 2.0], 1.5, chev_col);
            },
            |f, list| {
                let mut pick_event: Option<GlassStretchPick> = None;
                let mut y = list.bounds.y + 6.0 + list.ride_y; // p-1.5 = 6px
                for (idx, opt) in options_list.iter().enumerate() {
                    let (item_alpha, y_slide) = list.item_arrival(idx);
                    let r = Rect {
                        x: list.bounds.x + 6.0,
                        y: y + y_slide,
                        width: (list.bounds.width - 12.0).max(4.0),
                        height: row_h,
                    };
                    let is_sel = *selected == Some(idx);
                    let list_interactive = !opt.disabled && !changed && list.out > 0.5 && item_alpha > 0.2;
                    let resp = f.interact(opt.id, r, list_interactive);
                    if resp.hovered && list_interactive {
                        next_highlight = Some(idx);
                    }
                    let is_hi = !changed && next_highlight == Some(idx) && !opt.disabled;
                    // Exact upstream `glass-select.tsx` line 76:
                    // `data-[highlighted]:bg-black/8 dark:data-[highlighted]:bg-white/12`, `rounded-2xl` (16px).
                    // Selected item uses `font-semibold` ONLY (no blue background, no checkmark).
                    if is_hi && item_alpha > 0.01 {
                        f.commands.push(DrawCommand::RoundedRect {
                            bounds: r,
                            radius: 16.0,
                            color: highlight_bg.opacity(item_alpha),
                        });
                    }
                    let fg = if opt.disabled {
                        fg_base.opacity(0.4 * item_alpha)
                    } else {
                        fg_base.opacity(item_alpha)
                    };
                    if item_alpha > 0.01 {
                        f.styled_text(
                            r,
                            opt.label,
                            fg,
                            TextStyle {
                                size: 15.0,
                                weight: if is_sel { 600 } else { 500 },
                                align: 0,
                                padding: 14.0, // px-3.5 = 14px
                                ..TextStyle::default()
                            },
                        );
                    }
                    f.semantic(resp, Role::MenuItem, opt.label, is_sel, None, None, None);
                    let pt = f.input.pointer.unwrap_or([r.x + r.width * 0.5, r.y + r.height * 0.5]);
                    if resp.pressed && f.input.pressed {
                        pick_event = Some(GlassStretchPick::Pressed(pt));
                    }
                    if resp.clicked {
                        *selected = Some(idx);
                        changed = true;
                        pick_event = Some(GlassStretchPick::Clicked(pt));
                    }
                    y += row_h;
                }
                pick_event
            },
        );
        if !was_open && popup.open {
            popup.highlighted = selected
                .filter(|&i| options_list.get(i).is_some_and(|o| !o.disabled))
                .or_else(|| options_list.iter().position(|o| !o.disabled));
        } else if popup.open {
            popup.highlighted = next_highlight;
        } else {
            popup.highlighted = None;
        }
        changed
    }

    /// Legacy anchor-only `GlassSelect` option list (preserved for backwards compatibility).
    pub fn glass_select_for_anchor(
        &mut self,
        id: u64,
        anchor: Rect,
        options_list: &[GlassSelectOption<'_>],
        selected: &mut Option<usize>,
        popup: &mut GlassPopupState,
        options: GlassSelectOptions<'_>,
    ) -> bool {
        let bg = self.ui.theme.background;
        let is_light = (0.2126 * bg.0 as f32 + 0.7152 * bg.1 as f32 + 0.0722 * bg.2 as f32) > 128.0;
        let fg_base = if is_light {
            Color(23, 23, 23, 255)
        } else {
            Color(255, 255, 255, 255)
        };
        let highlight_bg = if is_light {
            Color(0, 0, 0, 20)
        } else {
            Color(255, 255, 255, 31)
        };
        let row_h = 40.0;
        let total_h = 12.0 + options_list.len().max(1) as f32 * row_h;
        let mut changed = false;
        let mut close_after = false;

        self.glass_popup_surface(
            id,
            anchor,
            [anchor.width.max(160.0), total_h],
            popup,
            GlassPopupOpening::Stretch,
            options.side,
            GlassMaterial::Frosted,
            options.tint,
            options.tempo,
            |f, bounds, alpha| {
                let mut y = bounds.y + 6.0;
                for (idx, opt) in options_list.iter().enumerate() {
                    let r = Rect {
                        x: bounds.x + 6.0,
                        y,
                        width: (bounds.width - 12.0).max(4.0),
                        height: row_h,
                    };
                    let is_sel = *selected == Some(idx);
                    let resp = f.interact(opt.id, r, !opt.disabled && alpha > 0.5);
                    if resp.hovered && !opt.disabled {
                        f.commands.push(DrawCommand::RoundedRect {
                            bounds: r,
                            radius: 16.0,
                            color: highlight_bg.opacity(alpha),
                        });
                    }
                    let fg = if opt.disabled {
                        fg_base.opacity(0.4 * alpha)
                    } else {
                        fg_base.opacity(alpha)
                    };
                    f.styled_text(
                        r,
                        opt.label,
                        fg,
                        TextStyle {
                            size: 15.0,
                            weight: if is_sel { 600 } else { 500 },
                            align: 0,
                            padding: 14.0,
                            ..TextStyle::default()
                        },
                    );
                    f.semantic(resp, Role::MenuItem, opt.label, is_sel, None, None, None);
                    if resp.clicked {
                        *selected = Some(idx);
                        changed = true;
                        close_after = true;
                    }
                    y += row_h;
                }
            },
        );
        if close_after {
            popup.close();
        }
        changed
    }
}
