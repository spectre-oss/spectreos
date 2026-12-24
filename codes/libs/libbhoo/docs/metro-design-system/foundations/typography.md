# Typography and language

Read each type tuple in [tokens](tokens.json) as size, line height and weight. Try installed Segoe WP, Segoe UI, system sans, then script-appropriate fallback per shaped run. Use regular when light is missing. Preserve native tracking and kerning. Never synthesize narrow letters to fit.

| Role | Size / line | Weight | Use |
| --- | --- | --- | --- |
| Display | 64 / 76 | 300 | One panorama identity spanning sections |
| Title | 40 / 48 | 300 | Page or active pivot heading |
| Section | 28 / 36 | 400 | Group link or sibling pivot |
| Lead | 22 / 28 | 400 | Item name, tile value |
| Body | 18 / 24 | 400 | Reading, input, secondary row |
| Command | 18 / 24 | 600 | Button, selected option |
| Caption | 14 / 20 | 400 | Timestamp, app name, icon label |

Scale size and line box together. Shape before wrapping and expand for tall scripts. Align mixed roles on their first baseline. Use a readable measure near 65 characters for prose. At double scale allow the command bar to grow, stack actions and wrap titles. Clip only an intentional preview of the next section. Give truncated metadata a full accessible value and an inspectable detail view.

Use sentence case and familiar verbs. Keep names and locale casing intact. A historical lowercase heading is optional editorial styling in a supported locale. Avoid forced case transforms. Use “Save draft” and “Discard draft” for choices. For errors state the problem and recovery, e.g. “Couldn’t sync. Connect to a network and try again.” Localize plurals, dates and number formatting. Isolate bidirectional user strings.

## Platform evidence and reconciled deltas

- **Source 86 & Phone type systems:** Windows 8.1 documents a 4-step Store `pt` ramp (`42/20/11/9 pt`, `Light >=20pt`, `Semilight >=11pt`), a 14-row script-to-font fallback matrix, OpenType features (`kern`, `dlig`, `ss20`, `ss01`, `onum`, `c2sc`), and `Cambria`/`Calibri` editorial rules (typography, fonts, label / text block). Windows Phone 7–8 defined `Segoe WP` (`>=15 pt` body floor; `18.667–186.667 px` WP8 ramp) and `>=40%` localization expansion buffers (WP7 typography & writing, WP8 scaling & themes, globalization & localization).
- **Bhoo decision:** Because Source 86 omits line heights and Phone `ep` conversions, Bhoo standardizes logical size/line/weight tuples (`64/76` down to `14/20`) in [tokens.json](tokens.json), relies on host `Segoe WP` / `Segoe UI` / system sans fallback without bundling proprietary Microsoft fonts, and adopts WP7's imperative writing rules.
