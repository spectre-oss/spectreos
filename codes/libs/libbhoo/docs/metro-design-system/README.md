# Metro design system for Bhoo

A proposed specification for building a Metro interface across phone, tablet and desktop. It combines Windows Phone's type-led pages, pivots and command bars with Windows 8's grouped collections and semantic zoom. The specification includes both implemented patterns and design guidance. See [Composing Metro apps in Rust](patterns/rust-apps.md) for executable examples and the available APIs.
[Live tiles on Windows Phone](patterns/live-tiles.md) covers Flip, Cycle, Iconic and the People mosaic with Rust examples and footage timestamps.

Start with the task. For scanning messages use a list with pivots. For discovering music use a panorama. For returning to a favorite artist use a tile. The [worked screens](patterns/screens.md) trace these choices through layout, navigation and failure.

## Foundations

| Guide | Decisions |
| --- | --- |
| [Tokens](foundations/tokens.json) | Canonical Bhoo values for spacing, controls, type, palettes and animation |
| [Layout and shape](foundations/layout.md) | Grid math, reading edges, safe areas and layering |
| [Typography](foundations/typography.md) | Hierarchy, fallback, scaling and language |
| [Theme and icons](foundations/theme.md) | Contrast pairs, custom accents, symbols and imagery |
| [Interaction](foundations/interaction.md) | State precedence, gestures, keyboard and accessibility |
| [Motion](foundations/motion.md) | Timelines, curves, cancellation and reduced motion |

## Component library

| Task | Specifications |
| --- | --- |
| Invoke | [Buttons, links, app bars and toolbars](components/buttons.md) |
| Navigate | [Frames, panorama, pivot, tabs and adaptive navigation](components/navigation.md) |
| Choose | [Checks, switches, segments, ratings and sliders](components/selection.md) |
| Enter | [Fields, search and suggestions](components/fields.md) |
| Pick | [Lists, dates, times, colors and files](components/pickers.md) |
| Browse | [Lists, grids, trees, tables, scrolling and semantic zoom](components/collections.md) |
| Launch | [Tiles, badges and notifications](components/tiles.md) |
| Decide | [Menus, flyouts, dialogs and sheets](components/overlays.md) |
| Track work | [Progress, feedback and recovery](components/feedback.md) |
| Compose | [Containers, media, clocks and ink](components/media.md) |

Use the [family crosswalk](components/README.md) to start from an existing Bhoo component. Apply shared foundations first, then the family rules and finally the screen composition. Component measurements extend the shared tokens. Accessibility and host constraints take priority over historical appearance.

## Provenance

[Source notes](SOURCES.md) distinguish archived platform guidance from Bhoo decisions. See [licenses and attribution](LICENSES.md) before importing any assets.
