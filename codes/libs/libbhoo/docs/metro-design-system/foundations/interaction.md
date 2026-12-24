# Input, state and accessibility

Each control needs a stable ID, role, localized name, enabled state, value or selection when applicable, available actions and focus bounds. Keep one semantic node per action. Include descriptions for errors and shortcuts. Match focus order to reading order. Route independent row actions to separate sibling targets.

## State resolution

1. Resolve rest, selected or checked appearance. Persist check or position independently of color.
2. Disabled blocks invocation and clears capture. Read-only fields retain focus, selection and copy. Busy blocks duplicate commits but keeps focus and exposes progress.
3. Hover on an unselected target uses surface and a line border. Press overrides hover with inverted ink and canvas, retaining the selection mark. Restore the underlying state on cancellation.
4. Draw error text and symbol independently. For keyboard or assistive focus draw a 2-unit ink ring outside a 2-unit canvas gap even during press. Reserve 4 units around clipped targets or draw the ring inside with a contrasting backing.

## Event sequence

- On primary down inside a target, arm one pointer and show press. Disarm outside and rearm on reentry until a gesture wins. Commit once on matching release inside. Cancel on capture loss, disable, route change or system cancel.
- After 8 units of movement the dominant scroll axis wins and cancels tap. Prefer vertical on ties. A thumb owns its axis when grabbed. Hold for 500 ms without crossing slop opens available context actions and consumes release. Secondary click and Shift+F10 open the same menu.
- Tab and Shift+Tab traverse stops. A composite uses one stop and arrows within it. Home and End reach boundaries. Mirror horizontal movement in RTL. Space activates buttons on release, Enter on first down. Consume handled keys and suppress repeats for discrete actions. Preserve normal editing and IME behavior in fields.
- Back or Escape closes the innermost open surface first, then exits selection, then pops a page. Restore the opener or nearest surviving sibling. At root defer to the host. Announce results once, never on every animation frame.

Test touch and keyboard independently. Every swipe, drag, hold and pinch needs a visible or menu alternative. Keep all interactive targets at least 48 square, including labels. Use an explicit focus trap only for modal scopes.

## Platform evidence and reconciled deltas

- **Targeting & gestures:** WP7 set `9 mm` (`34 px`) ideal / `7 mm` (`26 px`) floor / `2 mm` (`8 px`) spacing (WP7 touch & gestures); Windows 8.1 expresses the same physical targets at `135 PPI 1×` (`9 mm = 48 px`, `7 mm` min, `2 mm` pad, `<2.7 mm` / `<=0.1 s` tap vs drag; targeting, touch interactions, cross-slide, panning, optical zoom, rotation, visual feedback).
- **Accessibility, keyboard & hardware Back:** Source 86 defines UI Automation / `LiveSetting`, `<=3/s` flash caps, and explicit visual-state differences between Store and Phone controls (accessible apps, buttons), while WP7–8 define the hardware Back/Start/Search keys (WP7 hardware keys). Bhoo unifies these into the `48`-unit minimum target, `8`-unit slop, `500 ms` hold, `2`-unit focus ring (note current Bhoo runtime `Frame::focus_ring` requires `high_contrast == true`, tracked in bhoo-gap-analysis.md), and mandatory keyboard parity.
