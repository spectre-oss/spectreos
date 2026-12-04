//! Curated On-device wallpapers, Solid colors, and Live Wallpaper catalog.
//!
//! Indices `0..8` match Wisp's built-in preset indices (`0..=7`) verbatim so preset IDs
//! synchronize seamlessly between `spectre-wallpaper` and `wisp`. Indices `8..12` add four
//! expressive Android 13 organic/geometric designs, and `12..20` extend the Solid colors
//! collection to a full 12-item 3×4 Material You grid.

use crate::model::{CategoryId, LivePresetKind, LiveWallpaperEntry};
use bhoo::monet::WallpaperColors;
use bhoo::{Color, Frame, Rect};

/// Metadata for a curated built-in static or procedural wallpaper.
#[derive(Clone, Copy, Debug)]
pub struct WallpaperItem {
    pub index: usize,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub author: &'static str,
    pub collection: &'static str,
    pub category: CategoryId,
    pub seeds: [Color; 4],
    pub supports_dark_text: bool,
    pub supports_dark_theme: bool,
}

/// 12 curated On-device wallpapers (indices `0..8` match Wisp presets verbatim,
/// indices `8..12` add expressive Android 13 designs).
pub const ON_DEVICE_WALLPAPERS: [WallpaperItem; 12] = [
    WallpaperItem {
        index: 0,
        title: "Obsidian Sand",
        subtitle: "Layered slate & warm desert dunes",
        author: "SpectreOS Studio",
        collection: "On-device wallpapers",
        category: CategoryId::OnDevice,
        seeds: [
            Color(0x5F, 0x67, 0x76, 255),
            Color(0xC7, 0xB7, 0xA6, 255),
            Color(0x4A, 0x67, 0x9C, 255),
            Color(0x8D, 0x73, 0x5B, 255),
        ],
        supports_dark_text: false,
        supports_dark_theme: true,
    },
    WallpaperItem {
        index: 1,
        title: "Forest Mist",
        subtitle: "Deep pine folds with soft sage light",
        author: "SpectreOS Studio",
        collection: "On-device wallpapers",
        category: CategoryId::OnDevice,
        seeds: [
            Color(0x45, 0x6D, 0x58, 255),
            Color(0x7B, 0xA0, 0x78, 255),
            Color(0x2D, 0x5C, 0x6B, 255),
            Color(0xA6, 0x9A, 0x64, 255),
        ],
        supports_dark_text: false,
        supports_dark_theme: true,
    },
    WallpaperItem {
        index: 2,
        title: "Twilight Plum",
        subtitle: "Velvet iris curves & dusk lilac horizon",
        author: "SpectreOS Studio",
        collection: "On-device wallpapers",
        category: CategoryId::OnDevice,
        seeds: [
            Color(0x71, 0x5E, 0x97, 255),
            Color(0xA8, 0x78, 0xB4, 255),
            Color(0x54, 0x6E, 0xA8, 255),
            Color(0xB3, 0x6B, 0x85, 255),
        ],
        supports_dark_text: false,
        supports_dark_theme: true,
    },
    WallpaperItem {
        index: 3,
        title: "Desert Ochre",
        subtitle: "Sunbaked canyon ridges & sandstone",
        author: "SpectreOS Studio",
        collection: "On-device wallpapers",
        category: CategoryId::OnDevice,
        seeds: [
            Color(0x8D, 0x63, 0x3D, 255),
            Color(0xC9, 0x8A, 0x4E, 255),
            Color(0x9C, 0x54, 0x46, 255),
            Color(0x6D, 0x7A, 0x45, 255),
        ],
        supports_dark_text: false,
        supports_dark_theme: true,
    },
    WallpaperItem {
        index: 4,
        title: "Deep Ocean",
        subtitle: "Calm pelagic navy tone",
        author: "SpectreOS Studio",
        collection: "Solid colors",
        category: CategoryId::SolidColors,
        seeds: [
            Color(0x1E, 0x4D, 0x8C, 255),
            Color(0x2A, 0x72, 0x8C, 255),
            Color(0x46, 0x5A, 0x9C, 255),
            Color(0x6B, 0x7E, 0x9E, 255),
        ],
        supports_dark_text: false,
        supports_dark_theme: true,
    },
    WallpaperItem {
        index: 5,
        title: "Forest Sage",
        subtitle: "Muted botanical green tone",
        author: "SpectreOS Studio",
        collection: "Solid colors",
        category: CategoryId::SolidColors,
        seeds: [
            Color(0x2B, 0x6A, 0x4E, 255),
            Color(0x4E, 0x7E, 0x44, 255),
            Color(0x28, 0x6D, 0x70, 255),
            Color(0x76, 0x7A, 0x46, 255),
        ],
        supports_dark_text: false,
        supports_dark_theme: true,
    },
    WallpaperItem {
        index: 6,
        title: "Warm Terracotta",
        subtitle: "Kiln-fired clay tone",
        author: "SpectreOS Studio",
        collection: "Solid colors",
        category: CategoryId::SolidColors,
        seeds: [
            Color(0x9E, 0x4B, 0x37, 255),
            Color(0xB4, 0x6E, 0x3C, 255),
            Color(0x9A, 0x48, 0x66, 255),
            Color(0x7B, 0x66, 0x42, 255),
        ],
        supports_dark_text: false,
        supports_dark_theme: true,
    },
    WallpaperItem {
        index: 7,
        title: "Midnight Charcoal",
        subtitle: "Low-glare carbon dark tone",
        author: "SpectreOS Studio",
        collection: "Solid colors",
        category: CategoryId::SolidColors,
        seeds: [
            Color(0x4D, 0x61, 0x78, 255),
            Color(0x5A, 0x56, 0x82, 255),
            Color(0x3F, 0x6A, 0x6A, 255),
            Color(0x72, 0x63, 0x57, 255),
        ],
        supports_dark_text: false,
        supports_dark_theme: true,
    },
    WallpaperItem {
        index: 8,
        title: "Teal Silk",
        subtitle: "Luminous cyan-emerald diagonal fold",
        author: "SpectreOS Studio",
        collection: "On-device wallpapers",
        category: CategoryId::OnDevice,
        seeds: [
            Color(0x0E, 0x7C, 0x7B, 255),
            Color(0x22, 0x6B, 0x94, 255),
            Color(0x34, 0x8E, 0x6B, 255),
            Color(0x6D, 0x8B, 0x9C, 255),
        ],
        supports_dark_text: false,
        supports_dark_theme: true,
    },
    WallpaperItem {
        index: 9,
        title: "Solar Ember",
        subtitle: "Radiant tangerine & volcanic crimson sweep",
        author: "SpectreOS Studio",
        collection: "On-device wallpapers",
        category: CategoryId::OnDevice,
        seeds: [
            Color(0xD9, 0x4B, 0x26, 255),
            Color(0xE8, 0x87, 0x2B, 255),
            Color(0xB8, 0x2D, 0x44, 255),
            Color(0xA6, 0x6B, 0x29, 255),
        ],
        supports_dark_text: false,
        supports_dark_theme: true,
    },
    WallpaperItem {
        index: 10,
        title: "Azure Breeze",
        subtitle: "Crisp sky-blue light ribbon on cloud mist",
        author: "SpectreOS Studio",
        collection: "On-device wallpapers",
        category: CategoryId::OnDevice,
        seeds: [
            Color(0x1E, 0x78, 0xDC, 255),
            Color(0x19, 0x96, 0xB8, 255),
            Color(0x4B, 0x63, 0xC4, 255),
            Color(0x2E, 0x8B, 0x78, 255),
        ],
        supports_dark_text: true,
        supports_dark_theme: false,
    },
    WallpaperItem {
        index: 11,
        title: "Origami Rose",
        subtitle: "Folded blush & apricot geometric facets",
        author: "SpectreOS Studio",
        collection: "On-device wallpapers",
        category: CategoryId::OnDevice,
        seeds: [
            Color(0xCC, 0x52, 0x74, 255),
            Color(0xD8, 0x7A, 0x52, 255),
            Color(0x9E, 0x56, 0x9A, 255),
            Color(0xB8, 0x7F, 0x47, 255),
        ],
        supports_dark_text: true,
        supports_dark_theme: false,
    },
];

