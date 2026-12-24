//! `GlassDialog` (Rise) — frosted glass modal pane rising over a dimmed scrim.
//! Ported from bilalgursen/liquid-glass (`glass-dialog.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, DrawCommand, Frame, Key, Rect, Spring, TextStyle,
    systems::liquid_glass::{
        layer::GlassSurface,
        tokens::{GlassMaterial, GlassTempo},
    },
    timing::{Easing, TweenSpec},
};

/// Presentation mode of `GlassDialog`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassDialogKind {
    #[default]
    Standard,
    /// Alert dialog that requires an explicit answer (blocks backdrop/Escape dismissal).
    Alert,
    /// Renders inline inside the provided viewport frame.
    Inline,
}

/// Caller-owned state for `GlassDialog`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GlassDialogState {
    pub open: bool,
}

impl GlassDialogState {
    pub fn show(&mut self) {
        self.open = true;
    }
    pub fn close(&mut self) {
        self.open = false;
    }
}

/// Options for `GlassDialog`.
#[derive(Clone, Copy, Debug)]
pub struct GlassDialogOptions<'a> {
    pub kind: GlassDialogKind,
    pub title: &'a str,
    pub description: &'a str,
    pub size: [f32; 2],
    pub tint: Option<Color>,
    pub tempo: GlassTempo,
}

impl Default for GlassDialogOptions<'_> {
    fn default() -> Self {
        Self {
            kind: GlassDialogKind::Standard,
            title: "",
            description: "",
            size: [360.0, 220.0],
            tint: None,
            tempo: GlassTempo::Default,
        }
    }
}

