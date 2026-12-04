# Circular reveal

Status: Rust primitive implemented. Verified in the browser and covered by a Rust geometry regression.

| Field | Decision |
| --- | --- |
| Category | Navigation and toolbars |
| Kind | Circular content clip |
| Priority | P1 |
| Motion profile | Navigation |

## Scope and variants

`Frame::circular_reveal(bounds, origin, progress, backdrop, build)` paints the caller's surface color and clips the entire callback to the same circle. The origin is expressed in the frame's coordinates. The end radius is the distance to the farthest corner. At zero progress the callback is skipped. At full progress the callback draws directly within the rectangle, without a rounded layer. Partial progress uses the existing Canvas and GLES rounded layer with a square and a radius equal to half its width.

## State and interaction contract

The caller owns progress, desired visibility, easing, interruption, and frame scheduling. Children are noninteractive during a partial reveal. Closing callers should also disable interaction at the full endpoint before progress starts decreasing. The primitive does not change layout or allocate persistent animation state. The XML importer has no equivalent binding.

## Motion and animation

Opening grows from zero and closing uses the same geometry in reverse. Wisp anchors both directions at the Edit pencil and uses 450 ms with Android's accelerate-decelerate curve, scaled by system animation settings. **Reduced motion:** Present the destination immediately. Android's separate background drawable transition is outside this primitive. See [shared motion](../motion.md).

## Acceptance criteria

- The circle grows from the chosen origin and covers the farthest corner.
- Foreground and background use the same clip.
- Closing reverses the clip and partial content cannot be activated.

## Guidelines and visual references

- [Android circular reveal guide](https://developer.android.com/develop/ui/views/animations/reveal-or-hide-view).
- [Local Quick Settings editor capture](../../../../../context/system-ui-flow/notifications/09-qs-edit-tiles-top.png) shows the settled view.
- [Bhoo browser example](../../../../apps/bhoo-web/src/gallery.rs) demonstrates entry and reverse exit.

## Downloaded reference implementations

- Android 13 r1 [QSDetailClipper](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-13.0.0_r1/packages/SystemUI/src/com/android/systemui/qs/QSDetailClipper.java) and [QSCustomizer](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-13.0.0_r1/packages/SystemUI/src/com/android/systemui/qs/customize/QSCustomizer.java). Local copies are in `context/reference-repos/aosp-systemui-android13`. Copyright Android Open Source Project, Apache-2.0. Bhoo uses its own rounded layer to implement the geometry.
- [Rust implementation](../../src/systems/material/transitions.rs).

## Validation

Rust checks the origin and farthest-corner radius. Wisp's browser test checks the opening circle, reverse close and completed editor. The focused Bhoo-only review covers the visual clipping of foreground and background.
