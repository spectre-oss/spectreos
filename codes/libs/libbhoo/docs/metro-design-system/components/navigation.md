# Navigation and page structure

A frame owns a stack of route, arguments, selected IDs, focus ID and scroll anchor. Each page supplies an app caption, title, action set and scrollable body. Reserve host status and navigation insets once. Push on drill-in, replace for equivalent filters and rebuild a parent path on deep link. Persist meaningful drafts before suspension.

## Panorama or hub

Use a panorama to sample distinct destinations, such as recent albums, artists and recommendations. Place one display title across a continuous horizontal canvas. Each section has a section heading link, preview rows and a route to the complete set. At compact width give each section the inner page width minus 32, then a 12 gap to hint at the next section. Snap to leading edges. On wide screens show multiple sections. Supply previous and next commands and a list of sections. Keep the final section bounded.

## Pivot and tabs

Use a pivot for peer views of one subject, such as All and Unread. Place a title-sized active label and secondary inactive headings on a shared baseline with 24 spacing. Show one full-width panel. Scroll the active heading into view. Expose a tab list, selected tab and associated panel. Arrow keys move focus, Enter selects. Tap a heading or swipe over the panel. Advance one view after a quarter-width drag or a flick over 600 units/s in the release direction, otherwise return. Stop at endpoints. Save each panel's scroll position. Ordinary tabs use command text and a 2-unit selection underline for denser contexts.

Avoid a horizontal carousel inside either swipe surface. Loading a new panel shows its own progress and retry. A late response cannot replace a different selected view.

## Desktop adaptations

- A navigation bar uses up to five labeled peer destinations. Move additional destinations to a menu. Switch to a leading 80 rail or 280 expanded list when room permits. A compact drawer is a modal leading sheet. Expose current destination and close after selection.
- Breadcrumbs link ancestors with directional separators. Keep current text inert and collapse middle ancestors into a menu first.
- A stepper shows numbered stages and current/total. Back preserves input. Next validates the stage and focuses the first error. Completed stages remain reachable.
- Pagination uses Previous, current page and Next with disabled endpoints. A paginator adds page size and result range. Preserve the first visible item when resizing the page.

**Check** that changing a pivot three times creates no extra Back entries and returning from detail restores the correct panel, focus and offset.

## Reference evidence

- **Windows 8.1:** Store Hub, Phone Hub, Pivots (Phone), Back buttons, Page transitions, and Launch, suspend & resume.
- **Companion editions & implementations:** WP7 Panorama & Pivot, WP7 hardware Back, WP8 controls & navigation, Win8 collections & nav, WinJS & Winstrap, and Flutter & Launchers (`wp_pivot_flutter`).
- **Reconciled deltas:** WP7/WP8/Phone 8.1 `Pivot` wraps cyclically at endpoints (`<=4–5` items, `1–2` word headers), whereas Bhoo stops at endpoints to support predictable keyboard/swipe boundaries; desktop navigation rail, breadcrumbs, stepper, and pagination are Bhoo cross-platform extensions beyond Source 86.