/// 8 additional Material You solid color wallpapers (indices `12..20`).
pub const EXTRA_SOLID_WALLPAPERS: [WallpaperItem; 8] = [
    WallpaperItem {
        index: 12,
        title: "Royal Indigo",
        subtitle: "Rich ultramarine indigo",
        author: "SpectreOS Studio",
        collection: "Solid colors",
        category: CategoryId::SolidColors,
        seeds: [
            Color(0x3B, 0x4B, 0xA8, 255),
            Color(0x63, 0x4A, 0xA8, 255),
            Color(0x2B, 0x6E, 0xA8, 255),
            Color(0x70, 0x6A, 0x98, 255),
        ],
        supports_dark_text: false,
        supports_dark_theme: true,
    },
    WallpaperItem {
        index: 13,
        title: "Rose Quartz",
        subtitle: "Velvet berry rose",
        author: "SpectreOS Studio",
        collection: "Solid colors",
        category: CategoryId::SolidColors,
        seeds: [
            Color(0x9E, 0x42, 0x68, 255),
            Color(0x8E, 0x47, 0x8E, 255),
            Color(0xB0, 0x58, 0x4B, 255),
            Color(0x78, 0x62, 0x72, 255),
        ],
        supports_dark_text: false,
        supports_dark_theme: true,
    },
    WallpaperItem {
        index: 14,
        title: "Amber Ochre",
        subtitle: "Burnished golden ochre",
        author: "SpectreOS Studio",
        collection: "Solid colors",
        category: CategoryId::SolidColors,
        seeds: [
            Color(0x9C, 0x6D, 0x1E, 255),
            Color(0x7C, 0x7B, 0x24, 255),
            Color(0xAA, 0x52, 0x2B, 255),
            Color(0x6D, 0x66, 0x48, 255),
        ],
        supports_dark_text: false,
        supports_dark_theme: true,
    },
    WallpaperItem {
        index: 15,
        title: "Emerald Pine",
        subtitle: "Deep alpine evergreen",
        author: "SpectreOS Studio",
        collection: "Solid colors",
        category: CategoryId::SolidColors,
        seeds: [
            Color(0x16, 0x6B, 0x56, 255),
            Color(0x19, 0x6A, 0x7A, 255),
            Color(0x3D, 0x75, 0x35, 255),
            Color(0x4E, 0x6A, 0x62, 255),
        ],
        supports_dark_text: false,
        supports_dark_theme: true,
    },
    WallpaperItem {
        index: 16,
        title: "Slate Mist",
        subtitle: "Nordic blue-gray tone",
        author: "SpectreOS Studio",
        collection: "Solid colors",
        category: CategoryId::SolidColors,
        seeds: [
            Color(0x48, 0x64, 0x7D, 255),
            Color(0x3A, 0x6D, 0x73, 255),
            Color(0x5C, 0x5E, 0x86, 255),
            Color(0x68, 0x6E, 0x74, 255),
        ],
        supports_dark_text: false,
        supports_dark_theme: true,
    },
    WallpaperItem {
        index: 17,
        title: "Lavender Dusk",
        subtitle: "Twilight violet plum",
        author: "SpectreOS Studio",
        collection: "Solid colors",
        category: CategoryId::SolidColors,
        seeds: [
            Color(0x67, 0x50, 0xA4, 255),
            Color(0x88, 0x4B, 0x94, 255),
            Color(0x47, 0x5E, 0xA8, 255),
            Color(0x76, 0x69, 0x8E, 255),
        ],
        supports_dark_text: false,
        supports_dark_theme: true,
    },
    WallpaperItem {
        index: 18,
        title: "Coral Clay",
        subtitle: "Warm Mojave coral",
        author: "SpectreOS Studio",
        collection: "Solid colors",
        category: CategoryId::SolidColors,
        seeds: [
            Color(0xB3, 0x4E, 0x3B, 255),
            Color(0xB8, 0x70, 0x3A, 255),
            Color(0xA6, 0x42, 0x62, 255),
            Color(0x80, 0x63, 0x54, 255),
        ],
        supports_dark_text: false,
        supports_dark_theme: true,
    },
    WallpaperItem {
        index: 19,
        title: "Pure Obsidian",
        subtitle: "AMOLED-friendly matte black",
        author: "SpectreOS Studio",
        collection: "Solid colors",
        category: CategoryId::SolidColors,
        seeds: [
            Color(0x1B, 0x6E, 0xF3, 255),
            Color(0x67, 0x50, 0xA4, 255),
            Color(0x00, 0x6A, 0x6A, 255),
            Color(0x98, 0x47, 0x16, 255),
        ],
        supports_dark_text: false,
        supports_dark_theme: true,
    },
];

