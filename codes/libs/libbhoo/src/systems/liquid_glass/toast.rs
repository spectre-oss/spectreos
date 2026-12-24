//! `GlassToaster` / `GlassToast` (Arrive) — stacked frosted glass toasts with page-lean arrival,
//! tap-to-expand list with "Show less" / "Clear all" header buttons, and swipe-to-dismiss.
//! Ported from bilalgursen/liquid-glass (`glass-toast.tsx`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, DrawCommand, Frame, MotionPreference, Rect, Role, Spring, TextStyle, WaveSweepCommand,
    systems::liquid_glass::{
        button::{GlassButtonOptions, GlassButtonSize},
        layer::GlassSurface,
        tokens::{GlassMaterial, GlassTempo},
    },
    timing::{Easing, TweenSpec},
};

/// Upstream `ARRIVE` underdamped spring (`mass = 1, stiffness = 256, damping = 19.2`,
/// i.e. `omega = 16`, `zeta = 0.6`, `wd = 12.8`) evaluated analytically at `t` seconds.
fn arrive_spring_progress(t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 0.648 {
        return 1.0;
    }
    let omega = 16.0_f32;
    let zeta = 0.6_f32;
    let wd = omega * (1.0 - zeta * zeta).sqrt(); // 12.8
    let decay = (-zeta * omega * t).exp();
    1.0 - decay * ((wd * t).cos() + ((zeta * omega) / wd) * (wd * t).sin())
}

/// Semantic kind of a `GlassToast`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassToastKind {
    #[default]
    Default,
    Success,
    Error,
    Warning,
    Info,
    Loading,
}

/// One toast entry managed by `GlassToasterState`.
#[derive(Clone, Debug)]
pub struct GlassToastItem {
    pub id: u64,
    pub title: String,
    pub description: Option<String>,
    pub kind: GlassToastKind,
    pub action_label: Option<String>,
    pub created_at: f64,
    pub duration: Option<f64>,
    /// Timestamp when this toast started its `LEAVE` exit (`0.15s`, `scale 1.03`, fade-out).
    pub leaving_at: Option<f64>,
}

/// Caller-owned toaster queue state.
#[derive(Clone, Debug, Default)]
pub struct GlassToasterState {
    pub toasts: Vec<GlassToastItem>,
    pub expanded: bool,
    pub last_arrival: f64,
    next_id: u64,
}

impl GlassToasterState {
    /// Enqueue a new toast (newest appears on top of the pile).
    pub fn push(
        &mut self,
        title: impl Into<String>,
        description: Option<String>,
        kind: GlassToastKind,
        action_label: Option<String>,
        now: f64,
        duration: Option<f64>,
    ) -> u64 {
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let id = 80_000 + self.next_id;
        self.toasts.insert(
            0,
            GlassToastItem {
                id,
                title: title.into(),
                description,
                kind,
                action_label,
                created_at: now,
                duration,
                leaving_at: None,
            },
        );
        self.last_arrival = now;
        id
    }

    /// Begin the smooth `LEAVE` closing animation (`0.15s`, `scale 1.03`, fade-out) for toast `id`.
    pub fn dismiss(&mut self, id: u64) {
        for t in &mut self.toasts {
            if t.id == id && t.leaving_at.is_none() {
                t.leaving_at = Some(f64::NAN);
            }
        }
        let active = self.toasts.iter().filter(|t| t.leaving_at.is_none()).count();
        if active <= 1 {
            self.expanded = false;
        }
    }

    /// Immediately remove all toasts (or begin smooth leave on all).
    pub fn clear(&mut self) {
        for t in &mut self.toasts {
            if t.leaving_at.is_none() {
                t.leaving_at = Some(f64::NAN);
            }
        }
        self.expanded = false;
    }

    /// Page-lean arrival factor `[0.0, 1.0]` right after a new toast arrives.
    pub fn arrival_lean(&self, now: f64) -> f32 {
        if self.toasts.is_empty() {
            return 0.0;
        }
        let dt = (now - self.last_arrival).max(0.0) as f32;
        if dt >= 0.45 {
            0.0
        } else {
            let x = dt / 0.45;
            (x * std::f32::consts::PI).sin() * (1.0 - x)
        }
    }
}

