# AndroidX custom spline extrapolation probe

The double-array linear fit sample at float progress `0.42015293`, with keys `(0.17, 23330008)` and `(0.83, -91820848)`, returns `-20314422.753636688`. The Rust fixture checks the same interpolation order.

`Probe.java` samples the float-array `getPos` overload used by AndroidX custom ViewSpline tracks. It ran against the pinned Apache-2.0 [LinearCurveFit.java](../../../../../context/reference-sources/androidx-motionlayout/LinearCurveFit.java) and [MonotonicCurveFit.java](../../../../../context/reference-sources/androidx-motionlayout/MonotonicCurveFit.java). The temporary compilation removed their superclass declarations and `@Override` annotations; the curve implementations were unchanged.

With keys `(0, 2)`, `(0.5, 10)` and `(1, 14)`, both implementations return `-6`, `2`, `10`, `14` and `18` at progress `-0.5`, `0`, `0.5`, `1` and `1.5`. The Rust unit test compares both curves and a two-endpoint track. A rendered ViewTransition fixture checks negative progress for direct, nested and root targets. Android-device rendering remains open.

For RGBA endpoints `(16, 64, 200, 64)` and `(240, 192, 50, 192)`, the probe applies the pinned `ConstraintAttribute` gamma conversion, the double-precision linear curve and the [pinned CustomSupport setter conversion](https://github.com/androidx/constraintlayout/blob/9cd4b5a4079a14175f91dc897abd83270799364a/constraintlayout/constraintlayout/src/main/java/androidx/constraintlayout/motion/utils/CustomSupport.java). It returns `(0, 0, 238, 0)`, `(175, 145, 149, 128)` and `(255, 227, 0, 255)` at progress `-0.5`, `0.5` and `1.5`. Rust tests cover both color and color-drawable tracks, with and without keys, plus mixed-unit dimensions.

For two cycle-envelope points at `(0.25, amplitude 2, offset 3)` and `(0.75, amplitude 6, offset 5)`, the pinned monotonic fit returns amplitude/offset pairs `(0, 2)`, `(2, 3)`, `(6, 5)` and `(8, 6)` at progress `0`, `0.25`, `0.75` and `1`. A Rust unit fixture checks these values and a rendered fixture checks custom KeyCycle and KeyTimeCycle offsets outside their authored key interval.

The probe also checks duplicate times `(0, 0, 1)` and `(0, 1, 1)` with values `(2, 10, 14)`. The pinned spline returns `NaN` for each sampled position. For the latter duplicate, the linear fit returns `-2`, `2`, `6`, `14` and `18` at progress `-0.5`, `0`, `0.5`, `1` and `1.5`, using the first segment's slope with the last point's value at the end. The Rust fixture checks both duplicate arrangements, including the former's `-Infinity` and `NaN` linear results.