/// Solid color category indices (4 Wisp-compatible solid presets + 8 curated Material You solids).
pub const SOLID_COLOR_INDICES: [usize; 12] = [4, 5, 6, 7, 12, 13, 14, 15, 16, 17, 18, 19];

/// Look up metadata for any curated preset index (`0..20`).
pub fn wallpaper_item(index: usize) -> &'static WallpaperItem {
    if index < ON_DEVICE_WALLPAPERS.len() {
        &ON_DEVICE_WALLPAPERS[index]
    } else if index < ON_DEVICE_WALLPAPERS.len() + EXTRA_SOLID_WALLPAPERS.len() {
        &EXTRA_SOLID_WALLPAPERS[index - ON_DEVICE_WALLPAPERS.len()]
    } else {
        &ON_DEVICE_WALLPAPERS[0]
    }
}

/// Return the solid RGB color if `index` is one of the 12 Solid Color presets.
pub const fn solid_color_for_preset(index: usize) -> Option<Color> {
    match index {
        4 => Some(Color(0x1E, 0x3A, 0x5F, 255)),  // Deep Ocean (Wisp preset 4)
        5 => Some(Color(0x2B, 0x4A, 0x3B, 255)),  // Forest Sage (Wisp preset 5)
        6 => Some(Color(0x6B, 0x3A, 0x2E, 255)),  // Warm Terracotta (Wisp preset 6)
        7 => Some(Color(0x18, 0x1A, 0x20, 255)),  // Midnight Charcoal (Wisp preset 7)
        12 => Some(Color(0x26, 0x2E, 0x63, 255)), // Royal Indigo
        13 => Some(Color(0x6B, 0x2D, 0x47, 255)), // Rose Quartz
        14 => Some(Color(0x6E, 0x4C, 0x16, 255)), // Amber Ochre
        15 => Some(Color(0x14, 0x48, 0x3A, 255)), // Emerald Pine
        16 => Some(Color(0x35, 0x45, 0x54, 255)), // Slate Mist
        17 => Some(Color(0x43, 0x33, 0x66, 255)), // Lavender Dusk
        18 => Some(Color(0x7D, 0x38, 0x2B, 255)), // Coral Clay
        19 => Some(Color(0x10, 0x11, 0x16, 255)), // Pure Obsidian
        _ => None,
    }
}

