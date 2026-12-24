# Liquid Glass Slide to Confirm

## Scope and reference

`GlassSlideToConfirm` provides a draggable confirmation track in `libbhoo`. The local split playground compares its idle `xl` example with the pinned [Liquid Glass UI source](https://github.com/bilalgursen/liquid-glass/blob/bd3f6213581817b8f376e4183882c1b5e5683b1c/src/components/liquid-glass/glass-slide-to-confirm.tsx) and [demo](https://github.com/bilalgursen/liquid-glass/blob/bd3f6213581817b8f376e4183882c1b5e5683b1c/src/docs/demos/glass-slide-to-confirm-compact.tsx). Local reference: `context/liquid-glass/src/components/liquid-glass/glass-slide-to-confirm.tsx`. MIT, Copyright (c) 2026 Bilal Abdullah Gürşen; see [license](../liquid-glass/LICENSE).

## Behavior and visuals

The current state path is Idle → Dragging → Pending → Done. Releasing early resets to Idle. The `xl` split example uses a 256 × 96 track, 4 px thumb inset, 88 px round white idle thumb, dark chevron, 20 px dim label centered in the area to the right of the thumb, and a dark track well. A press starts on the thumb with 10 px horizontal tolerance. While held, the glass clears and the thumb swells by 12% on the press spring. Releasing without dragging restores the frosted disc. A cancelled gesture returns home. The API has compact, default, and extra-large sizes; `GlassSlideSize::ExtraLarge` is the upstream `xl` example. The local Rust source is `src/systems/liquid_glass/slide_to_confirm.rs`; the playground scene is `tools/liquid-glass-webxdc/src/lib.rs`.

Motion uses analytic springs for thumb travel and track collapse. Pending draws the left edge inward and shows a spinner. Done blends the glass lens tint into the fill color so its rim and shading remain visible and morphs the chevron into a check. On reset, the track opens before the thumb springs home. Reduced motion resolves spring movement immediately. The caller owns the state and can reset it after completion. Rendering is scoped to the supplied bounds; no background tasks survive removal.

## Validation and limits

`cargo check --manifest-path tools/liquid-glass-webxdc/Cargo.toml` passed on 2026-12-10. The existing interaction regression covers early release and completion. Visual pixel parity and upstream shimmer, flick, keyboard stepping, membrane swell, fill bridge, and exact spinner and success optics remain unverified or unimplemented; this geometry and idle color correction does not establish full parity.
