//! `sweepPage` & `PageLean` (Turn) — whole-page transition behind a 4-color wave band.
//! Ported from bilalgursen/liquid-glass (`glass-sweep.ts`, `glass-wave-model.ts`, `glass-gather.ts`),
//! Copyright (c) 2026 Bilal Abdullah Gürşen, MIT License.
use crate::{
    Color, DrawCommand, Frame, MotionPreference, Rect, WaveSweepCommand,
    systems::liquid_glass::tokens::GlassTempo,
};

/// Edge (or center ring) from which the `sweepPage` color wave enters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SweepFrom {
    #[default]
    Right,
    Left,
    Top,
    Bottom,
    Center,
}

/// Lifecycle phase of a `sweepPage` transition.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SweepPhase {
    #[default]
    Idle,
    /// Page leans in toward the incoming edge while async work runs.
    Leaning,
    /// The 4-color wave band sweeps across the viewport revealing the next page.
    Sweeping,
    Complete,
}

/// Four-color palette for the sweeping wave band.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SweepPalette(pub [Color; 4]);

impl SweepPalette {
    pub const OCEAN: Self = Self([
        Color(0x0ea5e9u32.to_be_bytes()[1], 0x0ea5e9u32.to_be_bytes()[2], 0x0ea5e9u32.to_be_bytes()[3], 255),
        Color(0x38, 0xbd, 0xf8, 255),
        Color(0x02, 0x84, 0xc7, 255),
        Color(0x03, 0x69, 0xa1, 255),
    ]);
    pub const SUNSET: Self = Self([
        Color(0xf9, 0x73, 0x16, 255),
        Color(0xfb, 0x71, 0x85, 255),
        Color(0xec, 0x48, 0x99, 255),
        Color(0x8b, 0x5c, 0xf6, 255),
    ]);
    pub const FOREST: Self = Self([
        Color(0x10, 0xb9, 0x81, 255),
        Color(0x34, 0xd3, 0x99, 255),
        Color(0x05, 0x96, 0x69, 255),
        Color(0x04, 0x78, 0x57, 255),
    ]);
}

impl Default for SweepPalette {
    fn default() -> Self {
        Self::OCEAN
    }
}

/// Caller-owned state for `sweepPage`.
#[derive(Clone, Copy, Debug)]
pub struct SweepPageState {
    pub phase: SweepPhase,
    pub from: SweepFrom,
    pub palette: SweepPalette,
    pub source: Rect,
    pub started_at: f64,
    pub duration: f64,
    pub progress: f32,
    pub lean_amount: f32,
}

impl Default for SweepPageState {
    fn default() -> Self {
        Self {
            phase: SweepPhase::Idle,
            from: SweepFrom::Right,
            palette: SweepPalette::default(),
            source: Rect::default(),
            started_at: 0.0,
            duration: 3.93,
            progress: 0.0,
            lean_amount: 0.0,
        }
    }
}

impl SweepPageState {
    /// Begin leaning the current page toward `from` while work prepares.
    pub fn begin_lean(&mut self, from: SweepFrom, palette: SweepPalette, now: f64) {
        self.phase = SweepPhase::Leaning;
        self.from = from;
        self.palette = palette;
        self.started_at = now;
        self.progress = 0.0;
    }

    /// Launch the wave band sweep across the page.
    pub fn start_sweep(&mut self, now: f64) {
        self.phase = SweepPhase::Sweeping;
        self.started_at = now;
        self.progress = 0.0;
    }

    /// Convenience: start sweeping immediately from `from` with `palette`.
    pub fn trigger(&mut self, from: SweepFrom, palette: SweepPalette, now: f64) {
        self.from = from;
        self.palette = palette;
        self.start_sweep(now);
    }

    pub fn reset(&mut self) {
        self.phase = SweepPhase::Idle;
        self.progress = 0.0;
        self.lean_amount = 0.0;
    }
}

