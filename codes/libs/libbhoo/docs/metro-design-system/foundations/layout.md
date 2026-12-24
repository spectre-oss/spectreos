# Grid, space and shape

Measure in logical units after safe insets. Multiply by display scale once at paint time. Round shared edges, then derive widths from those edges. Text scale is independent. All dimensions in the guide are minima unless explicitly capped.

| Available width | Columns | Outer margin | Gutter | Composition |
| --- | ---: | ---: | ---: | --- |
| Below 600 | 4 | 16 | 12 | One page, bottom commands |
| 600–1007 | 8 | 24 | 16 | One page with optional anchored flyout |
| 1008 and above | 12 | 48 | 24 | Four-column index, eight-column detail |

Column width = (width − 2 × margin − (columns − 1) × gutter) / columns. At 360 a pair of two-column tiles each occupies 158. At 1280 the four-column index occupies 378⅔ before rounding. Collapse a split if either pane cannot fit its minimum. Preserve selected ID and scroll anchor through resize.

Use one leading edge for title, section and row label. Leave 4 between label and helper, 8 between sibling controls, 12 inside rows, 16 between fields, 24 before sections and 32 after the page title. Let text and hit areas grow before compressing these spaces. A row stack can share boundaries if each row is at least 56 high with an inset 48 target.

Use square corners, solid planes and whitespace. Reserve circles for command enclosures and radio marks. A single-unit divider separates otherwise ambiguous groups. Paint canvas, content, sticky bars, transient flyout, modal scrim, dialog, then the active scope's focus indicator. Clip scrolling content at bar edges. Inset the viewport by actual measured bars and keyboard, including expanded labels.

## Platform evidence and reconciled deltas

- **Windows 8 vs. Windows 8.1 vs. Bhoo:** Windows 8 (`August 2012`) prescribed a `20×20 px` (`5×5 px`) unit grid with `120 px` left / `140 px` top margins and a fixed `320 px` Snapped view (Win8 principles, Win8 views & scaling). Windows 8.1 (`May 2014`) replaced Snapped view with continuous resize (`500 px` default minimum, `320 px` opt-in), Multi-Window, and `ProjectionManager`, pairing `100%/140%/180%` Store plateaus against `100%/140%/240%` Phone plateaus (layout & scaling, narrow layouts, scaling plateaus, multiple screens, multiple windows, projection manager).
- **Phone lineage:** WP7 used `24 px` left margins on `480×800` WVGA (WP7 typography, WP7 chrome); WP8 added `720p` (`1.5×`), `WXGA` (`1.6×`), and `1080p` (`2.25×` internal) (WP8 scaling).
- **Bhoo decision:** Bhoo replaces pixel/plateau switching with one continuous `4/8/12`-column responsive grid (`<600`, `600–1007`, `>=1008`) and collapses splits when pane minima fail. Historical Windows 8.1 form-grid spacing (`80 px` text/slider pitch, `70 px` switch, `30 px` edge clearance) is preserved separately in form layouts.
