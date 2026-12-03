# AndroidX spring completion probe

`BhooSpringProbe.java` ran against Google's `androidx.constraintlayout:constraintlayout-core:1.1.1`. It compares different release velocities, irregular frame intervals, a bounce boundary and a second configuration of the same engine. The printed samples show that this AndroidX version stores release velocity separately from the active spring velocity, retains the integrator velocity on reconfiguration, and can become numerically unstable after a long frame gap. The Bhoo unit fixture compares the position and velocity sequence, including the restart. Bhoo limits integration to 4096 substeps for extremely small intervals. A rendered fixture also checks overshoot beyond the endpoint; Android device comparison remains open.

- Artifact: https://dl.google.com/dl/android/maven2/androidx/constraintlayout/constraintlayout-core/1.1.1/constraintlayout-core-1.1.1.jar
- SHA-256: `3c2054328328831eb6e69b4014f6ef9faa117fd4b811929f3a91d3db375f2c02`
- Run: `javac -cp constraintlayout-core-1.1.1.jar BhooSpringProbe.java && java -cp constraintlayout-core-1.1.1.jar:. BhooSpringProbe`
- Pinned source: [SpringStopEngine.java](../../../../../context/reference-sources/androidx-motionlayout/SpringStopEngine.java) and [StopLogic.java](../../../../../context/reference-sources/androidx-motionlayout/StopLogic.java), Apache-2.0.

This is a core engine comparison; MotionLayout lifecycle and Android-device rendering are not covered by the probe.

The probe also samples one retained engine at elapsed times `0.016`, `0.033`, `0.083`, then restarts the outer clock and samples `0.016`, `0.032` without reconfiguring the engine. The positions are `0.604975164`, `0.620444298`, `0.713787436`, `0.713787436` and `0.754321039`. A rendered `touchAnimateTo(Stop, ...)` fixture checks the final two values against the pinned `SpringStopEngine.java` implementation.

`BhooZeroSpringProbe.java` tests zero damping and a zero stop threshold against the pinned source. It produced `(time, position, stopped)` values `(0.016, 0.605109036, false)`, `(0.033, 0.621582747, false)`, `(0.083, 0.729923069, false)`, `(0.166, 1.033065319, false)` and `(0.416, 0.531685889, false)`. The probe compiled the pinned `SpringStopEngine.java` in a temporary directory after removing its interface declaration and `@Override` annotations; the integrator itself was unchanged. The Rust unit test compares those samples.

Running the same probe with damping `-1` and threshold `-1` produced positions `0.605136395`, `0.621821702`, `0.733566225`, `1.056960106` and `0.466506064` at the same times, with `isStopped` false throughout. The Rust fixture checks these values too.

With the AndroidX defaults for missing stiffness and threshold (`NaN`), the same probe stays at approximately `0.6` and never reports stopped across those times. When only the threshold is missing and stiffness is `100`, positions are `0.604846597`, `0.619394600`, `0.700564504`, `0.874597490` and `1.008316278`, again never stopped. When only stiffness is missing and the threshold is `0.001`, the spring remains at `0.6`. The Rust unit fixture checks all three configurations against the pinned source.

`BhooSpringStoppedProbe.java` starts within the stop threshold and samples at `0` and `0.016` seconds. Both samples return `1.0` and report stopped: `getInterpolation` snaps the engine's retained position to its destination. The probe was compiled against the pinned source with its interface declaration and override annotations removed; the integrator was unchanged. The Rust fixture checks both samples and the retained position.