/// Build `bhoo::monet::WallpaperColors` for a curated preset index (`0..20`).
pub fn wallpaper_colors_for_preset(index: usize) -> WallpaperColors {
    let item = wallpaper_item(index);
    WallpaperColors {
        primary: item.seeds[0],
        secondary: Some(item.seeds[1]),
        tertiary: Some(item.seeds[2]),
        seeds: item.seeds.to_vec(),
        supports_dark_text: item.supports_dark_text,
        supports_dark_theme: item.supports_dark_theme,
    }
}

/// Build `WallpaperColors` for a bundled or external live wallpaper entry.
pub fn wallpaper_colors_for_live(id: &str) -> WallpaperColors {
    if id.contains("ripples") {
        WallpaperColors {
            primary: Color(0x00, 0x6A, 0x6A, 255),
            secondary: Some(Color(0x3B, 0x60, 0x9C, 255)),
            tertiary: Some(Color(0x88, 0x56, 0x9A, 255)),
            seeds: vec![
                Color(0x00, 0x6A, 0x6A, 255),
                Color(0x3B, 0x60, 0x9C, 255),
                Color(0x88, 0x56, 0x9A, 255),
                Color(0x45, 0x7A, 0x48, 255),
            ],
            supports_dark_text: false,
            supports_dark_theme: true,
        }
    } else {
        WallpaperColors {
            primary: Color(0x67, 0x50, 0xA4, 255),
            secondary: Some(Color(0x1E, 0x7C, 0x9C, 255)),
            tertiary: Some(Color(0xB8, 0x53, 0x7A, 255)),
            seeds: vec![
                Color(0x67, 0x50, 0xA4, 255),
                Color(0x1E, 0x7C, 0x9C, 255),
                Color(0xB8, 0x53, 0x7A, 255),
                Color(0x3B, 0x76, 0x5E, 255),
            ],
            supports_dark_text: false,
            supports_dark_theme: true,
        }
    }
}

