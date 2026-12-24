# Pickers and system choosers

A picker begins as a labeled 48 field with formatted value and disclosure. Open a bounded list for short choices or a full compact page for long sets. On wide screens anchor to the field. Focus the selected value or first enabled choice. Restore focus on close.

- **Select and list picker.** Show one 48 row per value with a trailing check. Support type-ahead and Home/End. Single selection commits on tap or Enter. Multiple selection uses checkboxes, Apply and Cancel.
- **Date.** Use locale-ordered day, month and year columns with one highlighted center row and two neighbors each side. Snap after scrolling. Arrows step and direct entry replaces a part. Clamp day after changing month or year. A wide calendar uses seven columns, locale week start, arrow day movement and Page keys for months. Mark today separately from selection.
- **Date range.** Label start and end. First choice starts a draft, second sets the inclusive end. Mark both endpoints plus the interval. Explain an earlier end or unavailable date and block Apply until valid.
- **Time.** Use hour and minute columns with locale hour cycle and a period column when needed. Respect configured increments. For zoned appointments show the zone and ask which occurrence to use for repeated local times. Explain unavailable times.
- **Color.** Present named swatches with a check and editable hex value. Preview on both planes using [contrast rules](../foundations/theme.md). Preserve the previous color on invalid input.
- **File.** Invoke the native chooser with type and multiplicity constraints. Retain the old selection on cancel. Show chosen names, report permission failure and offer reopening.

Except for immediate single choice, edits update a draft. Apply emits one value. Escape or Back discards the draft. Disable unavailable choices with a reason.

**Check** February 29 across a year change, empty option sets, reversed ranges and dismissal while a column is moving.

## Reference evidence

- **Windows 8.1:** Date pickers (`<=200`-year range), Time pickers, Drop-down lists (`<5` items -> radio/check, `27 px` padding), List boxes, File pickers, and File picker contracts.
- **Companion editions:** WP7 toolkit pickers note and WP8 controls.
- **Reconciled deltas:** Source 86 documents Store inline combo boxes for Date/Time while omitting Phone spinning-wheel pickers and date-range/color pickers; Bhoo pairs Phone-style looping columns on compact widths with wide calendar grids and native file choosers.
