# AndroidX StopLogic completion state probe

`BhooStopStateProbe.java` samples the pinned Apache-2.0 [StopLogicEngine.java](../../../../../context/reference-sources/androidx-motionlayout/StopLogicEngine.java). It was compiled from that source after removing the `StopEngine` interface declaration and `@Override` annotations; the engine logic was unchanged.

A fresh two-stage profile from 0.2 to 0.8 reaches position 0.8 by time 2.0, but its no-argument velocity remains approximately 0.6 and `isStopped()` remains false at times 2.0 and 10.0. After the same engine is configured for a three-stage profile and then a one-stage profile, `isStopped()` is true at time 0.6 and false again at 1.0 and 2.0, although position remains 0.8. The engine retains stage fields across configuration and its stop check compares a stage endpoint with elapsed time.

With start 0, target 0.7, initial velocity 1.1, maximum velocity 0.5 and acceleration 1, the three-stage setup has a negative first-stage duration. At times 0, 0.1 and 0.5 the probe returns positions approximately -0.18, -0.13 and 0.07, each with velocity 0.5. Rust engine and rendered MotionLayout fixtures compare these samples. Other stage boundaries and Android-device validation remain open.

A reverse three-stage profile from 0.8 to 0.2 with initial velocity -0.2 and maximum velocity 0.3 reports position 0.625, velocity -0.3 and `isStopped() == true` at time 0.6; at 0.5 and 0.7 it reports false. A rendered fixture changes its outer goal to 0.7 and checks AndroidX's corresponding display clamp and reported position. With an active time cycle, it also checks the next evaluation at 0.7. Device validation remains open.

A reverse profile from `0.9009004831314087f` to `0.11320596188306808f` finishes sampling at `0.11320596933364868f`, one float step above the goal, and reports not stopped at times 2 and 10. The rendered fixture checks the retained sampled value, requested goal and frame scheduling until a seek. Device validation remains open.

Bhoo retains the stage-three endpoint between completion configurations and checks this stop condition when clamping a profile to a changed goal, including the early stop case above. A Rust core fixture compares the fresh and reused stop states above. Once a path's durations have elapsed, the runtime continues sampling if its result differs from the requested goal. Further early stop, reconfiguration and Android-device lifecycle validation remain open.
