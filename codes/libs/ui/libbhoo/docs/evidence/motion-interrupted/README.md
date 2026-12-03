# Interrupted transition reference probe

`BhooInterruptedProbe.java` initializes an AndroidX core `Motion` controller from an already sampled rectangle and planar transform, then samples a new destination. The recorded output shows that the new motion starts at the captured rectangle, rotation, translation and scale and interpolates each toward the destination. This is a core-controller probe, not a complete Android View `MotionLayout.transitionToState` test: it does not cover destination-template selection, callbacks, keyframes, interaction, or device rendering.

- AndroidX artifact: `androidx.constraintlayout:constraintlayout-core:1.1.1`, [Google Maven](https://dl.google.com/dl/android/maven2/androidx/constraintlayout/constraintlayout-core/1.1.1/constraintlayout-core-1.1.1.jar), SHA-256 `3c2054328328831eb6e69b4014f6ef9faa117fd4b811929f3a91d3db375f2c02`.
- Run: `javac -cp constraintlayout-core-1.1.1.jar BhooInterruptedProbe.java && java -cp constraintlayout-core-1.1.1.jar:. BhooInterruptedProbe`.
- Android View behavior is specified by the Apache-2.0 [pinned MotionLayout.java](../../../../../context/reference-sources/androidx-motionlayout/MotionLayout.java): the unknown-start path builds a new model and captures current views using `computeCurrentPositions`.

The probe establishes a target for implementation. Bhoo now seeds retargeted geometry and planar properties from the last rendered pose; template selection, custom properties, keyframe interactions and Android View behavior still require further comparison.
