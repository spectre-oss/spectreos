//! Motion curves and AOSP Android 13 SystemUI shade/QS interpolators.
//!
//! Pinned AOSP Android 13 (`android13-release`) references:
//! - `packages/SystemUI/animation/src/com/android/systemui/animation/ShadeInterpolation.kt`
//! - `packages/SystemUI/animation/src/com/android/systemui/animation/Interpolators.java`
//! - `packages/SystemUI/src/com/android/systemui/qs/QSAnimator.java`
//! - `packages/SystemUI/src/com/android/systemui/statusbar/phone/PanelViewController.java`

use crate::cubic_bezier;

/// A single overshoot and return, with zero velocity at both ends.
/// Progress and start are normalized, while amplitude is in the caller's units.
pub(crate) fn settle_bounce(progress: f32, start: f32, amplitude: f32) -> f32 {
    if progress <= start || progress >= 1.0 {
        return 0.0;
    }
    let phase = (progress - start) / (1.0 - start);
    amplitude * (std::f32::consts::PI * phase).sin().powi(2)
}

/// Exact port of AOSP `ShadeInterpolation.interpolateEaseInOut`.
fn shade_ease_in_out(fraction: f32) -> f32 {
    let mapped = fraction * 1.2 - 0.2;
    if mapped <= 0.0 {
        0.0
    } else {
        let one_minus = 1.0 - mapped;
        (1.0 - 0.5 * (1.0 - (std::f32::consts::PI * one_minus * one_minus).cos())).clamp(0.0, 1.0)
    }
}

/// Exact port of AOSP `ShadeInterpolation.getNotificationScrimAlpha(fraction)`.
/// Reaches full opacity halfway through the first pull (`s1 == 0.5`).
pub(crate) fn shade_scrim_alpha(s1: f32) -> f32 {
    shade_ease_in_out((s1 / 0.5).clamp(0.0, 1.0))
}

/// Exact port of AOSP `ShadeInterpolation.getContentAlpha(fraction)`.
/// Holds notifications invisible until the scrim is established (`s1 > ~0.417`), then eases in.
pub(crate) fn shade_content_alpha(s1: f32) -> f32 {
    shade_ease_in_out(((s1 - 0.3) / 0.7).clamp(0.0, 1.0))
}

/// Exact port of AOSP `Interpolators.ALPHA_IN` (`PathInterpolator(0.4, 0, 1, 1)`).
pub(crate) fn alpha_in(t: f32) -> f32 {
    cubic_bezier(0.4, 0.0, 1.0, 1.0, t)
}

/// Exact port of AOSP `Interpolators.FAST_OUT_SLOW_IN` (`PathInterpolator(0.4, 0, 0.2, 1)`).
pub(crate) fn fast_out_slow_in(t: f32) -> f32 {
    cubic_bezier(0.4, 0.0, 0.2, 1.0, t)
}

/// Exact port of AOSP `Interpolators.PANEL_CLOSE_ACCELERATED` (`PathInterpolator(0.3, 0, 0.5, 1)`).
pub(crate) fn panel_close_accelerated(t: f32) -> f32 {
    cubic_bezier(0.3, 0.0, 0.5, 1.0, t)
}

/// Exact port of AOSP `Interpolators.TOUCH_RESPONSE` (`PathInterpolator(0.3, 0, 0.1, 1)`).
pub(crate) fn touch_response(t: f32) -> f32 {
    cubic_bezier(0.3, 0.0, 0.1, 1.0, t)
}

/// Quadratic fade for QQS/QS secondary tile subtitles (`QSAnimator.java` `Interpolators.ACCELERATE`).
pub(crate) fn qs_secondary_label_alpha(s2: f32) -> f32 {
    let t = ((s2 - 0.15) / 0.85).clamp(0.0, 1.0);
    t * t
}

