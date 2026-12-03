# AndroidX gone-chain anchor probe

`BhooGoneChainProbe.java` ran against Google's `androidx.constraintlayout:constraintlayout-core:1.1.1` with optimization disabled. It records the positions of three physical chain members and an independent widget anchored to the gone member, for each gone position, spread/spread-inside/packed style, layout direction and a set of ordinary and gone margins. Additional cases hide two or all three members and observe each anchor, with and without asymmetric margins. The core probe supplies resolved physical anchors and margins; it does not exercise Android View inflation or `LayoutParams.resolveLayoutDirection`.

- Artifact: https://dl.google.com/dl/android/maven2/androidx/constraintlayout/constraintlayout-core/1.1.1/constraintlayout-core-1.1.1.jar
- SHA-256: `3c2054328328831eb6e69b4014f6ef9faa117fd4b811929f3a91d3db375f2c02`
- Run: `javac -cp constraintlayout-core-1.1.1.jar BhooGoneChainProbe.java && java -cp constraintlayout-core-1.1.1.jar:. BhooGoneChainProbe`

Bhoo's rendered fixture compares the observer position for each gone member and chain style in LTR and RTL, with and without asymmetric margins, and checks interpolation when one or two members become visible. It also checks all combinations with two or three gone members in both directions, including asymmetric margins. AndroidX rounds to integer coordinates while Bhoo keeps fractional geometry. Weighted chains and device rendering need further comparison.
