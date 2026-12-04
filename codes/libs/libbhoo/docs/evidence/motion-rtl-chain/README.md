# AndroidX RTL physical-chain probe

`BhooRtlChainProbe.java` ran against Google's `androidx.constraintlayout:constraintlayout-core:1.1.1` with optimization disabled. The recorded output shows that a physical horizontal chain selects its leftmost member's style and bias in LTR and its rightmost member's in RTL. The core probe supplies already resolved physical anchors and bias values; it does not exercise Android View inflation or `LayoutParams.resolveLayoutDirection`.

- Artifact: https://dl.google.com/dl/android/maven2/androidx/constraintlayout/constraintlayout-core/1.1.1/constraintlayout-core-1.1.1.jar
- SHA-256: `3c2054328328831eb6e69b4014f6ef9faa117fd4b811929f3a91d3db375f2c02`
- Run: `javac -cp constraintlayout-core-1.1.1.jar BhooRtlChainProbe.java && java -cp constraintlayout-core-1.1.1.jar:. BhooRtlChainProbe`

Bhoo's rendered fixture checks the same LTR and RTL endpoints plus the midpoint of a ViewTransition that changes the right member from spread to packed. AndroidX rounds to integer coordinates while Bhoo keeps fractional geometry. This probe does not establish parity for gone members, weighted chains or device rendering.
