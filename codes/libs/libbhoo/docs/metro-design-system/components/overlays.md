# Menus, flyouts and dialogs

Measure inside the safe viewport with 16 edge clearance. Prefer below and aligned to the anchor's leading edge, flip above if needed, then constrain height and scroll. Dismiss when the anchor disappears. A transient surface uses surface fill and a 2 line outline. Consume dismissing taps to avoid activating underlying content.

| Surface | Contents and interaction |
| --- | --- |
| Menu | Minimum 200 wide where possible. Rows at least 48 with 24 check/icon slot, label and trailing shortcut. Up/Down, Home/End and type-ahead move focus. Enter invokes once. Escape closes one level. |
| Context menu | Anchor to the item or pointer. Preserve multi-selection if the target belongs to it. Otherwise target the new item. Show the same actions from More. |
| Command palette | Center a search field above ranked commands, max width 640. Keep input focus and announce highlighted match. Enter runs it. Preserve disabled reasons. |
| Flyout or popover | Up to 360 wide, 16 padding. Keep related options near the invoking control. Commit immediate settings on change. Outside click closes. |
| Tooltip and key hint | Show after 500 ms hover or on keyboard focus. Associate as description. Escape hides. No interactive children. Keep essential instructions visible elsewhere. |
| Dialog | Compact full-width band or centered wide panel up to 480, 24 padding, section title, body, explicit actions. Scroll long body with actions reachable. |
| Sheet | Bottom for compact choices, trailing 360 pane for wide inspectors. Give modal sheets a close command and scrim. Persistent panes resize the body and remain in ordinary focus order. |

Modal surfaces block background input and hide underlying semantics. Announce title and description. Initially focus the first useful field or safest action. Trap Tab within the scope. Map Back to Cancel and require explicit confirmation for destructive actions. Keep a failed commit open with inline recovery. Restore focus on dismissal.

**Check** an anchor near each screen corner, nested submenu Escape, a software keyboard covering a dialog and removal of the opener.

## Reference evidence

- **Windows 8.1:** Flyouts, Context menus (`6`-command cap, `~50`-char truncation), Message dialogs, Tooltips, App settings flyouts (`346/646 px`), Pop-up UI animations (forbids pop-up animation on dialogs), and Visual feedback.
- **Companion editions:** WP7 PushButton dialog order and Win8 Charms & Flyouts.
- **Reconciled deltas:** Source 86 p. 117 forbids question phrasing and `Cancel` buttons in confirmation flyouts (despite p. 113–114 sample images) and p. 158 shows a green device-consent exception to p. 160's white dialog rule; Bhoo adopts explicit-verb dialogs, `360` flyout / `480` dialog caps, and `500 ms` tooltip timing.
