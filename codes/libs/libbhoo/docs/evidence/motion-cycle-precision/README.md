# AndroidX KeyCycle precision probe

`Probe.java` exercises two cycle keys with large amplitudes and interpolated phase. It was compiled against the pinned Apache-2.0 [KeyCycleOscillator.java](../../../../../context/reference-sources/androidx-motionlayout/KeyCycleOscillator.java), [Oscillator.java](../../../../../context/reference-sources/androidx-motionlayout/Oscillator.java), and curve-fit sources. The temporary build extracted the unchanged package-private `CycleOscillator` class into a `RefCycle` wrapper to run it without Android view dependencies.

At progress `0.15`, `0.31`, `0.47` and `0.83`, the reference returned `-554691.6875`, `1092395.125`, `-884548.0625` and `1396315.75` after conversion to float. The Rust unit fixture compares those samples to within one float step. Android-device comparison remains open.

A second three-key oscillator returns `-6.25` at `0.25` and `10` at `0.75`. The Rust fixture checks those samples with both values of the public track's `linear` flag: the pinned progress-cycle engine always constructs a spline, while time cycles use their own selected fit.
