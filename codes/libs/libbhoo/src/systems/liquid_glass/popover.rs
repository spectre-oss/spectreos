//! `GlassPopover` (Unfold) — small glass surface its button unfolds into right where the button is.
//! Ported from bilalgursen/liquid-glass (`glass-popover.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, Frame, Rect, TextStyle,
    systems::liquid_glass::{
        button::GlassButtonOptions,
        popup::{GlassPopupOpening, GlassPopupSide, GlassPopupState},
        tokens::{GlassMaterial, GlassTempo},
    },
};

/// Options for `GlassPopover`.
#[derive(Clone, Copy, Debug)]
pub struct GlassPopoverOptions<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub size: [f32; 2],
    pub material: GlassMaterial,
    pub tint: Option<Color>,
    pub tempo: GlassTempo,
}

impl Default for GlassPopoverOptions<'_> {
    fn default() -> Self {
        Self {
            title: "",
            description: "",
            size: [260.0, 150.0],
            material: GlassMaterial::Frosted,
            tint: None,
            tempo: GlassTempo::Default,
        }
    }
}

impl Frame<'_> {
    /// Unfold: button that unfolds (`Morph`) into a compact glass popover surface in place.
    pub fn glass_popover(
        &mut self,
        id: u64,
        trigger_label: &str,
        state: &mut GlassPopupState,
        options: GlassPopoverOptions<'_>,
        body: impl FnOnce(&mut Self, Rect),
    ) -> bool {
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
        self.glass_popover_for_anchor(id.wrapping_add(11_000), trigger.bounds, state, options, body)
    }

    /// Unfold a `GlassPopover` centered over an explicit `anchor` rect (avoids parent `within` clipping).
    pub fn glass_popover_for_anchor(
        &mut self,
        id: u64,
        anchor: Rect,
        state: &mut GlassPopupState,
        options: GlassPopoverOptions<'_>,
        body: impl FnOnce(&mut Self, Rect),
    ) -> bool {
        let tokens = self.glass_tokens();
        let popup = self.glass_popup_surface(
            id,
            anchor,
            options.size,
            state,
            GlassPopupOpening::Morph,
            GlassPopupSide::Bottom,
            options.material,
            options.tint,
            options.tempo,
            |f, bounds, alpha| {
                let inner = bounds.inset(16.0);
                let mut y = inner.y;
                if !options.title.is_empty() {
                    let tr = Rect {
                        x: inner.x,
                        y,
                        width: inner.width,
                        height: 22.0,
                    };
                    f.styled_text(
                        tr,
                        options.title,
                        tokens.text.opacity(alpha),
                        TextStyle {
                            size: 15.5,
                            weight: 600,
                            align: 0,
                            ..TextStyle::default()
                        },
                    );
                    y += 26.0;
                }
                if !options.description.is_empty() {
                    let mut desc_lines: [&str; 2] = [options.description, ""];
                    let mut n_lines = 1usize;
                    if options.description.len() > 34 {
                        if let Some(split) = options.description[..34.min(options.description.len())].rfind(' ') {
                            desc_lines[0] = &options.description[..split];
                            desc_lines[1] = options.description[split + 1..].trim_start();
                            n_lines = 2;
                        }
                    }
                    for line in &desc_lines[..n_lines] {
                        let dr = Rect {
                            x: inner.x,
                            y,
                            width: inner.width,
                            height: 18.0,
                        };
                        f.styled_text(
                            dr,
                            line,
                            tokens.text_muted.opacity(alpha),
                            TextStyle {
                                size: 13.0,
                                weight: 400,
                                align: 0,
                                ..TextStyle::default()
                            },
                        );
                        y += 19.0;
                    }
                    y += 10.0;
                }
                let body_rect = Rect {
                    x: inner.x,
                    y,
                    width: inner.width,
                    height: (inner.y + inner.height - y).max(0.0),
                };
                if body_rect.height > 4.0 {
                    body(f, body_rect);
                }
            },
        );
        popup.visible
    }
}
