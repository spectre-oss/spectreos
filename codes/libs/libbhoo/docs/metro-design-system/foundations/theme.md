# Color, symbols and imagery

Resolve [theme roles](tokens.json) from the host preference, with dark as the preview default. Recompute the whole palette in one frame when the theme changes.

| Plane | Foreground | Application |
| --- | --- | --- |
| canvas | ink, secondary | Titles, text, timestamps |
| surface | ink, secondary | Flyouts, hover fill, empty fields |
| canvas or surface | accent | Links, active headings, checks, focus |
| accent | onAccent | Selected rows, default tiles, primary commands |
| canvas or surface | error | Error outline plus text and symbol |
| canvas or surface | disabled | Inactive label and outline, no hover |

Use line for essential boundaries. Target contrast ratios of 4.5 for text and 3 for meaningful edges against adjacent fill. For a user accent try black and white ink on the fill, then independently test accent text against both planes. Fall back to the theme pair if either use fails. In forced colors map to host window, text, highlight, highlight text and gray text. Preserve checkmarks and double outlines. Suppress decorative images.

Draw original single-color icons in a 24 square with 2-unit strokes, 2 inset and simple silhouettes. Center optically inside the hit area. Enclose app-bar symbols in a 40 circle with a 2 stroke. Mirror Back and Forward with reading direction. Keep clocks, media transport and brand artwork stable. Pair unfamiliar symbols with visible labels. Hide decorative duplicates from accessibility APIs.

Fit photographs by covering the allotted rectangle around the subject. Contain diagrams and logos without cropping. Put overlaid text on an opaque plate using the same tested pairs. Preserve the measured slot on load failure and show initials or a meaningful fallback.

## Platform evidence and reconciled deltas

- **Historical palettes & accents:** WP7 v2.0 shipped 10 standard accents (`METRO BLUE #1BA1E2`, `NEW PINK #E671B8` vs `NEW MAGENTA #FF0097` resolved via PDF text/bitmap check) plus 1 OEM swatch across Dark (`#000000`) and Light (`#FFFFFF`) themes (WP7 principles & themes); WP8 expanded to 20 accents (preserving the documented Pink RGB/Hex source discrepancy in WP8 scaling & themes). High-contrast accessibility rules appear in accessible apps and thumbnails.
- **Icons & licensing boundary:** Windows 8.1 relies on Private Use Area glyphs in `Segoe UI Symbol` (`14 pt` AppBar, `16/20/42 pt` Back buttons, zero-width layering, prohibited in Live Tiles; Segoe UI Symbol icons). Because `Segoe UI Symbol` is proprietary, Bhoo prohibits bundling it or relying on PUA fallback ([LICENSES.md](../LICENSES.md)) and specifies original `24`-unit (`2`-stroke, `40`-circle AppBar) icons alongside WCAG-verified accents (`#59C7FF` dark, `#00649A` light; [tokens.json](tokens.json)).
