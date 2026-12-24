# Composing screens

## Mail at 360 × 800

Assume safe insets have already been removed. The page starts at x = 16 with 328 usable width. Give the app caption 20 height after 16 top padding. After an 8 gap place the 48-high pivot heading. Leave 24 before the first row. The list begins at y = 116. The 64 bottom bar begins at y = 736, leaving 620 for seven full 80 rows and part of the next. Recalculate from measured heights when type changes.

- Use All and Unread pivots. A row contains sender, subject and time. Expose one summary and an Open action. Compose, Search and Select belong in the app bar. Put account settings in More.
- Select replaces Open with check behavior and changes commands to Archive, Delete and Done. Announce count. Archive removes selected IDs, focuses the nearest surviving row and offers Undo. Restore items by ID if the operation fails.
- Open pushes message detail. Back restores the pivot and top visible key. If opening marked the item read in Unread, restore its following sibling or the preceding one at the end. When no items remain show “You're all caught up” with All mail.
- At 1280 keep the list in the four-column index and show detail alongside it. Retain the same selected message when narrowing. Back from compact detail returns to the index.

## Music discovery

Use a panorama with Recent, Artists and Albums previews. Selecting Artists opens a grouped list. Groups opens the semantic directory. Choosing M returns to the M heading. Opening an artist pushes a detail page with Play and Pin. Pin creates a secondary tile targeting that artist ID. A missing album image keeps its slot. A removed artist leads to the parent collection with a short explanation.

## Settings and forms

Use immediate switches for preferences such as showing previews. Keep the switch busy while saving. Restore the previous value on failure. For edits that must succeed together, use a draft with Save and Cancel. Validate before leaving. Back with unsaved edits offers Keep editing and Discard changes. A canceled picker changes neither the draft nor the saved value.

## Specification checklist

When adding a family, link its Bhoo spec in the [crosswalk](../components/README.md) and write down the following in its chapter.

1. State the task, alternatives and supported variants. Define slots, minimum measurements, token roles and overflow priority.
2. Identify controlled values, transient state, events and ownership. Trace pointer, keyboard, screen reader and cancellation paths.
3. Describe resting, focused, pressed, selected, disabled, busy, invalid and empty states where applicable. Include simultaneous states.
4. Choose entry, exit, interruption and reduced-motion behavior. Specify focus after dismissal or removal.
5. Exercise widths 320, 599, 600, 1007, 1008 and 1280, both themes, forced colors, RTL and doubled type. Verify reading order, no hidden actions, unique commits and restored state.
6. Attribute historical evidence in [source notes](../SOURCES.md) or label the choice as a Bhoo extension.

## Reference evidence for worked screens

- **Mail (`360 × 800` & `1280`):** Pivots (Phone), App bars, List & GridView, Cross-slide, Multiple screen sizes, and WP7 navigation.
- **Music discovery:** Phone Hub, Store Hub, Semantic zoom, Secondary tiles, and WP8 controls & navigation.
- **Settings and forms:** App settings, Form layouts, Toggle switches, Launch, suspend & resume, and Bhoo gap analysis.