/// The two built-in SpectreOS live wallpapers.
pub fn builtin_live_wallpapers() -> Vec<LiveWallpaperEntry> {
    vec![
        LiveWallpaperEntry {
            id: "org.spectreos.live.aurora".into(),
            name: "Material Aurora".into(),
            description:
                "Layered organic Monet gradient ribbons with parallax depth and luminous touch pulses"
                    .into(),
            author: "SpectreOS Team".into(),
            preset_kind: LivePresetKind::Aurora,
            supports_lock: true,
            supports_ambient: true,
            external_exec: None,
        },
        LiveWallpaperEntry {
            id: "org.spectreos.live.ripples".into(),
            name: "Monet Ripples".into(),
            description:
                "Calm Material You concentric rings and floating soft capsules with spring-damped tap ripples"
                    .into(),
            author: "SpectreOS Team".into(),
            preset_kind: LivePresetKind::Ripples,
            supports_lock: true,
            supports_ambient: true,
            external_exec: None,
        },
    ]
}

/// Merge discovered `.desktop` live wallpapers with the built-in catalog without duplicating IDs.
pub fn merge_live_wallpapers(discovered: Vec<LiveWallpaperEntry>) -> Vec<LiveWallpaperEntry> {
    let mut out = builtin_live_wallpapers();
    for entry in discovered {
        if let Some(existing) = out.iter_mut().find(|e| e.id == entry.id) {
            if !entry.name.is_empty() {
                existing.name = entry.name;
            }
            if !entry.description.is_empty() {
                existing.description = entry.description;
            }
            if !entry.author.is_empty() {
                existing.author = entry.author;
            }
            existing.supports_lock = entry.supports_lock;
            existing.supports_ambient = entry.supports_ambient;
            existing.external_exec = entry.external_exec;
        } else {
            out.push(entry);
        }
    }
    out
}

/// Paint any curated preset wallpaper (`0..20`) cleanly at arbitrary resolution using `bhoo`
/// vector primitives, with optional normalized `pan_offset` (`[-0.5..0.5]`) and `zoom` (`>= 1.0`).
pub fn paint_preset_wallpaper(
    f: &mut Frame<'_>,
    bounds: Rect,
    index: usize,
    pan_offset: [f32; 2],
    zoom: f32,
) {
    if bounds.width <= 0.0 || bounds.height <= 0.0 {
        return;
    }
    let zoom = zoom.clamp(0.75, 4.0);
    f.within(bounds, |f| {
        if let Some(solid) = solid_color_for_preset(index) {
            f.paint_rect(bounds, 0.0, solid);
            // Subtle ambient tonal sheen so solid wallpapers feel rich in preview and cards
            let highlight = solid.mix(Color(255, 255, 255, 255), 0.07);
            f.paint_ink(
                bounds,
                0.0,
                [
                    bounds.x + bounds.width * (0.32 - pan_offset[0] * 0.25),
                    bounds.y + bounds.height * (0.24 - pan_offset[1] * 0.25),
                ],
                bounds.width.max(bounds.height) * 0.65 * zoom,
                highlight.opacity(0.28),
            );
            return;
        }

        let needs_xform =
            (zoom - 1.0).abs() > 1e-3 || pan_offset[0].abs() > 1e-4 || pan_offset[1].abs() > 1e-4;
        if needs_xform {
            let cx = bounds.x + bounds.width * 0.5;
            let cy = bounds.y + bounds.height * 0.5;
            f.push_transform(
                [cx, cy],
                [
                    -pan_offset[0] * bounds.width * zoom,
                    -pan_offset[1] * bounds.height * zoom,
                ],
                [zoom, zoom],
                0.0,
            );
        }

        match index {
            0..=3 => paint_wisp_organic_preset(f, bounds, index),
            8 => paint_silk_wave_preset(
                f,
                bounds,
                Color(0x07, 0x16, 0x1A, 255),
                Color(0x0D, 0x5C, 0x63, 255),
                Color(0x34, 0xB3, 0xAD, 255),
                Color(0xA8, 0xF0, 0xE8, 255),
            ),
            9 => paint_silk_wave_preset(
                f,
                bounds,
                Color(0x1C, 0x0B, 0x0C, 255),
                Color(0x9C, 0x23, 0x1B, 255),
                Color(0xF0, 0x6B, 0x24, 255),
                Color(0xFF, 0xC8, 0x5E, 255),
            ),
            10 => paint_silk_wave_preset(
                f,
                bounds,
                Color(0xD8, 0xF1, 0xFC, 255),
                Color(0x45, 0xB4, 0xF0, 255),
                Color(0x1A, 0x76, 0xE8, 255),
                Color(0xEC, 0xFA, 0xFF, 255),
            ),
            11 => paint_origami_rose_preset(f, bounds),
            _ => paint_wisp_organic_preset(f, bounds, index % 4),
        }

        if needs_xform {
            f.pop_transform();
        }
    });
}