impl Frame<'_> {
    /// Turn: advance and render a `sweepPage` 4-color wave transition over `viewport`.
    /// Calls `paint_next` once the wave reveals the next page (`progress >= 0.5`).
    pub fn glass_sweep_page(
        &mut self,
        viewport: Rect,
        state: &mut SweepPageState,
        tempo: GlassTempo,
        paint_current: impl FnOnce(&mut Self, Rect),
        paint_next: impl FnOnce(&mut Self, Rect),
    ) -> SweepPhase {
        let now = self.time();
        let reduced = self.motion_preference() == MotionPreference::Reduced;

        match state.phase {
            SweepPhase::Idle => {
                state.lean_amount = 0.0;
                paint_current(self, viewport);
                return SweepPhase::Idle;
            }
            SweepPhase::Complete => {
                state.lean_amount = 0.0;
                paint_next(self, viewport);
                return SweepPhase::Complete;
            }
            SweepPhase::Leaning => {
                // Keep requesting frames so the radial gather shader plays smoothly.
                self.request_animation();
                let _ = self.animate_elapsed(91_000, 1);
                let dt = (now - state.started_at).max(0.0) as f32;
                let p = if reduced { 0.0 } else { (dt / 0.62).min(1.0) };
                // Upstream glass-gather.ts curve: ease(p) * p, rising toward 1.0 while waiting.
                let ease = p * p * (3.0 - 2.0 * p);
                state.lean_amount = ease * p * 1.15;
                paint_current(self, viewport);
                if !reduced && state.lean_amount > 0.002 {
                    let from_code = match state.from {
                        SweepFrom::Top => 0,
                        SweepFrom::Bottom => 1,
                        SweepFrom::Left => 2,
                        SweepFrom::Right => 3,
                        SweepFrom::Center => 4,
                    };
                    let src = if state.source.width > 1.0 && state.source.height > 1.0 {
                        state.source
                    } else {
                        Rect {
                            x: viewport.x + viewport.width * 0.5 - 58.0,
                            y: viewport.y + viewport.height * 0.5 - 24.0,
                            width: 116.0,
                            height: 48.0,
                        }
                    };
                    // Negative progress signals the WebGL2 `glass-gather.ts` radial gravity-pull + blur haze shader.
                    self.commands.push(DrawCommand::WaveSweep(Box::new(WaveSweepCommand {
                        bounds: viewport,
                        source: src,
                        from: from_code,
                        progress: -state.lean_amount,
                        palette: state.palette.0,
                    })));
                }
                return SweepPhase::Leaning;
            }
            SweepPhase::Sweeping => {
                if reduced {
                    state.progress = 1.0;
                    state.phase = SweepPhase::Complete;
                    paint_next(self, viewport);
                    return SweepPhase::Complete;
                }
                // Keep requesting animation frames until the sweep completes!
                self.request_animation();
                let _ = self.animate_elapsed(91_000, 2);
                let dur = (state.duration * tempo.duration_scale()).max(0.05);
                let t = ((now - state.started_at).max(0.0) / dur).min(1.0) as f32;
                // Upstream glass-sweep.ts travel curve: 1 - (1 - k)^2.4 for Center ring, cubic ease-in-out for edge bands.
                let eased = if state.from == SweepFrom::Center {
                    1.0 - (1.0 - t).powf(2.4)
                } else if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) * 0.5
                };
                state.progress = eased;

                // Paint the revealed next page immediately on frame 0 (matching upstream flushSync change()),
                // then run the full WebGL2 Distortion Wave pass over it (`progress >= 0.004` so waveFront is launched on frame 0).
                paint_next(self, viewport);

                // Emit the real WebGL2/GLES Distortion Wave shader command (lensing, blur, rim glow, 89 particles).
                let from_code = match state.from {
                    SweepFrom::Top => 0,
                    SweepFrom::Bottom => 1,
                    SweepFrom::Left => 2,
                    SweepFrom::Right => 3,
                    SweepFrom::Center => 4,
                };
                let src = if state.source.width > 1.0 && state.source.height > 1.0 {
                    state.source
                } else {
                    Rect {
                        x: viewport.x + viewport.width * 0.5 - 58.0,
                        y: viewport.y + viewport.height * 0.5 - 24.0,
                        width: 116.0,
                        height: 48.0,
                    }
                };
                self.commands.push(DrawCommand::WaveSweep(Box::new(WaveSweepCommand {
                    bounds: viewport,
                    source: src,
                    from: from_code,
                    progress: t.max(0.004),
                    palette: state.palette.0,
                })));

                if t >= 1.0 {
                    state.phase = SweepPhase::Complete;
                }
                state.phase
            }
        }
    }
}