/// Row-staggered reveal for expanded QS rows 2 and 3 (`QSAnimator.java` lines 557-567).
/// Row 2 becomes legible ahead of Row 3 as the notification sheet clears them.
pub(crate) fn qs_row_alpha(row: usize, s2: f32) -> f32 {
    match row {
        0 | 1 => 1.0,
        2 => {
            let t = ((s2 - 0.16) / 0.64).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        }
        _ => {
            let t = ((s2 - 0.32) / 0.62).clamp(0.0, 1.0);
            alpha_in(t)
        }
    }
}

/// Distance- and fling-velocity-scaled settle duration modeled on AOSP `FlingAnimationUtils`.
pub(crate) fn shade_fling_duration(
    from: f32,
    target: f32,
    velocity_px_s: f32,
    base_duration: f64,
    min_duration: f64,
) -> f64 {
    let distance = (target - from).abs().clamp(0.15, 1.0) as f64;
    let dist_scaled = base_duration * distance.sqrt();
    let speed = velocity_px_s.abs() as f64;
    // Higher release velocity compresses settle time smoothly down to `min_duration`.
    let vel_factor = 1.0 / (1.0 + (speed / 1600.0).min(1.5));
    (dist_scaled * vel_factor).clamp(min_duration, base_duration)
}

/// Android 13 Launcher3 and SystemUI window-launch position curves.
pub(crate) fn android_launch_progress(t: f32) -> (f32, f32) {
    let midpoint = 1.0 / 6.0;
    let (position, horizontal) = if t <= midpoint {
        let t = t / midpoint;
        (
            0.4 * cubic_bezier(0.3, 0.0, 0.8, 0.15, t),
            0.66 * cubic_bezier(
                0.1217 / midpoint,
                0.0462 / 0.66,
                0.15 / midpoint,
                0.4686 / 0.66,
                t,
            ),
        )
    } else {
        let range = 1.0 - midpoint;
        let t = (t - midpoint) / range;
        (
            0.4 + 0.6 * cubic_bezier(0.05, 0.7, 0.1, 1.0, t),
            0.66 + 0.34
                * cubic_bezier(
                    (0.1834 - midpoint) / range,
                    (0.8878 - 0.66) / 0.34,
                    0.0,
                    1.0,
                    t,
                ),
        )
    };
    (position, horizontal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aosp_shade_interpolation_matches_android13_curves() {
        assert_eq!(shade_scrim_alpha(0.0), 0.0);
        assert_eq!(shade_scrim_alpha(0.08), 0.0);
        assert!(shade_scrim_alpha(0.25) > 0.4 && shade_scrim_alpha(0.25) < 0.9);
        assert!((shade_scrim_alpha(0.5) - 1.0).abs() < 1e-4);
        assert_eq!(shade_scrim_alpha(1.0), 1.0);

        // Content stays hidden while the scrim ramps up, then eases in cleanly.
        assert_eq!(shade_content_alpha(0.0), 0.0);
        assert_eq!(shade_content_alpha(0.40), 0.0);
        assert!(shade_content_alpha(0.65) > 0.3 && shade_content_alpha(0.65) < 0.85);
        assert!((shade_content_alpha(1.0) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn qs_rows_stagger_progressively_during_expansion() {
        assert_eq!(qs_row_alpha(2, 0.0), 0.0);
        assert_eq!(qs_row_alpha(3, 0.0), 0.0);
        // Mid-expansion: row 2 is visibly ahead of row 3.
        assert!(qs_row_alpha(2, 0.45) > qs_row_alpha(3, 0.45));
        assert!(qs_row_alpha(3, 0.45) > 0.0);
        assert_eq!(qs_row_alpha(2, 1.0), 1.0);
        assert_eq!(qs_row_alpha(3, 1.0), 1.0);
    }

    #[test]
    fn faster_fling_shortens_shade_settle_duration() {
        let slow = shade_fling_duration(0.2, 1.0, 0.0, 0.30, 0.14);
        let fast = shade_fling_duration(0.2, 1.0, 2200.0, 0.30, 0.14);
        assert!(fast < slow);
        assert!(fast >= 0.14);
    }
}
