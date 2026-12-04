# MotionLayout frame comparison

Run from the repository root with Waydroid running and attached to its usual
network bridge. The host needs Python, Java, Node.js, Chromium, Cargo with the
`wasm32-unknown-unknown` target, and the repository's Shiraz Android SDK tools.
The runner uses `BHOO_CHROME` when set.

```sh
python tools/bhoo-motion-parity/run.py context/motion-parity
```

The runner generates ten shared XML layouts and scenes, installs a test APK
that uses AndroidX ConstraintLayout 2.2.1, and renders the same XML through
libbhoo's Android XML importer and Canvas renderer. It compares 17 equally
spaced progress values for each case. The Android app uploads its lossless
Canvas bitmap over the local Waydroid bridge to a temporary host receiver.
Display scaling is outside the capture path. The receiver closes and the
temporary Android and Rust build directories are removed when the command
finishes.

Open the generated `comparison.html` directly in a browser. Select a case and
move the progress slider to see the AndroidX frame, the libbhoo frame, and the
pixel diff. For automation, read `results.json` for the frame-by-frame metrics.
The command exits with status 1 when any case exceeds the threshold, and the
report remains available. A failed build or capture produces a traceback
before comparison.

A pixel differs if any RGB channel changes by more than 16. A 64 × 64 frame is
over tolerance if more than 30 pixels differ, corresponding to 0.75% of the
frame. The samples test visual state at matched progress. Live timing, gesture
input, callbacks, and hardware composition require separate tests.

AndroidX ConstraintLayout and AndroidX Core are Apache-2.0 reference binaries.
The APK build pins artifact digests and keeps the dependencies in the output
directory's local cache. [AndroidX ConstraintLayout release history](https://developer.android.com/jetpack/androidx/releases/constraintlayout)
