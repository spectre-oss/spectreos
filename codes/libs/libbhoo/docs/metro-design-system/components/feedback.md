# Feedback and task status

| Situation | Presentation | Lifecycle |
| --- | --- | --- |
| Initial fetch | Preserve final row geometry with static surface placeholders | Hide placeholders from assistive technology. Mark the region busy. Replace in place. |
| Unknown work | Five 4-unit accent dots along a 4-high rail above content | After 200 ms travel leading to trailing in 1.6 s with 100 ms offsets, slowing near center. Stop on completion or invisibility. |
| Known work | 4-high rail, accent fraction and numeric status | Clamp to total. Announce major milestones and completion. Use unknown mode for a missing total. |
| Refresh | Keep data visible. Show progress at leading scroll boundary | Pull 72 at top and release or invoke Refresh. Coalesce concurrent requests. Preserve anchor and previous data on failure. |
| Brief confirmation | In-app message strip above commands with optional Undo | Show for 6 s, pause on hover/focus. Keep recovery accessible in history. Queue one at a time. |
| Persistent issue | Inline banner with symbol, explanation and action | Reserve layout space until resolved or dismissed. Use an alert announcement only for urgent changes. |
| Empty | Section heading, reason and relevant next action | Distinguish first use, filtered results and permission denial. Offer Create, Clear filters or access instructions respectively. |
| Failure | Local error plus Retry near affected area | Preserve edits and unaffected content. Retry only the failed operation. Escalate to a dialog when a decision blocks work. |

Expose a status region for ordinary outcomes and a progress role with bounds for measurable work. Keep focus on the initiating control unless it disappears. With reduced motion use a static status string in place of traveling dots.

**Check** instant success without a flash, repeated refresh while offline, cancellation at completion and a queued confirmation while Undo has focus.

## Reference evidence

- **Windows 8.1:** Progress controls (`10 px` gaps, `20×20` action button, `20/40/60 px` rings, `55 px` stack), App help, Instructional UI, Visual feedback (`0/200/~2000 ms` cues), Fade animations, and Connection usage.
- **Companion editions:** WP7 Status Bar & ProgressIndicator and WP8 ProgressBar.
- **Reconciled deltas:** Source 86 defines `3` ring+text tiers (`11/20/42 pt`) and Phone status-bar progress while omitting reduced-motion behavior; Bhoo replaces traveling indeterminate dots with a static status string under reduced motion and adds `6 s` Undo confirmation strips.
