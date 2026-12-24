//! `GlassTabs` & `GlassLens` (Travel) — segmented control whose selection travels as a
//! magnifying glass lens with velocity stretch.
//! Ported from bilalgursen/liquid-glass (`glass-tabs.tsx`, `glass-lens.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, DrawCommand, Frame, Key, Rect, Response, Role, Spring, TextStyle,
    systems::liquid_glass::{
        layer::GlassSurface,
        tokens::{GlassMaterial, GlassTempo},
    },
};

/// Orientation of `GlassTabs`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassTabsOrientation {
    #[default]
    Horizontal,
    Vertical,
}

/// One tab entry in `GlassTabs`.
#[derive(Clone, Copy, Debug)]
pub struct GlassTabOption<'a> {
    pub label: &'a str,
    pub icon: Option<&'a str>,
    pub disabled: bool,
}

impl<'a> GlassTabOption<'a> {
    pub const fn new(label: &'a str) -> Self {
        Self {
            label,
            icon: None,
            disabled: false,
        }
    }
}

/// Options for `GlassTabs`.
#[derive(Clone, Copy, Debug)]
pub struct GlassTabsOptions {
    pub orientation: GlassTabsOrientation,
    pub tint: Option<Color>,
    pub enabled: bool,
    pub tempo: GlassTempo,
}

impl Default for GlassTabsOptions {
    fn default() -> Self {
        Self {
            orientation: GlassTabsOrientation::Horizontal,
            tint: None,
            enabled: true,
            tempo: GlassTempo::Default,
        }
    }
}

