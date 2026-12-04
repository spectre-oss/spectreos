# Reorderable grid

Status: Keyed Rust placement motion is implemented and used by Wisp's Quick Settings tile editor.

| Field | Decision |
| --- | --- |
| Category | Layout and containers |
| Kind | Animated reorder placement |
| Priority | P1 |
| Motion profile | Spatial |

## Scope and variants

`ReorderMotion::layout` accepts stable item IDs and destination rectangles, then returns presented rectangles in the same order. It works with grids and lists. Width and height follow layout immediately. The caller supplies the drag gesture, slot geometry, clipping, and visual styling. `move_reorder_item` moves one element while preserving the relative order of its neighbors. The Android XML importer has no binding for this API.

## State and interaction contract

Use one state per grid. Supply every item each frame, including items currently outside the viewport. Item IDs must be unique. New items appear at their destination and absent IDs are discarded. Use unscrolled content coordinates for the item rectangles and visible viewport. Apply the scroll translation to the returned rectangles when drawing. Wisp tracks the dragged tile directly under the pointer and commits the active order on release.

## Motion and animation

Wisp and the focused demo use 150 ms accelerate-decelerate placement motion. Changing the destination samples the currently displayed position and continues from it. Visible moving items request frames until settled. **Reduced motion:** Items move immediately to their target slots. See [shared motion](../motion.md).

## Acceptance criteria

- A displaced item starts from its last displayed position and reaches its new slot.
- Crossing another slot mid-motion continues from the current positions.
- Scrolling alone does not initiate item placement animations.

## Guidelines and visual references

- [Android RecyclerView item animation](https://developer.android.com/reference/androidx/recyclerview/widget/DefaultItemAnimator).
- [Local Quick Settings editor capture](../../../../../context/system-ui-flow/notifications/09-qs-edit-tiles-top.png).
- [Focused browser example](../../../../apps/bhoo-web/src/gallery.rs).

## Downloaded reference implementations

Android 13 r1 [TileAdapter](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-13.0.0_r1/packages/SystemUI/src/com/android/systemui/qs/customize/TileAdapter.java) supplies the 150 ms move duration. [QSCustomizer](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-13.0.0_r1/packages/SystemUI/src/com/android/systemui/qs/customize/QSCustomizer.java) applies it to `DefaultItemAnimator`. The local snapshots under `context/reference-repos/aosp-systemui-android13` retain their Apache-2.0 AOSP notices. Bhoo implements its own placement state in [reorder.rs](../../src/reorder.rs).

## Validation

The Rust regression checks stable neighbor order, an intermediate position, interruption, and settling. The focused browser example and Wisp Webdebug exercise moving neighboring tiles during a drag.
