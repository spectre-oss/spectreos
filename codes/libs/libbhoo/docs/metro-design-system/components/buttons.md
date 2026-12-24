# Buttons, links and commands

Use a button to do work, a link to visit a destination and a toggle to keep a binary choice. Give each command an ID, verb label, optional symbol and shortcut, enabled predicate and handler. Share that command between toolbar, menu and keyboard.

| Variant | Anatomy and measurements | State |
| --- | --- | --- |
| Standard | Square rectangle, 2 ink border, 16 horizontal and 10 vertical padding inside border, centered command text | Canvas at rest, ink fill and canvas text on press |
| Primary | Same box, one per decision group | Accent fill and onAccent label, invert on press |
| Icon | 24 symbol centered in 48 target | Accessible verb, tooltip on focus and hover |
| Toggle | Standard with 24 check slot and 8 gap | Expose pressed, keep check visible during activation |
| Split | Standard plus separate 48 disclosure with divider | Main runs default, arrow or Alt+Down opens options |
| Link | Body text with underline and accent | Enter follows, expose destination and visited state where available |

Minimum standard width 96. For one line height = max(48, line height + 24). Add icon width plus 8 for a leading icon. Grow for wrapped text. In a group use equal widths when possible and 8 gaps. Stack in reading order when labels no longer fit. Keep destructive choices explicit and separate from the safe default.

On activation follow [input rules](../foundations/interaction.md). For asynchronous work retain the label and width, replace the icon with progress or add a status line, and expose busy. On failure restore enabled state, describe recovery and keep focus. On success move focus only if the action changed context.

## Application bar and toolbars

Dock a compact bar to the bottom above safe insets. Use a surface strip at least 64 high. Center up to four primary circle commands with 8 gaps and reserve a trailing 48 ellipsis for overflow or labels. Move least-used actions into overflow until all fit. Keep order stable during selection changes. Expanding reveals caption labels and a vertical menu above the strip. Back collapses it first. A contextual bar shows selection count and Done. On wide pages place labeled commands in the header, preserving IDs and shortcuts.

**Check** a 320-wide bar with five commands, double-size labels and keyboard focus on a command that moves into overflow. Move focus to More and restore it to that item when opened. A canceled press must never invoke it.

## Reference evidence

- **Windows 8.1:** Buttons, Back buttons, Links, App bars, Edge UI animations, Pointer click animations, and Segoe UI Symbol icons.
- **Companion editions:** WP7 App Bar & controls (`72 px` bar, `48×48` icons, `<=4` icons + `5` menu items), WP8 controls & navigation, and Win8 App Bars.
- **Reconciled deltas:** Windows 8.1 Store app bars show up to `22` reduced / `13` full buttons at `1366 px` (`5` / `3` at `320 px`) and auto-hide labels at `<=10`, whereas WP7–8 `ApplicationBar` caps at `4` circular icons plus `5` menu rows; Bhoo adopts Phone's compact `<=4` primary circle actions plus `More`, transitioning to header commands on wide viewports.
