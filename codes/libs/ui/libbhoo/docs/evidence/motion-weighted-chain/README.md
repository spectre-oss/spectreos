# AndroidX weighted-chain probe

`BhooChainProbe.java` ran against Google's `androidx.constraintlayout:constraintlayout-core:1.1.1` with optimization disabled. Its output is in `androidx-core-1.1.1.txt`. The release artifact is a comparison point, not a build dependency or the same revision as Bhoo's pinned source snapshots.

- Artifact: https://dl.google.com/dl/android/maven2/androidx/constraintlayout/constraintlayout-core/1.1.1/constraintlayout-core-1.1.1.jar
- SHA-256: `3c2054328328831eb6e69b4014f6ef9faa117fd4b811929f3a91d3db375f2c02`
- Probe: `javac -cp constraintlayout-core-1.1.1.jar BhooChainProbe.java && java -cp constraintlayout-core-1.1.1.jar:. BhooChainProbe`

The Bhoo integration fixture compares compatible maximum bounds at 1:1 and 1:3 weights in spread, spread-inside, and packed chains, and interpolates a changed maximum. AndroidX rounds to integer coordinates; Bhoo keeps fractional geometry. The probe also records contradictory bounds and overflow as outstanding comparison cases. The `0,-1` weight pair shows a solver-strength distinction between spread and packed styles.

The probe also covers physical 1:3 weighted chains with asymmetric margins and gone margins in all three chain styles and both layout directions, with either member hidden or both visible. A rendered Bhoo fixture compares each visible position and width and checks the midpoint when the first member becomes visible. Android View inflation and device rendering are not covered by this solver probe.