impl Frame<'_> {
    /// Rise: frosted glass dialog rising over a dimmed scrim inside `viewport`.
    /// Verbatim `glass-dialog.tsx`: opens from `scale 0.92` on `Spring(omega=16, zeta=0.6)` with `0.20s`
    /// ease-out opacity; closes to `scale 0.97` + `0` opacity in `0.15s cubic-bezier(0.23,1,0.32,1)`.
    /// Returns `true` while visible (open or animating out).
    pub fn glass_dialog(
        &mut self,
        id: u64,
        viewport: Rect,
        state: &mut GlassDialogState,
        options: GlassDialogOptions<'_>,
        body: impl FnOnce(&mut Self, Rect),
    ) -> bool {
        let open_f = if state.open { 1.0_f32 } else { 0.0_f32 };
        let open_ease = TweenSpec::new(0.20 * options.tempo.duration_scale(), Easing::Cubic([0.0, 0.0, 0.58, 1.0]));
        let close_ease = TweenSpec::new(0.15 * options.tempo.duration_scale(), Easing::Cubic([0.23, 1.0, 0.32, 1.0]));
        let alpha = self
            .animate_tween(id, 231, open_f, open_f, open_ease, close_ease)
            .clamp(0.0, 1.0);
        // Scale: on open, spring 0.92 -> 1.0 (omega=16, zeta=0.6, slight overshoot);
        // on close, fast 0.15s sink 1.0 -> 0.97 matching `data-[ending-style]:scale-[0.97]`.
        let open_spring = options.tempo.spring(Spring::from_omega_zeta(16.0, 0.6));
        let open_p = self.animate_spring(id, 230, open_f, open_f, open_spring).value;
        let scale = if state.open {
            0.92 + 0.08 * open_p
        } else {
            0.97 + 0.03 * alpha
        };
        if !state.open && alpha <= 0.005 {
            return false;
        }

        let tokens = self.glass_tokens();
        let w = options.size[0].min((viewport.width - 32.0).max(120.0));
        let h = options.size[1].min((viewport.height - 32.0).max(100.0));
        let cx = viewport.x + viewport.width * 0.5;
        let cy = viewport.y + viewport.height * 0.5;
        let pane = Rect {
            x: cx - w * 0.5,
            y: cy - h * 0.5,
            width: w,
            height: h,
        };

        // Backdrop scrim (`DIM = 0.3` in glass-dialog.tsx).
        self.commands.push(DrawCommand::RoundedRect {
            bounds: viewport,
            radius: if options.kind == GlassDialogKind::Inline { 16.0 } else { 0.0 },
            color: Color(0, 0, 0, (76.5 * alpha).round() as u8),
        });

        // Dismissal (blocked for Alert dialogs).
        if state.open && options.kind != GlassDialogKind::Alert {
            if let Some(key) = self.input.key {
                if key.pressed && key.key == Key::Escape {
                    state.open = false;
                    self.key_consumed = true;
                }
            }
            if state.open && self.input.released {
                if let Some(ptr) = self.input.pointer {
                    if viewport.contains(ptr) && !pane.contains(ptr) {
                        state.open = false;
                    }
                }
            }
        }

        let bg = self.ui.theme.background;
        let is_light = (0.2126 * bg.0 as f32 + 0.7152 * bg.1 as f32 + 0.0722 * bg.2 as f32) > 128.0;
        let dialog_tint = options.tint.unwrap_or(if is_light {
            Color(255, 255, 255, 255)
        } else {
            Color(0, 0, 0, 255)
        });

        // Whole dialog (glass pane + title + description + body) fades and scales about its center!
        self.push_layer(pane.inset(-24.0), alpha);
        self.push_transform([cx, cy], [0.0, 0.0], [scale, scale], 0.0);

        let mut lens = self.build_glass_lens(
            pane,
            GlassSurface {
                material: GlassMaterial::Clear,
                tint: Some(dialog_tint),
                radius: 38.0, // rounded-[38px] concentric with 24px capsules + 14px inset
                frost: 0.60,
                strength: 0.0,
                elevation: 1.0,
                pointer_glow: None,
                glow_amount: 0.0,
                enabled: true,
            },
        );
        lens.fresnel = 0.0;
        lens.rim = 0.0;
        lens.caustic = 0.0;
        lens.inner = 0.0;
        lens.reflection = 0.0;
        lens.shadow = 0.0;
        lens.dispersion = 0.0;
        lens.frost_blur = 10.25;
        lens.frost_mix = 0.89;
        lens.frost_edge = 1.15;
        lens.saturation = 1.5;
        lens.bend_curve = 12.0;
        lens.bend_depth = 0.7;
        lens.border = if is_light { Color(0, 0, 0, 255) } else { Color(255, 255, 255, 255) };
        lens.border_width = 0.3;
        lens.border_alpha = if is_light { 0.08 } else { 0.79 };
        self.paint_glass_lens(lens);

        // Exact PANE_LAYOUT: px-[22px] pt-[23px] pb-3.5 (14px).
        let inner = Rect {
            x: pane.x + 22.0,
            y: pane.y + 23.0,
            width: (pane.width - 44.0).max(0.0),
            height: (pane.height - 37.0).max(0.0),
        };
        let mut y = inner.y;
        if !options.title.is_empty() {
            let tr = Rect {
                x: inner.x,
                y,
                width: inner.width,
                height: 24.0,
            };
            f_text(self, tr, options.title, tokens.text, 17.0, 600);
            y += 28.0;
        }
        if !options.description.is_empty() {
            let dr = Rect {
                x: inner.x,
                y,
                width: inner.width,
                height: 20.0,
            };
            f_text(self, dr, options.description, tokens.text_muted, 14.0, 400);
            y += 32.0;
        }
        let body_rect = Rect {
            x: inner.x,
            y,
            width: inner.width,
            height: (inner.y + inner.height - y).max(0.0),
        };
        if body_rect.height > 4.0 && alpha > 0.02 {
            // Use `within_unclipped` so `-mx-2` concentric footer/input capsules (14px from pane edge)
            // are never clipped by the 22px text padding rect!
            self.within_unclipped(body_rect, |f| body(f, body_rect));
        }

        self.pop_transform();
        self.pop_layer();
        true
    }
}

fn f_text(f: &mut Frame<'_>, rect: Rect, text: &str, color: Color, size: f32, weight: u16) {
    f.styled_text(
        rect,
        text,
        color,
        TextStyle {
            size,
            weight,
            align: 0,
            ..TextStyle::default()
        },
    );
}
