# AndroidX negative gone-margin probe

`BhooGoneMarginProbe.java` ran against Google's `androidx.constraintlayout:constraintlayout-core:1.1.1` with optimization disabled. Its output is in `androidx-core-1.1.1.txt`. The release artifact is a comparison point, not a build dependency or the same revision as Bhoo's pinned source snapshots.

- Artifact: https://dl.google.com/dl/android/maven2/androidx/constraintlayout/constraintlayout-core/1.1.1/constraintlayout-core-1.1.1.jar
- SHA-256: `3c2054328328831eb6e69b4014f6ef9faa117fd4b811929f3a91d3db375f2c02`
- Probe: `javac -cp constraintlayout-core-1.1.1.jar BhooGoneMarginProbe.java && java -cp constraintlayout-core-1.1.1.jar:. BhooGoneMarginProbe`

The corresponding Bhoo fixture checks the same negative margin, interpolation from a positive margin, and an XML-encoded static negative margin. Android View inflation and device rendering remain unverified.
