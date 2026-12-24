//! `GlassButton` (Press) — clear or tinted glass button that swells under the pointer.
//! Ported from bilalgursen/liquid-glass (`glass-button.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, Frame, Rect, Response, Role, TextStyle,
    systems::liquid_glass::{
        icons::GlassIcon,
        layer::{GlassLayerState, GlassSurface},
        tokens::{GlassMaterial, GlassTempo},
    },
};

/// Size presets for `GlassButton`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassButtonSize {
    Sm,
    #[default]
    Md,
    Lg,
    Xl,
}

impl GlassButtonSize {
    pub fn height(self) -> f32 {
        match self {
            Self::Sm => 32.0,
            Self::Md => 40.0,
            Self::Lg => 48.0,
            Self::Xl => 64.0,
        }
    }
    pub fn font_size(self) -> f32 {
        match self {
            Self::Sm => 13.0,
            Self::Md => 14.0,
            Self::Lg => 15.0,
            Self::Xl => 18.0,
        }
    }
    pub fn radius(self) -> f32 {
        self.height() * 0.5
    }
}

/// Configuration for `GlassButton`.
#[derive(Clone, Copy, Debug)]
pub struct GlassButtonOptions {
    pub material: GlassMaterial,
    pub size: GlassButtonSize,
    pub tint: Option<Color>,
    pub radius: Option<f32>,
    pub pull: bool,
    pub enabled: bool,
    pub tempo: GlassTempo,
}

impl Default for GlassButtonOptions {
    fn default() -> Self {
        Self {
            material: GlassMaterial::Clear,
            size: GlassButtonSize::Md,
            tint: None,
            radius: None,
            pull: true,
            enabled: true,
            tempo: GlassTempo::Default,
        }
    }
}

impl Frame<'_> {
    /// Press: exact `GlassButton` backed by [`GlassLayerState`] (`SPRINGS`, `PULL`, `GLOW`/`GLOW_SMALL`,
    /// `LIGHT`, zero hover glow, optional leading `GlassIcon`, and configurable `clear_frost`).
    #[allow(clippy::too_many_arguments)]
    pub fn glass_button_layer_at(
        &mut self,
        id: u64,
        bounds: Rect,
        label: &str,
        icon: Option<GlassIcon>,
        clear_frost: f32,
        state: &mut GlassLayerState,
        options: GlassButtonOptions,
    ) -> Response {
        let response = self.interact(id, bounds, options.enabled);
        let tokens = self.glass_tokens();
        let layer = self.step_glass_layer(bounds, state, response.hovered, options.pull, options.enabled);
        let radius = options.radius.unwrap_or_else(|| layer.bounds.height * 0.5);
        self.paint_glass_layer(layer, options.material, options.tint, clear_frost, radius, options.enabled);

        let fg = match options.material {
            GlassMaterial::Tinted => Color(255, 255, 255, 255),
            _ => tokens.text,
        };
        let fg = if response.enabled { fg } else { fg.opacity(0.4) };
        let cx = bounds.x + bounds.width * 0.5;
        let cy = bounds.y + bounds.height * 0.5;
        let needs_xform = (layer.content_scale[0] - 1.0).abs() > 1e-4
            || (layer.content_scale[1] - 1.0).abs() > 1e-4
            || layer.translate[0].abs() > 1e-3
            || layer.translate[1].abs() > 1e-3;
        if needs_xform {
            self.push_transform([cx, cy], layer.translate, layer.content_scale, 0.0);
        }
        let font_sz = options.size.font_size();
        let icon_sz = match options.size {
            GlassButtonSize::Sm => 14.0,
            GlassButtonSize::Md => 16.0,
            GlassButtonSize::Lg => 18.0,
            GlassButtonSize::Xl => 20.0,
        };
        let gap = if matches!(options.size, GlassButtonSize::Xl) { 10.0 } else { 8.0 };
        if let Some(ic) = icon {
            let text_w = self.ui.text_metrics.width(
                label,
                TextStyle { size: font_sz, weight: 600, ..TextStyle::default() },
            );
            let total = icon_sz + gap + text_w;
            let start_x = cx - total * 0.5;
            ic.paint(
                self,
                Rect { x: start_x, y: cy - icon_sz * 0.5, width: icon_sz, height: icon_sz },
                fg,
            );
            self.styled_text(
                Rect { x: start_x + icon_sz + gap, y: bounds.y, width: text_w + 12.0, height: bounds.height },
                label,
                fg,
                TextStyle { size: font_sz, weight: 600, align: 0, padding: 0.0, ..TextStyle::default() },
            );
        } else {
            self.styled_text(
                bounds,
                label,
                fg,
                TextStyle { size: font_sz, weight: 600, align: 1, padding: 16.0, ..TextStyle::default() },
            );
        }
        if needs_xform {
            self.pop_transform();
        }
        self.focus_ring(response);
        self.semantic(response, Role::Button, label, false, None, None, None);
        response
    }

    /// Press: clear glass button that swells with asymmetric liquid wobble under the pointer.
    pub fn glass_button(&mut self, id: u64, label: impl AsRef<str>) -> Response {
        self.glass_button_with(id, label, GlassButtonOptions::default())
    }

    pub fn glass_button_with(
        &mut self,
        id: u64,
        label: impl AsRef<str>,
        options: GlassButtonOptions,
    ) -> Response {
        let bounds = self.allocate(options.size.height());
        self.glass_button_at(id, bounds, label.as_ref(), options)
    }

    pub fn glass_button_at(
        &mut self,
        id: u64,
        bounds: Rect,
        label: &str,
        options: GlassButtonOptions,
    ) -> Response {
        let response = self.interact(id, bounds, options.enabled);
        let tokens = self.glass_tokens();
        let wobble = self.sample_glass_wobble(
            id,
            bounds,
            response.hovered,
            response.pressed,
            options.pull,
            options.tempo,
        );
        let radius = options.radius.unwrap_or_else(|| wobble.bounds.height * 0.5);
        let glow_amount = (0.35 * wobble.hover_x.max(0.0) + 0.65 * wobble.press.max(0.0)).clamp(0.0, 1.0);
        let pointer_glow = if response.hovered || response.pressed {
            self.input
                .pointer
                .or(Some([wobble.bounds.x + wobble.bounds.width * 0.5, wobble.bounds.y + wobble.bounds.height * 0.5]))
        } else {
            None
        };
        self.paint_glass_surface(
            wobble.bounds,
            GlassSurface {
                material: options.material,
                tint: options.tint,
                radius,
                frost: match options.material {
                    GlassMaterial::Clear => 0.16,
                    GlassMaterial::Tinted => 0.10,
                    GlassMaterial::Frosted => 0.72,
                },
                strength: 1.0,
                elevation: 0.9 + 0.4 * wobble.hover_y.max(0.0) + 0.5 * wobble.press.max(0.0),
                pointer_glow,
                glow_amount,
                enabled: response.enabled,
            },
        );
        let fg = match options.material {
            GlassMaterial::Tinted => Color(255, 255, 255, 255),
            _ => tokens.text,
        };
        let fg = if response.enabled { fg } else { fg.opacity(0.42) };
        self.styled_text(
            wobble.bounds,
            label,
            fg,
            TextStyle {
                size: options.size.font_size(),
                weight: 500,
                align: 1,
                padding: 16.0,
                ..TextStyle::default()
            },
        );
        self.focus_ring(response);
        self.semantic(response, Role::Button, label, false, None, None, None);
        response
    }
}
