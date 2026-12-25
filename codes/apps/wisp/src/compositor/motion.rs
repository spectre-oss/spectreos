//! Motion synchronized with the compositor clock and the actual DRM queue.

use super::{AppTransition, Clock, Monotonic, WispShell};
use crate::Anim;
use std::path::PathBuf;

pub(super) const KEYBOARD: &str = "org.spectreos.keyboard";

/// The layer stays at its natural resolution and moves beyond the bottom of
/// the output. Reversals continue from the current visible fraction.
pub(super) struct KeyboardSlide {
    position: Anim,
    pub height: i32,
}
impl Default for KeyboardSlide {
    fn default() -> Self {
        Self {
            position: Anim::at(0.0),
            height: 0,
        }
    }
}
impl KeyboardSlide {
    pub fn step(&mut self, mapped: bool, height: i32, now: f64, scale: f64) -> bool {
        if mapped {
            self.height = height;
        }
        let target = f32::from(mapped);
        if self.position.target != target {
            let travel = f64::from((self.position.value - target).abs().max(0.22));
            self.position.set(target, now, 0.24 * travel, 0.20 * travel);
        }
        self.position.step(now, scale <= 0.0, scale)
    }
    pub fn offset(&self) -> i32 {
        ((1.0 - self.position.value) * self.height as f32).round() as i32
    }
    pub fn hidden(&self) -> bool {
        self.position.target == 0.0 && self.position.value == 0.0
    }
    pub fn visible(&self) -> bool {
        self.position.target == 1.0 && self.position.value == 1.0
    }
}

#[derive(Clone, Copy, Debug)]
struct Phase {
    name: &'static str,
    progress: u16,
}
impl Phase {
    fn new(name: &'static str, value: f64) -> Self {
        Self {
            name,
            progress: (value.clamp(0.0, 1.0) * 1000.0).round() as u16,
        }
    }
    fn animation(anim: &Anim, opening: &'static str, closing: &'static str) -> Option<Self> {
        if anim.value == anim.target {
            return None;
        }
        let (name, value) = if anim.opening {
            (opening, anim.value)
        } else {
            (closing, 1.0 - anim.value)
        };
        Some(Self::new(name, f64::from(value)))
    }
}

/// Attached to the queued frame. Samples from a rejected queue operation or a
/// failed flip cannot appear in the displayed frame sequence.
#[derive(Debug)]
pub(super) struct MotionFrame {
    started_us: u64,
    ui_us: u64,
    drm_us: u64,
    phases: [Option<Phase>; 3],
}
impl MotionFrame {
    pub fn capture(
        started_us: u64,
        ui_ms: f64,
        drm_ms: f64,
        now: f64,
        shell: &WispShell,
        keyboard: &KeyboardSlide,
    ) -> Self {
        let app = match shell.app_transition {
            AppTransition::Opening {
                start, duration, ..
            }
            | AppTransition::OpeningDesktop {
                start, duration, ..
            } if duration > 0.0 => Some(Phase::new("app_open", (now - start) / duration)),
            AppTransition::Closing {
                start, duration, ..
            }
            | AppTransition::ClosingDesktop {
                start, duration, ..
            } if duration > 0.0 => Some(Phase::new("app_close", (now - start) / duration)),
            _ => None,
        };
        Self {
            started_us,
            ui_us: (ui_ms * 1000.0).round() as u64,
            drm_us: (drm_ms * 1000.0).round() as u64,
            phases: [
                Phase::animation(&keyboard.position, "keyboard_show", "keyboard_hide"),
                app,
                Phase::animation(&shell.drawer_anim, "drawer_open", "drawer_close"),
            ],
        }
    }
}

