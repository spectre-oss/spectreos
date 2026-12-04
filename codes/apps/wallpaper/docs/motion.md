# Motion & Animation Specification

Every transition in `spectre-wallpaper` and `spectre-live-wallpaper` follows Material Design 3 motion tokens and Android 13 Wallpaper & Style choreography, uses deterministic clock sampling (`f.time()`), respects `MotionPreference::Reduced` and `SystemPreferences::anim_scale()`, and settles cleanly to idle (`needs_redraw() == false`) when no motion is active.

## Motion Inventory

| Transition / Interaction | Curve / Physics | Duration / Spring | Reduced Motion / `anim_scale = 0` | Settle Guarantee |
| --- | --- | --- | --- | --- |
| **Route Push (Shared Axis X)** | `Easing::EmphasizedDecelerate` (`[0.05, 0.7, 0.1, 1.0]`) | `300ms × anim_scale` | Instant swap (`progress = 1.0`) | Cleared when `elapsed >= duration` |
| **Route Pop (Shared Axis X)** | `Easing::EmphasizedAccelerate` (`[0.3, 0.0, 0.8, 0.15]`) | `220ms × anim_scale` | Instant swap | Cleared when `elapsed >= duration` |
| **Preview Container Transform (Open)** | `bhoo::container_transform_rect` (`EmphasizedDecelerate`) | `300ms × anim_scale` | Opens at full target rect immediately | Cleared at `t >= 1.0` |
| **Preview Container Transform (Close)** | `bhoo::container_transform_rect` (`EmphasizedAccelerate`) | `240ms × anim_scale` | Returns immediately | Cleared at `t >= 1.0` |
| **Monet Theme Morph (`Theme::mix`)** | `Easing::Standard` (`[0.2, 0.0, 0.0, 1.0]`) | `220ms × anim_scale` | Instant theme switch | `theme_animating = false` at `t >= 1.0` |
| **Collapsing Hub Top App Bar** | Direct scroll-linked (`136dp → 56dp`, `32sp → 20sp` GPU scale) | Continuous with scroll (`0..80dp`) | Same scroll-linked geometry (no autonomous animation) | Zero work when scroll is stationary |
| **Overscroll Edge Stretch** | AOSP `EdgeEffect` (`TYPE_STRETCH`, `ω = 24.657`, `ζ = 0.98`) | Physics-driven via `bhoo::EdgeStretch` | Disabled (`scale = 1.0`) | Stops at equilibrium (`dist == 0.0`) |
| **Swatch Selection Checkmark** | Spatial spring (`f.spatial`, `stiffness = 700, damping = 0.9`) | Analytic spring | Snaps immediately (`0.0` or `1.0`) | Settles within `< 0.0005` threshold |
| **Segmented Pill & Tab Indicator** | `Easing::Standard` | `200ms × anim_scale` | Snaps immediately | Settles at `t >= 1.0` |
| **Preview Home ↔ Lock Overlay Crossfade** | `Easing::Standard` | `220ms × anim_scale` | Snaps immediately | Settles at `t >= 1.0` |
| **Preview Fullscreen Chrome Fade/Slide** | `Easing::Standard` | `200ms × anim_scale` | Snaps immediately | Settles at `t >= 1.0` |
| **2D Crop Pan / Pinch / Fling / Bounce** | `bhoo::CropViewportState` (`stiffness = 700, damping = 0.9`, fling decay `4.2/s`, double-tap `260ms Emphasized`) | Physics-driven (`scaled by anim_scale`) | Instant clamp & instant double-tap toggle | Returns `animating = false` when velocity & overshoot settle |
| **Info Bottom Sheet** | `OverlayKind::BottomSheet` spatial spring + drag-to-dismiss | Analytic spring | Instant open/close | Managed by `bhoo::OverlayState` |
| **Set Wallpaper Dialog & Toast** | `Easing::EmphasizedDecelerate` (`200ms` dialog, `220ms` toast + `2.6s` auto-dismiss) | Timed via `f.wake_at` | Instant appear/dismiss | Auto-clears toast after deadline |
| **App Grid Icon Reflow & Shortcut Badge Pop** | `f.spatial` / `Easing::EmphasizedDecelerate` | `240ms × anim_scale` | Snaps immediately | Settles cleanly |
| **Live Wallpaper Engine (`spectre-live-wallpaper`)** | Continuous VSync-paced procedural shaders + exponential parallax ease (`τ = 85ms`) + `1.35s` tap ripples | `FrameAction::Redraw` while visible; `FrameAction::Wait` when hidden | Slows/pauses ambient drift when `Reduced` | Zero redraws when `visible == false` |

## Reduced Motion & `anim_scale` Contract

Effective duration helper:
```rust
fn scaled_duration(base_s: f64, anim_scale: f32, reduced: bool) -> f64 {
    if reduced || !anim_scale.is_finite() || anim_scale <= 0.0 {
        0.0
    } else {
        base_s * (anim_scale as f64)
    }
}
```
Whenever `scaled_duration == 0.0` (either `MotionPreference::Reduced` from `libbhoo` or `SystemPreferences::anim_scale() == 0.0`), all route transitions, Container Transforms, `Theme::mix` morphs, chrome fades, and `CropViewportState` double-tap zooms complete in a single frame and immediately report idle.
