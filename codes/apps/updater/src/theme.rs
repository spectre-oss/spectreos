//! Material You / Android 13 SpectreOS color palette and text style helpers.

use bhoo::{Color, TextStyle};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub background: Color,
    pub surface: Color,
    pub surface_high: Color,
    pub on_surface: Color,
    pub on_surface_variant: Color,
    pub primary: Color,
    pub on_primary: Color,
    pub primary_container: Color,
    pub on_primary_container: Color,
    pub outline: Color,
    pub divider: Color,
    pub success: Color,
    pub success_container: Color,
    pub warning: Color,
    pub warning_container: Color,
    pub error: Color,
    pub error_container: Color,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            dark: true,
            background: Color(18, 20, 25, 255),
            surface: Color(28, 31, 39, 255),
            surface_high: Color(38, 43, 55, 255),
            on_surface: Color(235, 238, 246, 255),
            on_surface_variant: Color(156, 165, 184, 255),
            primary: Color(158, 190, 255, 255),
            on_primary: Color(16, 30, 58, 255),
            primary_container: Color(38, 56, 94, 255),
            on_primary_container: Color(220, 232, 255, 255),
            outline: Color(70, 78, 96, 255),
            divider: Color(46, 51, 64, 255),
            success: Color(122, 214, 154, 255),
            success_container: Color(28, 56, 40, 255),
            warning: Color(248, 198, 108, 255),
            warning_container: Color(64, 48, 20, 255),
            error: Color(242, 138, 134, 255),
            error_container: Color(74, 30, 32, 255),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            background: Color(246, 247, 251, 255),
            surface: Color(255, 255, 255, 255),
            surface_high: Color(234, 238, 247, 255),
            on_surface: Color(24, 28, 38, 255),
            on_surface_variant: Color(88, 98, 118, 255),
            primary: Color(40, 82, 160, 255),
            on_primary: Color(255, 255, 255, 255),
            primary_container: Color(216, 229, 254, 255),
            on_primary_container: Color(20, 46, 96, 255),
            outline: Color(196, 206, 224, 255),
            divider: Color(224, 230, 240, 255),
            success: Color(28, 128, 66, 255),
            success_container: Color(216, 245, 226, 255),
            warning: Color(164, 104, 12, 255),
            warning_container: Color(254, 240, 204, 255),
            error: Color(184, 42, 42, 255),
            error_container: Color(253, 224, 224, 255),
        }
    }

    pub fn for_dark(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }
}

pub fn text_style(size: f32, weight: u16, align: u8) -> TextStyle {
    TextStyle {
        size,
        weight,
        align,
        padding: 0.0,
        ..TextStyle::default()
    }
}

pub fn mono_style(size: f32, weight: u16, align: u8) -> TextStyle {
    TextStyle {
        size,
        weight,
        align,
        padding: 0.0,
        family: bhoo::FontFamily::Monospace,
        ..TextStyle::default()
    }
}

pub fn emphasized_decelerate(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0);
    1.0 - (1.0 - u).powi(3)
}