/// Exact procedural composition matching Wisp presets `0..=3`.
fn paint_wisp_organic_preset(f: &mut Frame<'_>, b: Rect, idx: usize) {
    let (base, dark, warm, slate, accent) = match idx % 4 {
        1 => (
            Color(0x2D, 0x4D, 0x3E, 255),
            Color(0x0B, 0x1D, 0x16, 255),
            Color(0xD3, 0xDF, 0xC8, 255),
            Color(0x46, 0x6B, 0x57, 255),
            Color(0x1E, 0x38, 0x2C, 255),
        ),
        2 => (
            Color(0x3F, 0x37, 0x61, 255),
            Color(0x12, 0x0E, 0x22, 255),
            Color(0xD5, 0xBE, 0xD9, 255),
            Color(0x5E, 0x52, 0x87, 255),
            Color(0x2A, 0x22, 0x47, 255),
        ),
        3 => (
            Color(0x5B, 0x44, 0x32, 255),
            Color(0x1A, 0x13, 0x0E, 255),
            Color(0xE6, 0xCE, 0xAE, 255),
            Color(0x88, 0x62, 0x44, 255),
            Color(0x3D, 0x2A, 0x1C, 255),
        ),
        _ => (
            Color(0x5F, 0x67, 0x76, 255),
            Color(0x0B, 0x0E, 0x13, 255),
            Color(0xC7, 0xB7, 0xA6, 255),
            Color(0x6D, 0x75, 0x84, 255),
            Color(0x15, 0x1A, 0x22, 255),
        ),
    };
    f.paint_rect(b, 0.0, base);
    let w = b.width;
    let h = b.height;
    f.paint_rect(
        Rect {
            x: b.x - w * 0.42,
            y: b.y + h * 0.04,
            width: w * 1.12,
            height: h * 0.92,
        },
        w * 0.56,
        dark,
    );
    f.paint_rect(
        Rect {
            x: b.x + w * 0.16,
            y: b.y + h * 0.08,
            width: w * 1.18,
            height: h * 0.52,
        },
        w * 0.55,
        warm,
    );
    f.paint_rect(
        Rect {
            x: b.x + w * 0.28,
            y: b.y + h * 0.36,
            width: w * 0.92,
            height: h * 0.14,
        },
        w * 0.12,
        warm.mix(dark, 0.14).opacity(0.45),
    );
    f.paint_rect(
        Rect {
            x: b.x + w * 0.16,
            y: b.y + h * 0.12,
            width: w * 0.52,
            height: h * 0.30,
        },
        w * 0.26,
        slate,
    );
    f.paint_rect(
        Rect {
            x: b.x + w * 0.12,
            y: b.y + h * 0.33,
            width: w * 0.54,
            height: h * 0.26,
        },
        w * 0.22,
        accent,
    );
    f.paint_rect(
        Rect {
            x: b.x + w * 0.48,
            y: b.y + h * 0.60,
            width: w * 0.78,
            height: h * 0.42,
        },
        w * 0.34,
        dark,
    );
    f.paint_rect(
        Rect {
            x: b.x + w * 0.40,
            y: b.y + h * 0.40,
            width: w * 0.66,
            height: h * 0.19,
        },
        w * 0.18,
        slate.opacity(0.92),
    );
    f.paint_rect(
        Rect {
            x: b.x + w * 0.04,
            y: b.y + h * 0.57,
            width: w * 0.68,
            height: h * 0.48,
        },
        w * 0.34,
        slate.opacity(0.95),
    );
    for &(fx, fy, sz) in &[
        (0.08, 0.28, 2.0),
        (0.14, 0.34, 2.5),
        (0.22, 0.42, 2.0),
        (0.06, 0.47, 2.5),
        (0.17, 0.62, 2.0),
        (0.84, 0.80, 2.5),
        (0.76, 0.85, 2.0),
        (0.91, 0.88, 2.0),
    ] {
        f.paint_rect(
            Rect {
                x: b.x + w * fx,
                y: b.y + h * fy,
                width: sz,
                height: sz,
            },
            sz * 0.5,
            Color(255, 255, 255, 75),
        );
    }
}

