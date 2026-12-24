# Selection and range controls

Use a minimum 48 row with a 24 mark and 12 label gap. Include the label in the target. Expose the real value even if a formatted label abbreviates it.

| Control | Drawing and state | Operation |
| --- | --- | --- |
| Checkbox | 24 square with a 2-unit inset outline when empty. Use an accent fill with a contrasting vector tick or mixed dash when selected. | Space toggles. A mixed parent selects all enabled children first. Recompute after each change. |
| Radio group | 24 circle and centered 12 dot | One named set. Arrows focus and select the next enabled value. Space selects without clearing. |
| Switch | 52 × 24 outlined track, 16 square thumb inset 4, explicit On/Off | Tap or Space applies immediately. Drag past midpoint to change. Revert and announce on save failure. |
| Segments | Adjacent outlined commands with a shared edge and selected check | Radios for exclusive mode, independent toggles for multiple. Wrap as a labeled list if crowded. |
| Chip | Flat rectangular filter label with a check or separate remove action | Toggle filters in place. Delete removes a removable token and focuses the next or previous token. |
| Rating | Five 24 symbols in individual targets plus numeric value | Use a radio set with an explicit Clear choice for optional ratings. Read-only exposes a single summary. |

## Sliders

Place a 4 track under a 16 × 28 thumb centered in a 48 target. Color the completed span accent. Show label and formatted value above. Map the leading and trailing thumb centers to min and max. Clamp the pointer fraction to [0,1], interpolate, round to nearest step relative to min and clamp again. A zero span is read-only. Arrows change one step, Page keys ten, Home and End reach bounds. Offer numeric entry for precision.

For a range, label thumbs Lower and Upper. Tab stops follow value order. Clamp at the other thumb. At overlap choose the last focused thumb and allow keyboard selection of either. Emit previews during drag and one commit on release. Cancel restores the starting pair.

**Check** mixed selection with disabled children, a rejected switch change, overlapping thumbs and a reversed horizontal axis.

## Reference evidence

- **Windows 8.1:** Check boxes, Radio buttons (`23 px` circle / `17 px` gap / `40 px` pitch), Toggle switches, Sliders (`>=4` values threshold, LTR media-seek rule), The rating control (HTML-only `WinJS`), and List boxes.
- **Companion editions:** WP7 App Bar & controls (plus pre-release RadioButton fix) and Win8 controls.
- **Reconciled deltas:** Source 86 renders Store vs Phone checkboxes and radio buttons differently (filled gray vs outlined rest checkbox; white vs accent pressed state) and lacks an XAML rating or range slider; Bhoo unifies selection visuals, adds range sliders/chips/segments, and enforces `48`-unit targets.
