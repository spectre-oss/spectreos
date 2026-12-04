# Wisp Recents round trip

This fixture checks the transition from a fullscreen Clock task into Recents and
back to the same task. The WebAssembly setup seeds one task and clears sample
notifications. The test then uses Wisp's normal navigation and task-card input
handlers.

1. Open the Notifications app in webdebug and run **Recents Round Trip** in the
   test bar. The test sets the viewport to 400 × 832 and starts in Clock.
   Add `&wisp=recents` to the Notifications webdebug URL to open Clock directly.
2. To step through it by hand, select **Recents Round Trip (Clock)** under
   **Wisp Mode**. Tap the right end of the bottom navigation bar. Recents should
   animate in and show one centered Clock card.
3. Tap the Clock card. It should expand back to fullscreen, leaving one task in
   the stack. The inspector should show `mode: "fullscreen"`,
   `app: "Clock"`, and `appTransitionActive: false` after it settles.

The automatic test asserts the settled shell state at each end. A Chromium
webdebug run also observed intermediate frames during entry and reopening and
confirmed the task-card target disappeared after reopening. The inspector's
`recentsProgress` is the raw entry animation value and retains its last value
when Clock resumes.

Scope is the browser-rendered Wisp shell with an embedded app and tap navigation.
Drag gestures, external Wayland surfaces, and phone compositor handoff are
outside this fixture.

See the [test steps](web-tests.json), [Wisp shell source](../src/lib.rs),
and [webdebug guide](../../../../docs/writing-spectreos-apps/web-debugging.md).

## Upward drag corner check

Start in Clock and drag the bottom gesture pill upward slowly. Pause briefly
before release so Wisp opens Recents. The live app corners round as the card
shrinks. On release the current corners carry into the settle animation,
which ends at a radius of 26 logical pixels. A Chromium webdebug check
observed the Canvas clip radius during the drag and through settlement.

## Home gesture hint

On Home, slowly drag upward from the bottom gesture pill. The workspace and
dock zoom out together from their resting size, with a minimum scale near 92%.
A short release restores Home. Pull farther and pause before releasing to open
Recents. Tap **All apps** to exercise the drawer separately.

The reference is the Android 13 Launcher3 checkout in
`context/reference-repos/aosp-launcher3` at
`b6788a676e0c62d095c1826b759bfb7192cfa410` (Apache-2.0).
Its `NoButtonNavbarToOverviewTouchController` routes the nav-bar drag through
`HintState`, which scales the workspace and hotseat to 0.92.
`WorkspaceStateTransitionAnimation` uses the `ZOOM_OUT` curve for the
workspace and defaults the hotseat to the same curve. Wisp uses that curve
with its own drag distance and release thresholds.

With recent tasks, release the paused Home swipe and watch the cards enter
from the left as a single row. Launcher3's `OverviewState` gives gestural
Overview entry 380 ms, and `BaseRecentsViewStateController` animates the
horizontal offset. Wisp uses the same duration and translates the row by
one viewport width from the left.

## Quick switch ordering and return to Home

Swipe sideways through three apps. The adjacent task is chosen from the
existing order. An app reached by a swipe moves to the front only after
60 continuous seconds fullscreen.

Open Gmail from **All apps** and swipe Home. With no Gmail icon on Home
or in the dock, the app shrinks toward an icon-sized target above the center
of the dock and fades away. Android 13 Launcher3 uses this fallback in
`LauncherSwipeHandlerV2` and `SwipeUpAnimationLogic` at the revision above.
Wisp uses its existing deceleration for the window geometry and Launcher3's
accelerating fade profile.
