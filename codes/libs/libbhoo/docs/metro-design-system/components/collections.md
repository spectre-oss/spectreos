# Lists, grids and structured data

A collection owns stable keys, order, focused key, selection set, visible anchor and loading state. Keep focus and selection separate. A tap opens a destination in browse mode and toggles a check in selection mode. Provide Select in the bar. Space toggles a focused selectable item, Shift extends from the selection anchor, Done exits. Announce count and scope for Select all.

| Family | Layout and behavior |
| --- | --- |
| List | Minimum 56 for one line, 80 for two. Optional 40 image, 12 gap, lead name, body detail, trailing caption. Align text across rows. Separate row commands from activation. |
| Grouped index | Sticky section labels open a group directory. Keep headings associated with rows and clear of focused content. |
| Grid and gallery | Fit as many equal tracks of minimum 144 with 12 gaps as possible, at least one. Keep reading order across rows. Arrows move spatially. Open images in an inspectable viewer. |
| Reorder | Grab a labeled handle. Show insertion line, scroll near edges and retain focus by key. Offer Move before/after. Escape rolls back. Announce new position. |
| Tree | Indent 24 per level. Toward children expands or enters, opposite collapses or visits parent. Expose depth and expanded state. Retry a failed branch inline. |
| Accordion | A 56 header button toggles its associated region. Move descendant focus to the header before collapsing. Declare single or multiple expansion. |
| Table | Sticky 56 header, 48 minimum rows, trailing-aligned numbers. Associate cells with headers. Sort button cycles ascending, descending and source order. Announce sort and keep stable ties. Move secondary columns to row detail on narrow screens. |

## Semantic zoom

For long grouped sets show a directory of group labels instead of shrinking rows. Pinch inward, Ctrl+wheel down or use a labeled Groups command. Focus the group containing the first visible item. Select a group to restore detail with its first row visible. Escape restores the original anchor. Mark empty groups unavailable. Keep filters and selections across both levels. Optical zoom changes magnification only.

## Scrolling and virtualization

Use one primary axis. Map scrollbar thumb length to visible fraction with a 24 minimum and a 48 hit strip. Track click pages, wheel scrolls, Page keys move one viewport minus one row. Pass unused travel to a parent at boundaries. Stop inertia on new contact.

Render the visible range plus one viewport each side. Recycle by key, clearing old images, subscriptions and flags. Pin the focused or edited row. Correct estimated sizes relative to the first visible key and pixel offset. Expose logical positions and total when known. A failed next page leaves existing items usable with an inline retry.

**Check** sorting during selection, deleting the focused last row, zooming into a filtered group and loading images above the viewport without a jump.

## Reference evidence

- **Windows 8.1:** List & GridView, Semantic zoom, Scroll bars, Cross-slide (`20/60/80 px` thresholds, `90°` cone), Panning, Drag animations, and Add/delete & reposition.
- **Companion editions & implementations:** Win8 collections & SemanticZoom, WP8 LongListSelector, and WinJS ListView.
- **Reconciled deltas:** Source 86 requires `<=3` zoomed-out Semantic Zoom pages and prohibits item borders on zoomed-out tiles, while leaving keyboard/tree/table patterns largely unspecified; Bhoo retains Semantic Zoom's two-level navigation alongside accessible keyboard parity, virtualized scrollbars, trees, and sort tables.
