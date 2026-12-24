# Tiles, badges and notifications

Use a tile for a durable destination with a useful summary. The full rectangle is one launch target. A card inside a page can instead group several independent actions. Give those separate targets and leave the container inert.

## Start grid

Choose two square tracks on compact screens, four at medium and six at wide widths. With inner width W, track count n and gap 12, unit = (W − 12 × (n − 1)) / n. Reduce n until a unit fits 120 or only one remains. A square spans one unit. Wide spans two plus the intervening gap. Large spans two in each axis. Fall back to square when needed. Place in reading order without reordering to fill holes.

Use 12 inner padding. Place a 40 symbol or lead value near the start, app caption at bottom start and badge at top end. Keep these slots disjoint. Drop preview lines before identity. Use accent and onAccent or an image with an opaque caption strip.

## Updates

- Store destination ID, content revision, timestamp, expiry and sensitivity. A secondary tile points directly at a user-chosen entity. Provide Pin and Unpin through its menu.
- Start with a static identity. Replace only with a newer complete payload. On expiry, sign-out or restricted visibility remove private preview and count. A missing destination opens its parent with an explanation.
- For rotating content allow at least 8 seconds per summary, pause on focus and suspend offscreen. With reduced motion show the latest summary. Keep the accessible name stable and summarize changes in the description.
- Hide zero. Show 1–99 literally and 99+ above that, with the full localized count available to assistive technology. A status glyph needs a text equivalent. Badges have no independent tap.
- A toast announces a timely event with source, short message and optional action. Selecting opens the corresponding detail. Deduplicate by event ID. Respect host notification settings and retain actionable events in history.

**Check** a stale update after sign-out, a private lock-screen preview, badge overflow and launch after the pinned object is removed.

## Reference evidence

- **Windows 8.1:** Tiles & notifications, Tiles & badges, Secondary tiles, Lock screen (Phone), Toast notifications, Periodic, Push, Raw, and Scheduled.
- **Companion editions & implementations:** WP7 Tiles & Push, WP8 Flip/Cycle/Iconic Tiles & Lock Screen, Win8 Tiles, and Web launchers & MetroUI tiles.
- **Reconciled deltas:** WP7 allowed only user-pinned `173×173 px` primary tiles; WP8 added Flip/Cycle/Iconic templates (`159/336/691 px`) and `70×110`/`130×202` Iconic glyphs; Windows 8.1 Store defined `70/150/310 px` manifest assets, `3`-day default expiry, and `99+` badge cap (`>=50` glyph rule). Bhoo uses responsive `120+` Start tracks, hides `0`, and pauses rotation on focus/reduced motion.