impl Frame<'_> {
    /// Building block: paint a travelling magnifying `GlassLens` spring-animated to `target` rect.
    pub fn glass_lens(
        &mut self,
        id: u64,
        target: Rect,
        tint: Option<Color>,
        tempo: GlassTempo,
    ) -> Rect {
        let spring = tempo.spring(Spring::from_omega_zeta(21.0, 0.72));
        let sx = self.animate_spring(id, 223, target.x, target.x, spring);
        let sy = self.animate_spring(id, 224, target.y, target.y, spring);
        let sw = self.animate_spring(id, 225, target.width, target.width, spring);
        let sh = self.animate_spring(id, 226, target.height, target.height, spring);

        // Velocity stretch along travel axis, matching Liquid Glass's magnifying lens motion.
        let stretch_x = (sx.velocity.abs() * 0.012).min(12.0);
        let stretch_y = (sy.velocity.abs() * 0.012).min(10.0);
        let lens = Rect {
            x: sx.value - stretch_x * 0.5,
            y: sy.value - stretch_y * 0.5,
            width: (sw.value + stretch_x).max(4.0),
            height: (sh.value + stretch_y).max(4.0),
        };
        let speed = (sx.velocity.hypot(sy.velocity) / 360.0).clamp(0.0, 1.0);
        if speed < 0.05 {
            self.commands.push(DrawCommand::RoundedRect {
                bounds: lens,
                radius: lens.height.min(lens.width) * 0.5,
                color: tint.unwrap_or(Color(255, 255, 255, 76)),
            });
        } else {
            self.paint_glass_surface(
                lens,
                GlassSurface {
                    material: GlassMaterial::Clear,
                    tint,
                    radius: lens.height.min(lens.width) * 0.5,
                    frost: 0.20 * (1.0 - 0.8 * speed),
                    strength: 1.0,
                    elevation: 0.9 + 0.7 * speed,
                    pointer_glow: None,
                    glow_amount: 0.0,
                    enabled: true,
                },
            );
        }
        lens
    }

    /// Travel: segmented tabs whose active selection travels smoothly as a magnifying `GlassLens`.
    pub fn glass_tabs(
        &mut self,
        id: u64,
        options_list: &[GlassTabOption<'_>],
        selected: &mut usize,
        options: GlassTabsOptions,
    ) -> Response {
        let count = options_list.len().max(1);
        let h = match options.orientation {
            GlassTabsOrientation::Horizontal => 44.0,
            GlassTabsOrientation::Vertical => count as f32 * 40.0 + 8.0,
        };
        let bounds = self.allocate(h);
        self.glass_tabs_at(id, bounds, options_list, selected, options)
    }

    pub fn glass_tabs_at(
        &mut self,
        id: u64,
        bounds: Rect,
        options_list: &[GlassTabOption<'_>],
        selected: &mut usize,
        options: GlassTabsOptions,
    ) -> Response {
        let tokens = self.glass_tokens();
        let track_r = match options.orientation {
            GlassTabsOrientation::Horizontal => bounds.height * 0.5,
            GlassTabsOrientation::Vertical => 16.0,
        };
        self.commands.push(DrawCommand::RoundedRect {
            bounds,
            radius: track_r,
            color: Color(255, 255, 255, 20), // bg-white/8
        });

        let response = self.interact(id, bounds, options.enabled);
        if options_list.is_empty() {
            return response;
        }
        *selected = (*selected).min(options_list.len() - 1);

        let inner = bounds.inset(4.0);
        let n = options_list.len() as f32;
        // Proportional horizontal widths matching upstream `px-3.5` (28px pad) per tab.
        let mut slot_rects = Vec::with_capacity(options_list.len());
        match options.orientation {
            GlassTabsOrientation::Horizontal => {
                let nat: Vec<f32> = options_list
                    .iter()
                    .map(|opt| {
                        let txt = if let Some(icon) = opt.icon {
                            format!("{icon} {}", opt.label)
                        } else {
                            opt.label.to_string()
                        };
                        let style = TextStyle { size: 14.0, weight: 500, ..TextStyle::default() };
                        (self.text_width(&txt, style) + 28.0).max(36.0)
                    })
                    .collect();
                let sum: f32 = nat.iter().sum::<f32>().max(1.0);
                let mut cur_x = inner.x;
                for w_nat in nat {
                    let w = inner.width * (w_nat / sum);
                    slot_rects.push(Rect {
                        x: cur_x,
                        y: inner.y,
                        width: w,
                        height: inner.height,
                    });
                    cur_x += w;
                }
            }
            GlassTabsOrientation::Vertical => {
                let h = inner.height / n;
                for i in 0..options_list.len() {
                    slot_rects.push(Rect {
                        x: inner.x,
                        y: inner.y + h * i as f32,
                        width: inner.width,
                        height: h,
                    });
                }
            }
        }

        // Pointer click AND horizontal drag across tabs (`GlassTabs` drag-to-slide!).
        let mut any_pressed = response.pressed;
        for (i, opt) in options_list.iter().enumerate() {
            let tab_id = id.wrapping_mul(31).wrapping_add(i as u64 + 1);
            let tab_resp = self.interact(tab_id, slot_rects[i], options.enabled && !opt.disabled);
            if tab_resp.pressed {
                any_pressed = true;
            }
            if tab_resp.clicked && !opt.disabled {
                *selected = i;
            }
            self.semantic(
                tab_resp,
                Role::Tab,
                opt.label,
                i == *selected,
                None,
                None,
                None,
            );
        }
        if any_pressed && options.enabled {
            if let Some(ptr) = self.input.pointer {
                for (i, opt) in options_list.iter().enumerate() {
                    if !opt.disabled {
                        let r = slot_rects[i];
                        let hit = match options.orientation {
                            GlassTabsOrientation::Horizontal => ptr[0] >= r.x && ptr[0] <= r.x + r.width,
                            GlassTabsOrientation::Vertical => ptr[1] >= r.y && ptr[1] <= r.y + r.height,
                        };
                        if hit {
                            *selected = i;
                            break;
                        }
                    }
                }
            }
        } else if response.clicked {
            if let Some(ptr) = self.input.pointer {
                for (i, opt) in options_list.iter().enumerate() {
                    if !opt.disabled && slot_rects[i].contains(ptr) {
                        *selected = i;
                        break;
                    }
                }
            }
        }
        // Keyboard arrow navigation when focused.
        if response.focused && !self.key_consumed {
            if let Some(key) = self.input.key {
                if key.pressed {
                    let delta = match (options.orientation, key.key) {
                        (GlassTabsOrientation::Horizontal, Key::Right)
                        | (GlassTabsOrientation::Vertical, Key::Down) => Some(1isize),
                        (GlassTabsOrientation::Horizontal, Key::Left)
                        | (GlassTabsOrientation::Vertical, Key::Up) => Some(-1isize),
                        _ => None,
                    };
                    if let Some(step) = delta {
                        let len = options_list.len() as isize;
                        for offset in 1..=len {
                            let cand = (*selected as isize + step * offset).rem_euclid(len) as usize;
                            if !options_list[cand].disabled {
                                *selected = cand;
                                self.key_consumed = true;
                                break;
                            }
                        }
                    }
                }
            }
        }

        // Compute travelling lens geometry; swell & turn into clear refracting glass while pressed or moving!
        let target = slot_rects[*selected];
        let spring = options.tempo.spring(Spring::from_omega_zeta(19.0, 0.72));
        let sx = self.animate_spring(id, 223, target.x, target.x, spring);
        let sy = self.animate_spring(id, 224, target.y, target.y, spring);
        let sw = self.animate_spring(id, 225, target.width, target.width, spring);
        let sh = self.animate_spring(id, 226, target.height, target.height, spring);
        let speed = (sx.velocity.hypot(sy.velocity) / 280.0).clamp(0.0, 1.0);
        let active_glass = any_pressed || speed > 0.06;
        let swell = self
            .animate_spring(
                id,
                227,
                f32::from(active_glass),
                0.0,
                options.tempo.spring(Spring::LIQUID_PRESS),
            )
            .value
            .clamp(0.0, 1.25);

        let stretch_x = (sx.velocity.abs() * 0.014).min(14.0) + swell * 8.0;
        let stretch_y = (sy.velocity.abs() * 0.012).min(10.0) + swell * 8.0;
        let lens_rect = Rect {
            x: sx.value - stretch_x * 0.5,
            y: sy.value - stretch_y * 0.5,
            width: (sw.value + stretch_x).max(4.0),
            height: (sh.value + stretch_y).max(4.0),
        };

        // At rest (swell < 0.08): draw flat frosted selection pill BEHIND the labels.
        let rest_alpha = (1.0 - swell * 1.4).clamp(0.0, 1.0);
        if rest_alpha > 0.01 {
            self.commands.push(DrawCommand::RoundedRect {
                bounds: lens_rect,
                radius: lens_rect.height.min(lens_rect.width) * 0.5,
                color: options
                    .tint
                    .unwrap_or(Color(255, 255, 255, 56))
                    .opacity(rest_alpha),
            });
        }

        // Paint tab labels.
        for (i, opt) in options_list.iter().enumerate() {
            let r = slot_rects[i];
            let active = i == *selected;
            let color = if !options.enabled || opt.disabled {
                tokens.text_muted.opacity(0.45)
            } else if active {
                tokens.text
            } else {
                tokens.text_muted
            };
            let text = if let Some(icon) = opt.icon {
                format!("{icon} {}", opt.label)
            } else {
                opt.label.to_string()
            };
            self.styled_text(
                r,
                &text,
                color,
                TextStyle {
                    size: 14.0,
                    weight: 500,
                    align: 1,
                    padding: 4.0,
                    ..TextStyle::default()
                },
            );
        }

        // While pressed or travelling: draw clear magnifying glass lens ON TOP of the labels
        // so it visibly bends and magnifies every tab label it passes over!
        if swell > 0.04 {
            let mut cmd = self.build_glass_lens(
                lens_rect,
                GlassSurface {
                    material: GlassMaterial::Clear,
                    tint: options.tint,
                    radius: lens_rect.height.min(lens_rect.width) * 0.5,
                    frost: 0.06 * (1.0 - 0.5 * swell.min(1.0)),
                    strength: swell.min(1.0),
                    elevation: 1.0 + 0.6 * swell.min(1.0),
                    pointer_glow: None,
                    glow_amount: 0.0,
                    enabled: options.enabled,
                },
            );
            cmd.magnify = 0.22 * swell.min(1.0);
            cmd.refract = 22.0 * swell.min(1.0);
            cmd.dispersion = 0.45 * swell.min(1.0);
            self.paint_glass_lens(cmd);
        }

        self.focus_ring(response);
        response
    }
}
