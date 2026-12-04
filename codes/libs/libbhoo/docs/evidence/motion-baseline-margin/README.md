# AndroidX baseline margin probe

`BhooBaselineProbe.java` ran against Google's `androidx.constraintlayout:constraintlayout-core:1.1.1` with optimization disabled. It connects a text baseline to another widget's top with a normal margin of 5 px, then makes the target gone with either an unset gone margin or a 7 px gone margin. The output shows that the normal margin remains in effect when no gone margin is set, and the gone margin replaces it when supplied. For negative widget top coordinates, the core solver's integer rounding produces a one-pixel difference in the printed derived baseline.

- Artifact: https://dl.google.com/dl/android/maven2/androidx/constraintlayout/constraintlayout-core/1.1.1/constraintlayout-core-1.1.1.jar
- SHA-256: `3c2054328328831eb6e69b4014f6ef9faa117fd4b811929f3a91d3db375f2c02`
- Run: `javac -cp constraintlayout-core-1.1.1.jar BhooBaselineProbe.java && java -cp constraintlayout-core-1.1.1.jar:. BhooBaselineProbe`

The probe also checks a horizontal guideline. Its barrier case exposes a NullPointerException inside the 1.1.1 core solver when a baseline is connected to the barrier; the core catches and prints the exception, so that barrier output is not valid parity evidence. Bhoo supports this case as an extension, verified by a rendered fixture. Bhoo also verifies the visible baseline and both gone-target margin choices using positive coordinates. Android View inflation and device rendering are not covered by this core-only probe.