/// Diagonal luminous silk wave composition (presets 8, 9, 10 matching Android 13 captures).
fn paint_silk_wave_preset(
    f: &mut Frame<'_>,
    b: Rect,
    deep: Color,
    mid: Color,
    bright: Color,
    glow: Color,
) {
    let w = b.width;
    let h = b.height;
    let diag = w.hypot(h);
    f.paint_rect(b, 0.0, deep);

    f.paint_ink(
        b,
        0.0,
        [b.x + w * 0.28, b.y + h * 0.32],
        diag * 0.62,
        mid.opacity(0.92),
    );
    f.paint_ink(
        b,
        0.0,
        [b.x + w * 0.46, b.y + h * 0.48],
        diag * 0.52,
        bright.opacity(0.78),
    );

    // Sweeping diagonal folded ribbon
    f.push_transform([b.x + w * 0.5, b.y + h * 0.5], [0.0, 0.0], [1.0, 1.0], -0.58);
    f.paint_rect(
        Rect {
            x: b.x - w * 0.4,
            y: b.y + h * 0.14,
            width: w * 1.8,
            height: h * 0.36,
        },
        h * 0.18,
        mid.opacity(0.55),
    );
    f.paint_rect(
        Rect {
            x: b.x - w * 0.35,
            y: b.y + h * 0.26,
            width: w * 1.7,
            height: h * 0.19,
        },
        h * 0.095,
        bright.opacity(0.65),
    );
    f.paint_rect(
        Rect {
            x: b.x - w * 0.3,
            y: b.y + h * 0.31,
            width: w * 1.6,
            height: h * 0.07,
        },
        h * 0.035,
        glow.opacity(0.42),
    );
    f.pop_transform();

    // Soft atmospheric corner vignette
    f.paint_ink(
        b,
        0.0,
        [b.x + w * 0.88, b.y + h * 0.86],
        diag * 0.46,
        deep.opacity(0.68),
    );
}

/// Layered pastel origami geometric composition (preset 11 — Origami Rose).
fn paint_origami_rose_preset(f: &mut Frame<'_>, b: Rect) {
    let w = b.width;
    let h = b.height;
    f.paint_rect(b, 0.0, Color(0xF9, 0xF6, 0xF5, 255));
    f.paint_ink(
        b,
        0.0,
        [b.x + w * 0.55, b.y + h * 0.44],
        w.hypot(h) * 0.52,
        Color(0xFD, 0xC6, 0xCF, 170),
    );

    // Rotated geometric paper facets
    let facets = [
        (0.45, 0.34, 0.64, 0.32, -0.42, Color(0xF4, 0x8F, 0xA8, 220)),
        (0.60, 0.48, 0.66, 0.34, 0.36, Color(0xFA, 0xB4, 0xC4, 215)),
        (0.38, 0.56, 0.54, 0.30, -0.22, Color(0xEE, 0xC0, 0xAD, 200)),
        (0.64, 0.68, 0.48, 0.26, 0.58, Color(0xDC, 0x9E, 0x8C, 190)),
    ];
    for &(cx, cy, fw, fh, rot, color) in &facets {
        let px = b.x + w * cx;
        let py = b.y + h * cy;
        f.push_transform([px, py], [0.0, 0.0], [1.0, 1.0], rot);
        f.paint_rect(
            Rect {
                x: px - w * fw * 0.5,
                y: py - h * fh * 0.5,
                width: w * fw,
                height: h * fh,
            },
            w.min(h) * 0.04,
            color,
        );
        f.pop_transform();
    }
}