/// Result of one `glass_toaster` frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct GlassToasterResult {
    pub action_clicked: Option<u64>,
    pub dismissed_id: Option<u64>,
    pub page_lean: f32,
}

impl Frame<'_> {
    /// Arrive: render stacked frosted glass toasts anchored at the top-right of `viewport`
    /// (matching upstream `glass-toast.tsx`: dark glass surface, top-left corner `×`, stacked downward).
    pub fn glass_toaster(
        &mut self,
        viewport: Rect,
        state: &mut GlassToasterState,
        tempo: GlassTempo,
    ) -> GlassToasterResult {
        let now = self.time();
        let reduced = self.motion_preference() == MotionPreference::Reduced;
        // Stamp pending leave timestamps & start leave for auto-expired toasts (`LEAVE.time = 0.15s`).
        for t in &mut state.toasts {
            if let Some(lt) = t.leaving_at {
                if lt.is_nan() {
                    t.leaving_at = Some(now);
                }
            } else if !state.expanded && t.duration.is_some_and(|d| (now - t.created_at) >= d) {
                t.leaving_at = Some(now);
            }
        }
        state
            .toasts
            .retain(|t| t.leaving_at.is_none_or(|lt| (now - lt) < 0.15));
        let page_lean = state.arrival_lean(now);
        let toast_w = (viewport.width - 32.0).min(360.0).max(200.0);
        let toast_h = 70.0;
        let base_x = viewport.x + viewport.width - toast_w - 16.0;
        let header_h = if state.expanded && state.toasts.len() > 1 { 48.0 } else { 0.0 };
        let base_y = viewport.y + 16.0 + header_h;

        // Emit verbatim `gatherPage` WebGL2 page-lean + outward release ripple (`from = 5`) BEFORE
        // painting the toasts so the background page bends in toward the top-right corner while the
        // toast pops up cleanly on top of it (`LEAD = 48ms`, `GATHER.in = 360ms`, `GATHER.run = 1100ms`).
        if !reduced && state.last_arrival > 0.0 && !state.toasts.is_empty() {
            let t_since_push = now - state.last_arrival;
            let t_gather = t_since_push - 0.048;
            if t_since_push >= 0.0 && t_gather < 1.46 {
                self.request_animation();
                if t_gather > 0.0 {
                    self.commands.push(DrawCommand::WaveSweep(Box::new(WaveSweepCommand {
                        bounds: viewport,
                        source: Rect {
                            x: base_x,
                            y: base_y,
                            width: toast_w,
                            height: toast_h,
                        },
                        from: 5,
                        progress: t_gather as f32,
                        palette: [Color(0, 0, 0, 0); 4],
                    })));
                }
            }
        }

        if state.toasts.is_empty() {
            return GlassToasterResult {
                page_lean,
                ..GlassToasterResult::default()
            };
        }

        let tokens = self.glass_tokens();
        let bg = self.ui.theme.background;
        let is_light = (0.2126 * bg.0 as f32 + 0.7152 * bg.1 as f32 + 0.0722 * bg.2 as f32) > 128.0;
        // Upstream `MOTION` stack transition: `0.45s cubic-bezier(.22, 1, .36, 1)` for translate & scale.
        let stack_tween = TweenSpec::new(
            if reduced { 0.0 } else { 0.45 * tempo.duration_scale() },
            Easing::Cubic([0.22, 1.0, 0.36, 1.0]),
        );
        // Upstream `ARRIVE` wait: `LEAD (48ms) + round(GATHER.in (360ms) * ARRIVE.wait (0.5)) = 228ms`.
        let arrive_wait = if reduced { 0.0 } else { 0.228 };

        let mut result = GlassToasterResult {
            page_lean,
            ..GlassToasterResult::default()
        };

        let visible_count = if state.expanded {
            state.toasts.len().min(6)
        } else {
            state.toasts.len().min(3)
        };

        // Expanded header ("Notifications" + "Show less" + circular `×` that springs open into "Clear" on hover).
        if state.expanded && state.toasts.len() > 1 {
            let header_y = viewport.y + 16.0;
            self.styled_text(
                Rect { x: base_x + 4.0, y: header_y, width: 140.0, height: 34.0 },
                "Notifications",
                tokens.text,
                TextStyle { size: 15.0, weight: 600, align: 0, ..TextStyle::default() },
            );
            let clear_hit = Rect {
                x: base_x + toast_w - 68.0,
                y: header_y + 1.0,
                width: 68.0,
                height: 32.0,
            };
            let clear_hot = self
                .input
                .pointer
                .is_some_and(|p| clear_hit.contains(p));
            let clear_t = self
                .animate_spring(
                    79_993,
                    234,
                    f32::from(clear_hot),
                    0.0,
                    tempo.spring(Spring::from_omega_zeta(22.0, 0.82)),
                )
                .value
                .clamp(0.0, 1.0);
            let clear_w = 32.0 + 36.0 * clear_t;
            let clear_r = Rect {
                x: base_x + toast_w - clear_w,
                y: header_y + 1.0,
                width: clear_w,
                height: 32.0,
            };
            let less_r = Rect {
                x: clear_r.x - 8.0 - 94.0,
                y: header_y + 1.0,
                width: 94.0,
                height: 32.0,
            };
            let btn_opts = GlassButtonOptions {
                size: GlassButtonSize::Sm,
                material: GlassMaterial::Clear,
                tempo,
                ..GlassButtonOptions::default()
            };
            if self.glass_button_at(79_991, less_r, "Show less", btn_opts).clicked {
                state.expanded = false;
            }
            let clear_label = if clear_t > 0.45 { "Clear" } else { "×" };
            if self.glass_button_at(79_992, clear_r, clear_label, btn_opts).clicked {
                state.clear();
                return result;
            }
        }

        let mut to_dismiss = None;
        let mut toggle_expand = false;

        // Paint back-to-front so newest toast (index 0) sits on top, older toasts peek 10px below & 5% smaller.
        for idx in (0..visible_count).rev() {
            let toast = &state.toasts[idx];
            let age = (now - toast.created_at).max(0.0);
            // Wait `228ms` while the page leans halfway in (`GATHER.in * ARRIVE.wait + LEAD`) before popping up.
            if age < arrive_wait {
                if !reduced {
                    self.request_animation();
                }
                continue;
            }
            let target_y = if state.expanded {
                base_y + idx as f32 * (toast_h + 10.0)
            } else {
                base_y + idx as f32 * 10.0
            };
            let target_scale = if state.expanded {
                1.0
            } else {
                (1.0 - idx as f32 * 0.05).max(0.85)
            };

            // Position & stack scale transition smoothly over `0.45s cubic-bezier(.22,1,.36,1)` with NO vertical drop!
            // (`animate_tween` clamps to `[0.0, 1.0]`, so normalize vertical offset by `600.0` px.)
            let y_norm = ((target_y - base_y) / 600.0).clamp(0.0, 1.0);
            let y = base_y
                + self.animate_tween(toast.id, 232, y_norm, y_norm, stack_tween, stack_tween)
                    * 600.0;
            let stack_scale =
                self.animate_tween(toast.id, 233, target_scale, target_scale, stack_tween, stack_tween);

            // Front-toast pop-up arrival (`ARRIVE`: scale `0.8 -> 1.0` on spring(1, 256, 19.2), opacity `0 -> 1` in 0.20s ease-out).
            let since_arrive = (age - arrive_wait) as f32;
            let (arrive_alpha, arrive_scale) = if reduced {
                (1.0_f32, 1.0_f32)
            } else {
                if since_arrive < 0.70 {
                    self.request_animation();
                }
                let fade_p = (since_arrive / 0.20).clamp(0.0, 1.0);
                // CSS `ease-out` (`cubic-bezier(0, 0, 0.58, 1)`).
                let alpha = Easing::Cubic([0.0, 0.0, 0.58, 1.0]).sample(fade_p);
                let sp = arrive_spring_progress(since_arrive);
                let sc = 0.80 + 0.20 * sp;
                (alpha, sc)
            };

            let leaving = toast.leaving_at.is_some();
            let (leave_alpha, leave_scale) = if let Some(lt) = toast.leaving_at {
                if !reduced {
                    self.request_animation();
                }
                let p = ((now - lt) / 0.15).clamp(0.0, 1.0) as f32;
                let ease = Easing::Cubic([0.0, 0.0, 0.58, 1.0]).sample(p);
                ((1.0 - ease).clamp(0.0, 1.0), if reduced { 1.0 } else { 1.0 + 0.03 * ease })
            } else {
                (1.0, 1.0)
            };

            let total_alpha = (arrive_alpha * leave_alpha).clamp(0.0, 1.0);
            let total_scale = stack_scale * arrive_scale * leave_scale;
            let rect = Rect {
                x: base_x,
                y,
                width: toast_w,
                height: toast_h,
            };
            let need_transform = (total_scale - 1.0).abs() > 0.0005 || total_alpha < 0.999;
            if need_transform {
                self.push_layer(rect.inset(-28.0), total_alpha);
                // Upstream `PLACE`: `origin-bottom` (`[cx, rect.y + rect.height]`).
                self.push_transform(
                    [rect.x + rect.width * 0.5, rect.y + rect.height],
                    [0.0, 0.0],
                    [total_scale, total_scale],
                    0.0,
                );
            }

            // Exact OPTICS from glass-toast.tsx: black 60% tint on dark, 10.25px blur, frostMix 0.89, crisp white rim.
            let tint = match toast.kind {
                GlassToastKind::Success => Some(tokens.success),
                GlassToastKind::Error => Some(tokens.danger),
                GlassToastKind::Warning => Some(tokens.warning),
                _ => Some(if is_light {
                    Color(255, 255, 255, 255)
                } else {
                    Color(0, 0, 0, 255)
                }),
            };
            let mut lens = self.build_glass_lens(
                rect,
                GlassSurface {
                    material: GlassMaterial::Clear,
                    tint,
                    radius: 22.0,
                    frost: 0.60,
                    strength: 0.0,
                    elevation: 1.4 - idx as f32 * 0.2,
                    pointer_glow: self.input.pointer.filter(|p| rect.contains(*p)),
                    glow_amount: 0.12,
                    enabled: true,
                },
            );
            lens.frost_blur = 10.25;
            lens.frost_mix = 0.89;
            lens.saturation = 1.5;
            lens.bend_curve = 12.0;
            lens.bend_depth = 0.7;
            lens.dispersion = 0.0;
            lens.shadow = 0.0;
            lens.rim = 0.0;
            lens.caustic = 0.0;
            lens.inner = 0.0;
            lens.reflection = 0.0;
            lens.fresnel = 0.0;
            lens.border = Color(255, 255, 255, 255);
            lens.border_alpha = if is_light { 0.10 } else { 0.36 };
            lens.border_width = 0.55;
            self.paint_glass_lens(lens);

            let resp = self.interact(toast.id, rect, idx == 0 || state.expanded);
            if resp.clicked && !state.expanded && state.toasts.len() > 1 {
                toggle_expand = true;
            }

            // Upstream `GlassToast`: behind-front toasts in a collapsed pile fade their inner content out
            // (`opacity: 0`, `200ms` duration with `300ms` delay) so only the clean glass edge peeks below.
            let content_visible = idx == 0 || state.expanded;
            let content_alpha = self.animate_tween(
                toast.id,
                235,
                f32::from(content_visible),
                1.0,
                TweenSpec::new(if reduced { 0.0 } else { 0.20 }, Easing::Cubic([0.0, 0.0, 0.58, 1.0])),
                TweenSpec {
                    delay: if reduced { 0.0 } else { 0.30 },
                    duration: if reduced { 0.0 } else { 0.20 },
                    easing: Easing::Cubic([0.0, 0.0, 0.58, 1.0]),
                },
            );

            if content_alpha > 0.01 {
                if content_alpha < 0.999 {
                    self.push_layer(rect, content_alpha);
                }
                let has_action = toast.action_label.is_some();
                let act_style = TextStyle {
                    size: 13.0,
                    weight: 600,
                    align: 1,
                    ..TextStyle::default()
                };
                let act_w = toast
                    .action_label
                    .as_ref()
                    .map(|a| (self.text_width(a, act_style) + 28.0).max(52.0))
                    .unwrap_or(0.0);
                let text_w = (rect.width - 16.0 - if has_action { act_w + 24.0 } else { 16.0 }).max(40.0);
                let title_rect = Rect {
                    x: rect.x + 16.0,
                    y: rect.y + 15.0,
                    width: text_w,
                    height: 20.0,
                };
                self.styled_text(
                    title_rect,
                    &toast.title,
                    tokens.text,
                    TextStyle {
                        size: 14.0,
                        weight: 600,
                        align: 0,
                        ..TextStyle::default()
                    },
                );
                if let Some(desc) = &toast.description {
                    let desc_rect = Rect {
                        x: rect.x + 16.0,
                        y: rect.y + 37.0,
                        width: text_w,
                        height: 18.0,
                    };
                    self.styled_text(
                        desc_rect,
                        desc,
                        tokens.text_muted,
                        TextStyle {
                            size: 13.0,
                            weight: 400,
                            align: 0,
                            ..TextStyle::default()
                        },
                    );
                }

                if let Some(action) = &toast.action_label {
                    let act_r = Rect {
                        x: rect.x + rect.width - 12.0 - act_w,
                        y: rect.y + (rect.height - 32.0) * 0.5,
                        width: act_w,
                        height: 32.0,
                    };
                    let act_resp = self.interact(toast.id.wrapping_add(500), act_r, idx == 0 || state.expanded);
                    let pill_bg = if act_resp.hovered {
                        Color(255, 255, 255, 34)
                    } else {
                        Color(255, 255, 255, 22)
                    };
                    self.commands.push(DrawCommand::RoundedRect {
                        bounds: act_r,
                        radius: 16.0,
                        color: pill_bg,
                    });
                    self.styled_text(act_r, action, tokens.text, act_style);
                    if act_resp.clicked {
                        result.action_clicked = Some(toast.id);
                    }
                    self.semantic(act_resp, Role::Button, action, false, None, None, None);
                }
                if content_alpha < 0.999 {
                    self.pop_layer();
                }
            }

            // Top-left overlapping circular `×` dismiss button: appears only on hover and hides immediately on leave.
            let close_r = Rect {
                x: rect.x - 6.0,
                y: rect.y - 6.0,
                width: 24.0,
                height: 24.0,
            };
            let close_hot = self
                .input
                .pointer
                .is_some_and(|p| rect.contains(p) || close_r.contains(p));
            if !leaving && (state.expanded || idx == 0) && close_hot {
                let cresp = self.interact(toast.id.wrapping_add(700), close_r, true);
                self.commands.push(DrawCommand::Ellipse {
                    bounds: close_r,
                    color: if is_light {
                        Color(235, 235, 240, 245)
                    } else if cresp.hovered {
                        Color(58, 58, 64, 255)
                    } else {
                        Color(38, 38, 42, 255)
                    },
                });
                self.styled_text(
                    close_r,
                    "×",
                    tokens.text,
                    TextStyle {
                        size: 13.0,
                        weight: 600,
                        align: 1,
                        ..TextStyle::default()
                    },
                );
                if cresp.clicked {
                    to_dismiss = Some(toast.id);
                }
                self.semantic(cresp, Role::Button, "Close", false, None, None, None);
            }
            if need_transform {
                self.pop_transform();
                self.pop_layer();
            }
            self.semantic(resp, Role::Status, &toast.title, false, None, None, None);
        }

        if toggle_expand {
            state.expanded = true;
        }
        if let Some(id) = to_dismiss {
            state.dismiss(id);
            result.dismissed_id = Some(id);
        }
        result
    }
}
