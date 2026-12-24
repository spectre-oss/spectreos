//! Crisp 24×24 stroke vector icons for Liquid Glass UI components (`GlassButtonGroup`, `GlassMenu`, etc.).
//! Geometry mirrors Hugeicons free stroke paths (MIT) rendered with round-capped `DrawCommand::Line`/`Arc`.
use crate::{Color, DrawCommand, Frame, Rect};

/// Standard stroke icons used across Liquid Glass controls and menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassIcon {
    ArrowLeft,
    Archive,
    Flag,
    Clock,
    Ellipsis,
    MailOpen,
    Tag,
    BellOff,
    Trash,
    Play,
    Moon,
    Sun,
    Heart,
    Share,
    Download,
    Folder,
}

impl GlassIcon {
    /// Paint this icon inside `bounds` (normally `16×16` for `size-4`) with `color` and
    /// upstream `strokeWidth = 1.5` in a `24×24` viewBox.
    pub fn paint(self, f: &mut Frame<'_>, bounds: Rect, color: Color) {
        if color.3 == 0 || bounds.width <= 0.5 || bounds.height <= 0.5 {
            return;
        }
        let sx = bounds.width / 24.0;
        let sy = bounds.height / 24.0;
        let sw = (1.5 * sx.min(sy)).max(0.85);
        let pt = |x: f32, y: f32| -> [f32; 2] { [bounds.x + x * sx, bounds.y + y * sy] };

        let line = |f: &mut Frame<'_>, x0: f32, y0: f32, x1: f32, y1: f32| {
            f.paint_line(pt(x0, y0), pt(x1, y1), sw, color);
        };
        let cubic = |f: &mut Frame<'_>, p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], p3: [f32; 2], steps: usize| {
            let mut prev = pt(p0[0], p0[1]);
            for i in 1..=steps {
                let t = i as f32 / steps as f32;
                let u = 1.0 - t;
                let x = u * u * u * p0[0]
                    + 3.0 * u * u * t * p1[0]
                    + 3.0 * u * t * t * p2[0]
                    + t * t * t * p3[0];
                let y = u * u * u * p0[1]
                    + 3.0 * u * u * t * p1[1]
                    + 3.0 * u * t * t * p2[1]
                    + t * t * t * p3[1];
                let cur = pt(x, y);
                f.paint_line(prev, cur, sw, color);
                prev = cur;
            }
        };

        match self {
            GlassIcon::ArrowLeft => {
                // ArrowLeft02Icon: shaft M5.5 12 H19 + smooth curved chevron M11 18 C11 18 5 13.583 5 12 C5 10.421 11 6 11 6
                line(f, 5.5, 12.0, 19.0, 12.0);
                cubic(f, [11.0, 18.0], [11.0, 18.0], [5.0, 13.583], [5.0, 12.0], 6);
                cubic(f, [5.0, 12.0], [5.0, 10.421], [11.0, 6.0], [11.0, 6.0], 6);
            }
            GlassIcon::Archive => {
                // ArchiveIcon: rounded lid [2..22, 3..8] r=2.5 + handle [10..14, 12] + tapered box
                let lid = Rect {
                    x: bounds.x + 2.0 * sx - sw * 0.5,
                    y: bounds.y + 3.0 * sy - sw * 0.5,
                    width: 20.0 * sx + sw,
                    height: 5.0 * sy + sw,
                };
                f.commands.push(DrawCommand::Outline {
                    bounds: lid,
                    radius: 2.5 * sx.min(sy) + sw * 0.5,
                    width: sw,
                    color,
                });
                line(f, 10.0, 12.0, 14.0, 12.0);
                // Tapered lower body M3.5 8 -> L4.07 15.46 -> curved bottom -> L19.93 15.46 -> L20.5 8
                line(f, 3.5, 8.0, 4.074, 15.46);
                cubic(f, [4.074, 15.46], [4.276, 18.088], [4.377, 19.402], [5.24, 20.201], 4);
                cubic(f, [5.24, 20.201], [6.102, 21.0], [7.42, 21.0], [10.056, 21.0], 4);
                line(f, 10.056, 21.0, 13.944, 21.0);
                cubic(f, [13.944, 21.0], [16.58, 21.0], [17.898, 21.0], [18.76, 20.201], 4);
                cubic(f, [18.76, 20.201], [19.623, 19.402], [19.724, 18.088], [19.926, 15.46], 4);
                line(f, 19.926, 15.46, 20.5, 8.0);
            }
            GlassIcon::Flag => {
                // Flag02Icon: pole M4 7 L4 21 + waving cloth
                line(f, 4.0, 5.49, 4.0, 21.0);
                cubic(f, [4.0, 5.49], [4.0, 4.7], [4.2, 4.49], [4.554, 4.219], 3);
                cubic(f, [4.554, 4.219], [5.851, 3.211], [8.452, 2.225], [11.758, 3.909], 6);
                cubic(f, [11.758, 3.909], [14.342, 5.225], [16.64, 5.153], [18.22, 4.715], 5);
                cubic(f, [18.22, 4.715], [19.605, 4.331], [20.0, 4.631], [20.0, 5.874], 3);
                line(f, 20.0, 5.874, 20.0, 13.401);
                cubic(f, [20.0, 13.401], [20.0, 13.785], [19.86, 14.021], [19.57, 14.18], 3);
                cubic(f, [19.57, 14.18], [18.174, 14.942], [15.224, 15.674], [11.758, 13.909], 6);
                cubic(f, [11.758, 13.909], [7.879, 11.933], [4.97, 13.634], [4.0, 14.732], 6);
            }
            GlassIcon::Clock => {
                // Clock01Icon: circle (12,12) r=10 + hands M12 8 V12 L14 14
                let r = 10.0 * sx.min(sy) + sw * 0.5;
                let cx = bounds.x + 12.0 * sx;
                let cy = bounds.y + 12.0 * sy;
                f.commands.push(DrawCommand::Outline {
                    bounds: Rect {
                        x: cx - r,
                        y: cy - r,
                        width: r * 2.0,
                        height: r * 2.0,
                    },
                    radius: -1.0,
                    width: sw,
                    color,
                });
                line(f, 12.0, 8.0, 12.0, 12.0);
                line(f, 12.0, 12.0, 14.0, 14.0);
            }
            GlassIcon::Ellipsis => {
                // EllipsisIcon: 3 crisp dots at x=5, 12, 19, y=12 (r=1 stroked 1.5 => solid r≈1.45 in 24px space)
                let dot_r = 1.45 * sx.min(sy);
                for dx in [5.0_f32, 12.0, 19.0] {
                    let cx = bounds.x + dx * sx;
                    let cy = bounds.y + 12.0 * sy;
                    f.commands.push(DrawCommand::RoundedRect {
                        bounds: Rect {
                            x: cx - dot_r,
                            y: cy - dot_r,
                            width: dot_r * 2.0,
                            height: dot_r * 2.0,
                        },
                        radius: dot_r,
                        color,
                    });
                }
            }
            GlassIcon::MailOpen => {
                // MailOpenIcon: open envelope + letter rising out
                // Lower envelope body
                line(f, 5.0, 7.0, 2.5, 8.7);
                cubic(f, [2.5, 8.7], [2.0, 9.2], [2.0, 10.0], [2.03, 14.97], 4);
                cubic(f, [2.03, 14.97], [2.16, 19.58], [2.4, 20.4], [3.3, 20.72], 4);
                cubic(f, [3.3, 20.72], [4.43, 21.85], [6.0, 21.9], [12.0, 21.98], 4);
                cubic(f, [12.0, 21.98], [18.0, 21.9], [19.57, 21.85], [20.7, 20.72], 4);
                cubic(f, [20.7, 20.72], [21.6, 20.4], [21.84, 19.58], [21.97, 14.97], 4);
                cubic(f, [21.97, 14.97], [22.0, 10.0], [22.0, 9.2], [21.5, 8.7], 4);
                line(f, 21.5, 8.7, 19.0, 7.0);
                // V flap M2 10 -> 12,15.5 -> 22,10
                cubic(f, [2.0, 10.0], [8.91, 14.15], [10.42, 15.5], [12.0, 15.5], 5);
                cubic(f, [12.0, 15.5], [13.58, 15.5], [15.09, 14.15], [22.0, 10.0], 5);
                // Inner letter M5 12 V6 C5 2 7 2 9 2 H15 C17 2 19 2 19 6 V12
                line(f, 5.0, 12.0, 5.0, 5.5);
                cubic(f, [5.0, 5.5], [5.0, 2.5], [6.0, 2.0], [9.0, 2.0], 4);
                line(f, 9.0, 2.0, 15.0, 2.0);
                cubic(f, [15.0, 2.0], [18.0, 2.0], [19.0, 2.5], [19.0, 5.5], 4);
                line(f, 19.0, 5.5, 19.0, 12.0);
                // Letter text lines
                line(f, 10.0, 6.0, 14.0, 6.0);
                line(f, 10.0, 10.0, 14.0, 10.0);
            }
            GlassIcon::Tag => {
                // Tag01Icon: tilted price tag + pinhole at (7.5, 7.5)
                line(f, 8.0, 2.0, 10.5, 2.1);
                cubic(f, [10.5, 2.1], [11.8, 2.3], [12.4, 2.9], [13.26, 3.76], 3);
                line(f, 13.26, 3.76, 21.13, 11.63);
                cubic(f, [21.13, 11.63], [22.2, 12.7], [22.2, 14.8], [21.13, 15.87], 4);
                line(f, 21.13, 15.87, 15.87, 21.13);
                cubic(f, [15.87, 21.13], [14.8, 22.2], [12.7, 22.2], [11.63, 21.13], 4);
                line(f, 11.63, 21.13, 3.76, 13.26);
                cubic(f, [3.76, 13.26], [2.4, 11.9], [2.0, 10.8], [2.0, 8.0], 4);
                cubic(f, [2.0, 8.0], [2.0, 3.8], [3.8, 2.0], [8.0, 2.0], 4);
                let dot_r = 1.1 * sx.min(sy);
                let cx = bounds.x + 7.5 * sx;
                let cy = bounds.y + 7.5 * sy;
                f.commands.push(DrawCommand::RoundedRect {
                    bounds: Rect {
                        x: cx - dot_r,
                        y: cy - dot_r,
                        width: dot_r * 2.0,
                        height: dot_r * 2.0,
                    },
                    radius: dot_r,
                    color,
                });
            }
            GlassIcon::BellOff => {
                // BellOffIcon: bell silhouette + clapper + diagonal slash M2 2 L22 22
                cubic(f, [8.0, 18.0], [8.0, 20.21], [9.79, 22.0], [12.0, 22.0], 4);
                cubic(f, [12.0, 22.0], [14.21, 22.0], [16.0, 20.21], [16.0, 18.0], 4);
                // Right dome M8 3.13 .. M18.5 8.5 .. M20.9 16
                cubic(f, [8.0, 3.13], [9.5, 2.0], [12.0, 2.0], [12.89, 2.01], 4);
                cubic(f, [12.89, 2.01], [15.9, 2.21], [18.3, 4.6], [18.5, 8.5], 5);
                cubic(f, [18.5, 8.5], [18.5, 11.2], [19.0, 13.6], [20.9, 16.0], 5);
                // Left dome + base bar M5.84 6 .. M2.6 16.79 .. M18 18
                cubic(f, [5.84, 6.0], [5.5, 7.0], [5.5, 9.8], [5.46, 11.25], 4);
                cubic(f, [5.46, 11.25], [5.2, 13.6], [4.2, 14.8], [3.33, 15.71], 4);
                cubic(f, [3.33, 15.71], [2.5, 16.7], [2.6, 18.0], [4.44, 18.0], 4);
                line(f, 4.44, 18.0, 18.0, 18.0);
                // Slash
                line(f, 2.0, 2.0, 22.0, 22.0);
            }
            GlassIcon::Trash => {
                // Delete02Icon: lid M3 6 H21 + top handle + tapered body + 2 ribs (9.5, 14.5)
                line(f, 3.0, 6.0, 21.0, 6.0);
                cubic(f, [8.0, 6.0], [8.8, 3.2], [9.5, 2.0], [12.0, 2.0], 4);
                cubic(f, [12.0, 2.0], [14.5, 2.0], [15.2, 3.2], [16.0, 6.0], 4);
                line(f, 4.5, 6.0, 5.15, 16.37);
                cubic(f, [5.15, 16.37], [5.4, 20.37], [6.26, 22.0], [11.14, 22.0], 5);
                line(f, 11.14, 22.0, 12.86, 22.0);
                cubic(f, [12.86, 22.0], [17.74, 22.0], [18.6, 20.37], [18.85, 16.37], 5);
                line(f, 18.85, 16.37, 19.5, 6.0);
                line(f, 9.5, 11.0, 9.5, 17.0);
                line(f, 14.5, 11.0, 14.5, 17.0);
            }
            GlassIcon::Play => {
                // PlayIcon: rounded right-pointing triangle
                line(f, 7.0, 5.2, 7.0, 18.8);
                line(f, 7.0, 5.2, 18.8, 12.0);
                line(f, 18.8, 12.0, 7.0, 18.8);
            }
            GlassIcon::Moon => {
                // Crescent moon outline
                f.commands.push(DrawCommand::Arc {
                    bounds: Rect {
                        x: bounds.x + 3.0 * sx,
                        y: bounds.y + 3.0 * sy,
                        width: 18.0 * sx,
                        height: 18.0 * sy,
                    },
                    start: 0.35,
                    sweep: 4.55,
                    stroke: sw,
                    color,
                    rounded: true,
                });
                cubic(f, [13.5, 3.3], [9.8, 7.5], [11.5, 14.2], [19.8, 14.8], 6);
            }
            GlassIcon::Sun => {
                // Sun circle + 8 short rays
                let r = 4.2 * sx.min(sy) + sw * 0.5;
                let cx = bounds.x + 12.0 * sx;
                let cy = bounds.y + 12.0 * sy;
                f.commands.push(DrawCommand::Outline {
                    bounds: Rect { x: cx - r, y: cy - r, width: r * 2.0, height: r * 2.0 },
                    radius: -1.0,
                    width: sw,
                    color,
                });
                for i in 0..8 {
                    let a = i as f32 * std::f32::consts::FRAC_PI_4;
                    let (sa, ca) = a.sin_cos();
                    line(f, 12.0 + ca * 7.2, 12.0 + sa * 7.2, 12.0 + ca * 9.8, 12.0 + sa * 9.8);
                }
            }
            GlassIcon::Heart => {
                cubic(f, [12.0, 20.5], [12.0, 20.5], [3.0, 14.5], [3.0, 8.8], 6);
                cubic(f, [3.0, 8.8], [3.0, 5.2], [5.8, 3.5], [8.5, 3.5], 5);
                cubic(f, [8.5, 3.5], [10.4, 3.5], [11.5, 4.6], [12.0, 5.8], 4);
                cubic(f, [12.0, 5.8], [12.5, 4.6], [13.6, 3.5], [15.5, 3.5], 4);
                cubic(f, [15.5, 3.5], [18.2, 3.5], [21.0, 5.2], [21.0, 8.8], 5);
                cubic(f, [21.0, 8.8], [21.0, 14.5], [12.0, 20.5], [12.0, 20.5], 6);
            }
            GlassIcon::Share => {
                line(f, 8.6, 10.6, 15.4, 6.4);
                line(f, 8.6, 13.4, 15.4, 17.6);
                for (cx0, cy0) in [(6.0_f32, 12.0), (18.0, 5.0), (18.0, 19.0)] {
                    let r = 2.6 * sx.min(sy);
                    let cx = bounds.x + cx0 * sx;
                    let cy = bounds.y + cy0 * sy;
                    f.commands.push(DrawCommand::Outline {
                        bounds: Rect { x: cx - r, y: cy - r, width: r * 2.0, height: r * 2.0 },
                        radius: -1.0,
                        width: sw,
                        color,
                    });
                }
            }
            GlassIcon::Download => {
                line(f, 12.0, 3.0, 12.0, 15.0);
                line(f, 7.5, 11.0, 12.0, 15.5);
                line(f, 12.0, 15.5, 16.5, 11.0);
                line(f, 4.0, 17.0, 4.0, 19.5);
                line(f, 4.0, 19.5, 20.0, 19.5);
                line(f, 20.0, 19.5, 20.0, 17.0);
            }
            GlassIcon::Folder => {
                line(f, 3.0, 6.0, 9.5, 6.0);
                line(f, 9.5, 6.0, 11.5, 8.5);
                line(f, 11.5, 8.5, 21.0, 8.5);
                line(f, 21.0, 8.5, 21.0, 19.0);
                line(f, 21.0, 19.0, 3.0, 19.0);
                line(f, 3.0, 19.0, 3.0, 6.0);
            }
        }
    }
}
