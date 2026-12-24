//! `GlassDropdownMenu` (Open) — action menu that swells out of its trigger button as one body of glass.
//! Ported from bilalgursen/liquid-glass (`glass-dropdown-menu.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, DrawCommand, Frame, Rect, Role, TextStyle,
    systems::liquid_glass::{
        button::GlassButtonOptions,
        popup::{GlassPopupOpening, GlassPopupSide, GlassPopupState},
        tokens::{GlassMaterial, GlassTempo},
    },
};

/// Item inside a `GlassDropdownMenu`.
#[derive(Clone, Copy, Debug)]
pub enum GlassDropdownItem<'a> {
    Action {
        id: u64,
        label: &'a str,
        destructive: bool,
        disabled: bool,
    },
    Separator,
}

/// Options for `GlassDropdownMenu`.
#[derive(Clone, Copy, Debug)]
pub struct GlassDropdownMenuOptions {
    pub opening: GlassPopupOpening,
    pub side: GlassPopupSide,
    pub material: GlassMaterial,
    pub tint: Option<Color>,
    pub menu_width: f32,
    pub tempo: GlassTempo,
}

impl Default for GlassDropdownMenuOptions {
    fn default() -> Self {
        Self {
            opening: GlassPopupOpening::Morph,
            side: GlassPopupSide::Bottom,
            material: GlassMaterial::Frosted,
            tint: None,
            menu_width: 210.0,
            tempo: GlassTempo::Default,
        }
    }
}

impl Frame<'_> {
    /// Open: dropdown menu swelling out of its trigger button as one connected glass body.
    /// Returns the index of any clicked action item.
    pub fn glass_dropdown_menu(
        &mut self,
        id: u64,
        trigger_label: &str,
        items: &[GlassDropdownItem<'_>],
        state: &mut GlassPopupState,
        options: GlassDropdownMenuOptions,
    ) -> Option<usize> {
        let trigger_resp = self.glass_button_with(
            id,
            trigger_label,
            GlassButtonOptions {
                material: GlassMaterial::Clear,
                tint: options.tint,
                tempo: options.tempo,
                ..GlassButtonOptions::default()
            },
        );
        if trigger_resp.clicked {
            state.toggle();
        }
        self.glass_dropdown_menu_for_anchor(
            id.wrapping_add(10_000),
            trigger_resp.bounds,
            items,
            state,
            options,
        )
    }

    /// Open a dropdown menu anchored to any trigger rect (e.g. a `GlassButtonGroup`).
    pub fn glass_dropdown_menu_for_anchor(
        &mut self,
        id: u64,
        anchor: Rect,
        items: &[GlassDropdownItem<'_>],
        state: &mut GlassPopupState,
        options: GlassDropdownMenuOptions,
    ) -> Option<usize> {
        let tokens = self.glass_tokens();
        let row_h = 34.0;
        let sep_h = 9.0;
        let total_h: f32 = 12.0
            + items
                .iter()
                .map(|i| match i {
                    GlassDropdownItem::Action { .. } => row_h,
                    GlassDropdownItem::Separator => sep_h,
                })
                .sum::<f32>();
        let width = options.menu_width.max(anchor.width);
        let mut activated = None;
        let mut close_after = false;

        self.glass_popup_surface(
            id,
            anchor,
            [width, total_h],
            state,
            options.opening,
            options.side,
            options.material,
            options.tint,
            options.tempo,
            |f, bounds, alpha| {
                let mut y = bounds.y + 6.0;
                for (idx, item) in items.iter().enumerate() {
                    match *item {
                        GlassDropdownItem::Separator => {
                            f.commands.push(DrawCommand::Line {
                                from: [bounds.x + 12.0, y + sep_h * 0.5],
                                to: [bounds.x + bounds.width - 12.0, y + sep_h * 0.5],
                                width: 1.0,
                                color: tokens.rim_light.opacity(0.24 * alpha),
                            });
                            y += sep_h;
                        }
                        GlassDropdownItem::Action {
                            id: item_id,
                            label,
                            destructive,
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
                                    color: if destructive {
                                        tokens.danger.opacity(0.16 * alpha)
                                    } else {
                                        tokens.rim_light.opacity(0.15 * alpha)
                                    },
                                });
                            }
                            let fg = if disabled {
                                tokens.text_muted.opacity(0.45 * alpha)
                            } else if destructive {
                                tokens.danger.opacity(alpha)
                            } else {
                                tokens.text.opacity(alpha)
                            };
                            f.styled_text(
                                r,
                                label,
                                fg,
                                TextStyle {
                                    size: 13.5,
                                    weight: 500,
                                    align: 0,
                                    padding: 10.0,
                                    ..TextStyle::default()
                                },
                            );
                            f.semantic(resp, Role::MenuItem, label, false, None, None, None);
                            if resp.clicked {
                                activated = Some(idx);
                                close_after = true;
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
