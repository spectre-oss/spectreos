# Content, media and layout primitives

| Primitive | Contract |
| --- | --- |
| Box and content presenter | Measure child inside padding, align to logical start by default. A presenter chooses a template by content type and forwards semantics once. |
| Stack and grid | Stack in source order with 8 gap. In grids measure fixed and intrinsic tracks first, then divide remaining space by weight. Wrap or scroll overflow explicitly. |
| Canvas and spacer | Absolute coordinates suit diagrams with an equivalent reading order. An empty spacer consumes layout space only. |
| Split view | 2 line divider with 48 grab area. Drag or use arrows in 8 steps, Home/End for limits. Expose separator value. Persist ratio and collapse to navigation when minima fail. |
| Avatar and group | 40 square portrait or initials. Group up to four with 8 gaps and a labeled remaining count that opens the member list. |
| Carousel and flipper | One active item, position/total and Previous/Next. Keep focus on the command. Pause automatic advance on interaction and provide Stop. Hide offscreen items from traversal. |
| Image viewer | Contain at rest, zoom about pointer, clamp pan to image edges. Provide Zoom in, Zoom out and Fit. Preserve focal point on resize. |
| Video and audio | Preserve aspect ratio. Provide Play/Pause, elapsed and total time, seek slider, volume, captions and fullscreen exit. Keep controls visible during focus and buffering. Restore position after interruption. |
| Clock and timer | Format using host locale. Derive elapsed time from a monotonic clock. Announce completion once and avoid reading every tick. |
| Ink panel | Capture strokes in content coordinates. Preview under pointer, discard canceled stroke and allow Undo. Offer typed input for text tasks and a description for drawings. |

**Check** keyboard resizing at both bounds, unavailable media, missing portraits and a carousel with only one item.

## Reference evidence

- **Windows 8.1:** Flip view controls (`<10` / `10–25` / `>25` thresholds), Label / TextBlock, Maps, Web views, Audio-aware apps, Camera UI, Lens (Phone), Thumbnails, User names & account pictures (`96×96` / `448×448`), Optical zoom, and Rotation.
- **Companion editions:** WP7 InkPresenter & MediaElement and WP8 Lenses & background audio.
- **Reconciled deltas:** Source 86 recommends `<=25` items in `FlipView` (`5` visible dots on medium lists) and `448×448` large account portraits (`48/224` at `1.0×`); Bhoo standardizes `40`-square avatars, `2`-unit split dividers with `48` grab areas, and keyboard-accessible zoom/crop/playback controls.
