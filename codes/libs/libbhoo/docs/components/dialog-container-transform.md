# Dialog container transform

Status: Rust surface transform and focused browser example implemented.

| Field | Decision |
| --- | --- |
| Category | Surfaces and containment |
| Kind | Shared-element surface animation |
| Priority | P1 |
| Motion profile | Overlay |

## Scope and variants

`Frame::container_transform` interpolates bounds, radius and fill between two caller-supplied surfaces. Source content fades out early, destination content fades in, and both are clipped to the moving rounded surface. The same primitive runs in reverse on dismissal. Wisp uses it for the Active apps footer and dialog. XML binding and Android window integration are outside this API.

## State and interaction contract

The host supplies the source and destination rectangles, corner radii, colors, callbacks, progress and modal state. Partial content is disabled. Endpoint callbacks receive their exact bounds. The modal host owns the scrim, dismissal and frame scheduling. The primitive holds no persistent state.

## Motion and animation

Wisp uses emphasized easing with 360 ms entry and 300 ms exit and fades the scrim with progress. The browser example uses shared effect motion. **Reduced motion:** Hosts supply the settled endpoint immediately. See [shared motion](../motion.md).

## Acceptance criteria

- The visible surface grows continuously from the footer.
- Contents fade inside the rounded boundary.
- Closing returns to the same footer location.

## Guidelines and visual references

- [Material motion guidance](https://m3.material.io/styles/motion).
- [Bhoo browser example](../../../../apps/bhoo-web/src/gallery.rs).
- [Wisp Active apps](../../../../apps/wisp/src/lib.rs).

## Downloaded reference implementations

Android 13 r1 [FgsManagerController](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-13.0.0_r1/packages/SystemUI/src/com/android/systemui/qs/FgsManagerController.kt#L248-L283) launches the dialog from the pressed view. The local copy is in `context/reference-repos/aosp-systemui-android13` and retains its Apache-2.0 Android Open Source Project notice. Bhoo uses independent interpolation and rounded-layer rendering in [transitions.rs](../../src/systems/material/transitions.rs).

## Validation

The Rust regression checks the rounded layer and geometry. The focused browser example and Wisp Webdebug exercise opening and closing.
