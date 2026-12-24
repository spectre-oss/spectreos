# Motion choreography

Use [duration and curve tokens](tokens.json) in milliseconds and cubic Bézier control points. Interpolate from the sampled visual state to the new endpoint. Positive x points toward the trailing edge. Anchor transforms to the leading edge unless specified. The destination owns input as soon as navigation commits. Outgoing pixels cannot receive events.

| Trigger | Start → finish | Time and curve |
| --- | --- | --- |
| Down | Center scale 1 → 0.98 and immediate inversion | press, move |
| Release or cancel | Current scale → 1 | settle, in |
| Forward | Old x 0 → −24 and opacity 1 → 0, new x 48 → 0 and opacity 0 → 1 | Concurrent exit/out and enter/in |
| Back | Old x 0 → 48, restored x −24 → 0, same fades | exit/out and enter/in |
| Pivot | Track finger exactly, adjacent pane one width away | settle/move to chosen page |
| Panorama | Content follows drag, optional background at 0.25 × travel | settle/move |
| Menu or app-bar expansion | Reveal height from anchor, opacity 0 → 1 | settle/in, close exit/out |
| Dialog | Center scale 0.96 → 1, fade scrim to 50% black | enter/in, close exit/out |
| Semantic zoom | Crossfade detail scale 1 → 0.85 and overview 1.15 → 1 around group | enter/move, reverse to return |
| Switch or disclosure | Translate thumb or reveal measured body height | settle/move |

## Tile launch

For a shell launch only, rotate unchosen visible tiles from 0 to −70 degrees about their vertical leading edge while fading out over 120 ms. Delay each by 24 ms times its distance in rows from the chosen row, capped at three rows. At 120 ms turn the chosen tile away over 120 ms. Fade the destination in from 120 to 320 ms. Use a simple fade on renderers without perspective. Avoid stacking a page slide on this sequence.

## Interruptions and alternatives

Retarget from the current transform on reversal. Cancel stale completion callbacks by transition ID. Commit final geometry before painting the first frame and animate clipped layers. A resize snaps to the committed destination. Use elapsed time independent of refresh rate. With reduced motion remove transforms, loops, stagger and delays, update instantly and show a static working label. Keep direct manipulation under the pointer. Test reversal at half duration and verify one focused destination with no residual transforms.

## Platform evidence and reconciled deltas

- **Source 86 animation library (`pp. 11–24`):** Windows 8.1 defines ten named choreography families as platform presets while omitting numeric durations, easing Béziers, mid-flight reversal, and reduced-motion fallbacks (animation overview, add/delete, content transition, drag, edge UI, fade, page transition, pointer click, reposition, pop-up UI, swipe).
- **Resolved deltas:**
  - *Page transitions:* Source 86 p. 18 uses `100 px` wide offsets across `2–5` regions (with prose vs p. 19 diagram order tension); Bhoo uses unified `48`/`-24` offsets and `24 ms` stagger.
  - *Drag / Swipe / Pop-up:* Source 86 specifies `20 TIPs` (`40 px` visual) drag lift, `15 px` / `23 px` swipe distances, `50 px` pop-up offset, and *fade* (never pop-up) for dialogs; Bhoo standardizes `8`-unit slop and `0.96 -> 1` dialog scale + `50%` scrim fade.
  - *Phone 7/8 choreography:* Tile-flip launch, Turnstile, Continuum, Swivel, and `<=300 ms` navigation budgets come from WP7 navigation and Source 118; Bhoo `tokens.json` (`80/120/160/240/320 ms` + cubic Béziers) maps onto Bhoo's analytical `Easing::Cubic` solver in bhoo-gap-analysis.md.