const FRAME_LIMIT: usize = 4096;
#[derive(Default)]
pub(super) struct MotionRecorder {
    marker: Option<PathBuf>,
    recording: bool,
    remaining: usize,
    active: [Option<&'static str>; 3],
}
impl MotionRecorder {
    pub fn from_env() -> Self {
        let mut recorder = Self::default();
        match std::env::var("WISP_MOTION_PROFILE").as_deref() {
            Ok("1") => recorder.set_enabled(true),
            Ok("on-demand") => {
                recorder.marker = std::env::var_os("XDG_RUNTIME_DIR")
                    .map(|dir| PathBuf::from(dir).join("wisp-motion-profile"));
                recorder.poll();
            }
            _ => {}
        }
        recorder
    }
    pub fn poll(&mut self) {
        if let Some(marker) = &self.marker {
            self.set_enabled(marker.is_file());
        }
    }
    fn set_enabled(&mut self, value: bool) {
        if self.recording != value {
            self.remaining = if value { FRAME_LIMIT } else { 0 };
            self.recording = value;
            self.active.fill(None);
        }
    }
    pub fn start_time(&self) -> Option<u64> {
        (self.remaining > 0).then(|| Clock::<Monotonic>::new().now().as_micros())
    }
    pub fn presented(&mut self, frame: MotionFrame, t_us: u64, seq: u64) {
        if self.remaining == 0 {
            return;
        }
        self.remaining -= 1;
        let begin = frame.started_us.min(t_us);
        for (i, phase) in frame.phases.iter().enumerate() {
            if let Some(phase) = phase
                && self.active[i] != Some(phase.name)
            {
                if let Some(old) = self.active[i].take() {
                    tracing::info!("WISP_MOTION event=end motion={old} t_us={begin} cancelled=1");
                }
                let name = phase.name;
                tracing::info!("WISP_MOTION event=begin motion={name} t_us={begin}");
                self.active[i] = Some(name);
            }
        }
        let progress = frame
            .phases
            .iter()
            .flatten()
            .next()
            .map_or(1000, |p| p.progress);
        let ui_us = frame.ui_us;
        let drm_us = frame.drm_us;
        tracing::info!(
            "WISP_MOTION event=flip t_us={t_us} seq={seq} ui_us={ui_us} drm_us={drm_us} progress={progress}"
        );
        for (i, phase) in frame.phases.iter().enumerate() {
            if phase.is_none()
                && let Some(old) = self.active[i].take()
            {
                tracing::info!("WISP_MOTION event=end motion={old} t_us={t_us} cancelled=0");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slide_progress_is_monotone_and_reverses_without_a_jump() {
        let mut slide = KeyboardSlide::default();
        assert!(slide.step(true, 777, 0.0, 1.0));
        assert_eq!(slide.offset(), 777);
        let mut last = slide.offset();
        for n in 1..5 {
            assert!(slide.step(true, 777, n as f64 / 60.0, 1.0));
            assert!(slide.offset() < last);
            last = slide.offset();
        }
        assert!(slide.step(false, 0, 4.0 / 60.0, 1.0));
        assert_eq!(slide.offset(), last);
        assert!(slide.step(false, 0, 0.15, 1.0));
        assert!(slide.offset() > last);
        assert!(!slide.step(false, 0, 0.32, 1.0));
        assert!(slide.hidden());
        assert_eq!(slide.offset(), 777);
    }
    #[test]
    fn keyboard_scale_size_change_and_reduced_motion() {
        let mut slide = KeyboardSlide::default();
        assert!(slide.step(true, 650, 0.0, 2.0));
        assert!(slide.step(true, 650, 0.18, 2.0));
        assert!(!slide.step(true, 650, 0.5, 2.0));
        assert!(slide.visible());
        assert_eq!(slide.offset(), 0);
        assert!(!slide.step(true, 800, 0.52, 2.0));
        assert!(!slide.step(false, 0, 0.54, 0.0));
        assert_eq!(slide.offset(), 800);
        assert!(slide.hidden());
        assert!(!slide.step(true, 480, 0.55, 0.0));
        assert!(slide.visible());
    }
    #[test]
    fn only_queued_samples_advance_bounded_recording() {
        let mut recorder = MotionRecorder::default();
        assert!(recorder.start_time().is_none());
        recorder.set_enabled(true);
        assert!(recorder.start_time().is_some());
        recorder.remaining = 2;
        let sample = |phase| MotionFrame {
            started_us: 100,
            ui_us: 22,
            drm_us: 88,
            phases: [phase, None, None],
        };
        recorder.presented(sample(Some(Phase::new("keyboard_show", 0.15))), 1100, 12);
        assert_eq!(recorder.active[0], Some("keyboard_show"));
        recorder.presented(sample(None), 20100, 13);
        assert!(recorder.active[0].is_none());
        assert!(recorder.start_time().is_none());
        recorder.set_enabled(true);
        assert!(recorder.start_time().is_none());
        recorder.set_enabled(false);
        recorder.set_enabled(true);
        assert_eq!(recorder.remaining, FRAME_LIMIT);
    }
}