/// CPU rasterizer for curated presets (`8..20`) so native `worker.rs` can export a high-res
/// PNG wallpaper file for Wisp's static wallpaper service.
#[cfg(feature = "wayland")]
pub fn rasterize_preset_rgba(index: usize, width: u32, height: u32) -> Vec<u8> {
    let w = width.max(1) as usize;
    let h = height.max(1) as usize;
    let mut out = vec![255u8; w * h * 4];

    if let Some(solid) = solid_color_for_preset(index) {
        for y in 0..h {
            let fy = y as f32 / h as f32;
            for x in 0..w {
                let fx = x as f32 / w as f32;
                let dist = ((fx - 0.32).powi(2) + (fy - 0.24).powi(2)).sqrt();
                let sheen = (1.0 - dist * 1.15).clamp(0.0, 1.0) * 0.06;
                let c = solid.mix(Color(255, 255, 255, 255), sheen);
                let i = (y * w + x) * 4;
                out[i] = c.0;
                out[i + 1] = c.1;
                out[i + 2] = c.2;
                out[i + 3] = 255;
            }
        }
        return out;
    }

    let (deep, mid, bright, glow) = match index {
        8 => (
            Color(0x07, 0x16, 0x1A, 255),
            Color(0x0D, 0x5C, 0x63, 255),
            Color(0x34, 0xB3, 0xAD, 255),
            Color(0xA8, 0xF0, 0xE8, 255),
        ),
        9 => (
            Color(0x1C, 0x0B, 0x0C, 255),
            Color(0x9C, 0x23, 0x1B, 255),
            Color(0xF0, 0x6B, 0x24, 255),
            Color(0xFF, 0xC8, 0x5E, 255),
        ),
        10 => (
            Color(0xD8, 0xF1, 0xFC, 255),
            Color(0x45, 0xB4, 0xF0, 255),
            Color(0x1A, 0x76, 0xE8, 255),
            Color(0xEC, 0xFA, 0xFF, 255),
        ),
        11 => (
            Color(0xF9, 0xF6, 0xF5, 255),
            Color(0xFA, 0xB4, 0xC4, 255),
            Color(0xF4, 0x8F, 0xA8, 255),
            Color(0xEE, 0xC0, 0xAD, 255),
        ),
        _ => {
            let item = wallpaper_item(index);
            (item.seeds[0], item.seeds[1], item.seeds[2], item.seeds[3])
        }
    };

    for y in 0..h {
        let fy = y as f32 / h as f32;
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let diag = (fx * 0.72 + fy * 0.68).clamp(0.0, 1.0);
            let wave = ((fx * 3.1 - fy * 2.4).sin() * 0.5 + 0.5).powf(1.4);
            let ridge = (1.0 - ((fx * 0.85 + fy * 0.52) - 0.64).abs() * 3.4).clamp(0.0, 1.0);
            let mut c = deep.mix(mid, (diag * 0.85 + wave * 0.3).clamp(0.0, 1.0));
            c = c.mix(bright, (ridge * 0.78).clamp(0.0, 1.0));
            c = c.mix(glow, (ridge.powi(3) * 0.55).clamp(0.0, 1.0));
            let i = (y * w + x) * 4;
            out[i] = c.0;
            out[i + 1] = c.1;
            out[i + 2] = c.2;
            out[i + 3] = 255;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use bhoo::{Input, Ui};

    #[test]
    fn catalog_matches_wisp_first_eight_presets_and_exposes_all_collections() {
        assert_eq!(ON_DEVICE_WALLPAPERS.len(), 12);
        assert_eq!(SOLID_COLOR_INDICES.len(), 12);
        assert_eq!(ON_DEVICE_WALLPAPERS[0].title, "Obsidian Sand");
        assert_eq!(ON_DEVICE_WALLPAPERS[7].title, "Midnight Charcoal");
        assert_eq!(ON_DEVICE_WALLPAPERS[8].title, "Teal Silk");
        assert_eq!(ON_DEVICE_WALLPAPERS[11].title, "Origami Rose");
        assert_eq!(builtin_live_wallpapers().len(), 2);

        let mut ui = Ui::default();
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 360.0,
            height: 760.0,
        };
        for idx in 0..20 {
            let cmds = ui.frame(Input::default(), rect, 0.0, |f| {
                paint_preset_wallpaper(f, rect, idx, [0.05, -0.05], 1.2);
            });
            assert!(cmds.len() >= 2, "preset {idx} must emit draw commands");
            let colors = wallpaper_colors_for_preset(idx);
            assert_eq!(colors.seeds.len(), 4);
        }
    }
}
