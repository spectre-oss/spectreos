# Bhoo family crosswalk

[Compose phone controls in Rust](rust-phone.md)

One row per [library specification](../../components/README.md) (`163` entries), tracked alongside `34` Metro-only patterns in the verified component coverage ledger (`197` rows total) and Bhoo gap analysis. These are design destinations, not API parity claims. For Android adapters preserve the data model and host behavior described in the linked specification. For Metro-specific controls start with [navigation](navigation.md), [semantic zoom](collections.md), [tiles](tiles.md), and the [Metro-only patterns](#metro-only-patterns) below.

| Library specification | Metro chapter | Treatment |
| --- | --- | --- |
| [alert](../../components/alert.md) | [feedback](feedback.md) | Use family contract |
| [android-absolute-layout](../../components/android-absolute-layout.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-action-menu-view](../../components/android-action-menu-view.md) | [buttons](buttons.md) | Adapt behavior and apply Metro visuals |
| [android-adapter-view-flipper](../../components/android-adapter-view-flipper.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-analogclock](../../components/android-analogclock.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-autocomplete](../../components/android-autocomplete.md) | [fields](fields.md) | Adapt behavior and apply Metro visuals |
| [android-button](../../components/android-button.md) | [buttons](buttons.md) | Adapt behavior and apply Metro visuals |
| [android-calendar-view](../../components/android-calendar-view.md) | [pickers](pickers.md) | Adapt behavior and apply Metro visuals |
| [android-checkbox](../../components/android-checkbox.md) | [selection](selection.md) | Adapt behavior and apply Metro visuals |
| [android-checked-textview](../../components/android-checked-textview.md) | [selection](selection.md) | Adapt behavior and apply Metro visuals |
| [android-chronometer](../../components/android-chronometer.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-constraint-layout](../../components/android-constraint-layout.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-date-picker](../../components/android-date-picker.md) | [pickers](pickers.md) | Adapt behavior and apply Metro visuals |
| [android-date-picker-combined](../../components/android-date-picker-combined.md) | [pickers](pickers.md) | Adapt behavior and apply Metro visuals |
| [android-date-picker-spinner](../../components/android-date-picker-spinner.md) | [pickers](pickers.md) | Adapt behavior and apply Metro visuals |
| [android-dialer-filter](../../components/android-dialer-filter.md) | [fields](fields.md) | Search names and formatted numbers |
| [android-digitalclock](../../components/android-digitalclock.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-edittext](../../components/android-edittext.md) | [fields](fields.md) | Adapt behavior and apply Metro visuals |
| [android-expandable-list](../../components/android-expandable-list.md) | [collections](collections.md) | Adapt behavior and apply Metro visuals |
| [android-frame-layout](../../components/android-frame-layout.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-gallery](../../components/android-gallery.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-grid-layout](../../components/android-grid-layout.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-gridview](../../components/android-gridview.md) | [collections](collections.md) | Adapt behavior and apply Metro visuals |
| [android-horizontal-scroll](../../components/android-horizontal-scroll.md) | [collections](collections.md) | Adapt behavior and apply Metro visuals |
| [android-imagebutton](../../components/android-imagebutton.md) | [buttons](buttons.md) | Adapt behavior and apply Metro visuals |
| [android-imageswitcher](../../components/android-imageswitcher.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-imageview](../../components/android-imageview.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-linear-layout](../../components/android-linear-layout.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-listview](../../components/android-listview.md) | [collections](collections.md) | Adapt behavior and apply Metro visuals |
| [android-media-controller](../../components/android-media-controller.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-multi-autocomplete](../../components/android-multi-autocomplete.md) | [fields](fields.md) | Adapt behavior and apply Metro visuals |
| [android-number-picker](../../components/android-number-picker.md) | [fields](fields.md) | Adapt behavior and apply Metro visuals |
| [android-progressbar](../../components/android-progressbar.md) | [feedback](feedback.md) | Adapt behavior and apply Metro visuals |
| [android-quick-contact-badge](../../components/android-quick-contact-badge.md) | [media](media.md) | Avatar opens a contact flyout |
| [android-radio-group](../../components/android-radio-group.md) | [selection](selection.md) | Adapt behavior and apply Metro visuals |
| [android-ratingbar](../../components/android-ratingbar.md) | [selection](selection.md) | Adapt behavior and apply Metro visuals |
| [android-relative-layout](../../components/android-relative-layout.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-scrollview](../../components/android-scrollview.md) | [collections](collections.md) | Adapt behavior and apply Metro visuals |
| [android-search-view](../../components/android-search-view.md) | [fields](fields.md) | Adapt behavior and apply Metro visuals |
| [android-seekbar](../../components/android-seekbar.md) | [selection](selection.md) | Adapt behavior and apply Metro visuals |
| [android-sliding-drawer](../../components/android-sliding-drawer.md) | [navigation](navigation.md) | Adapt behavior and apply Metro visuals |
| [android-space](../../components/android-space.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-spinner](../../components/android-spinner.md) | [pickers](pickers.md) | Adapt behavior and apply Metro visuals |
| [android-stack-view](../../components/android-stack-view.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-switch](../../components/android-switch.md) | [selection](selection.md) | Adapt behavior and apply Metro visuals |
| [android-tab-host](../../components/android-tab-host.md) | [navigation](navigation.md) | Adapt behavior and apply Metro visuals |
| [android-tab-widget](../../components/android-tab-widget.md) | [navigation](navigation.md) | Adapt behavior and apply Metro visuals |
| [android-table-layout](../../components/android-table-layout.md) | [collections](collections.md) | Adapt behavior and apply Metro visuals |
| [android-textclock](../../components/android-textclock.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-textswitcher](../../components/android-textswitcher.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-textview](../../components/android-textview.md) | [typography](../foundations/typography.md) | Adapt behavior and apply Metro visuals |
| [android-time-picker-clock](../../components/android-time-picker-clock.md) | [pickers](pickers.md) | Adapt behavior and apply Metro visuals |
| [android-time-picker-spinner](../../components/android-time-picker-spinner.md) | [pickers](pickers.md) | Adapt behavior and apply Metro visuals |
| [android-togglebutton](../../components/android-togglebutton.md) | [selection](selection.md) | Adapt behavior and apply Metro visuals |
| [android-toolbar](../../components/android-toolbar.md) | [buttons](buttons.md) | Adapt behavior and apply Metro visuals |
| [android-two-line-list-item](../../components/android-two-line-list-item.md) | [collections](collections.md) | Adapt behavior and apply Metro visuals |
| [android-video-view](../../components/android-video-view.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-viewflipper](../../components/android-viewflipper.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-viewswitcher](../../components/android-viewswitcher.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-zoombutton](../../components/android-zoombutton.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [android-zoomcontrols](../../components/android-zoomcontrols.md) | [media](media.md) | Adapt behavior and apply Metro visuals |
| [application-tile](../../components/application-tile.md) | [tiles](tiles.md) | Use family contract |
| [autocomplete](../../components/autocomplete.md) | [fields](fields.md) | Use family contract |
| [avatar](../../components/avatar.md) | [media](media.md) | Use family contract |
| [avatar-group](../../components/avatar-group.md) | [media](media.md) | Use family contract |
| [badge](../../components/badge.md) | [tiles](tiles.md) | Use family contract |
| [banner](../../components/banner.md) | [feedback](feedback.md) | Use family contract |
| [bottom-app-bar](../../components/bottom-app-bar.md) | [buttons](buttons.md) | Use family contract |
| [bottom-sheet](../../components/bottom-sheet.md) | [overlays](overlays.md) | Use family contract |
| [breadcrumb](../../components/breadcrumb.md) | [navigation](navigation.md) | Use family contract |
| [button](../../components/button.md) | [buttons](buttons.md) | Use family contract |
| [button-group](../../components/button-group.md) | [buttons](buttons.md) | Use family contract |
| [card](../../components/card.md) | [tiles](tiles.md) | Use family contract |
| [carousel](../../components/carousel.md) | [media](media.md) | Use family contract |
| [checkbox](../../components/checkbox.md) | [selection](selection.md) | Use family contract |
| [chip](../../components/chip.md) | [selection](selection.md) | Use family contract |
| [circular-reveal](../../components/circular-reveal.md) | [motion](../foundations/motion.md) | Replace with inversion on input or fade on surface change |
| [color-picker](../../components/color-picker.md) | [pickers](pickers.md) | Use family contract |
| [command-palette](../../components/command-palette.md) | [overlays](overlays.md) | Use family contract |
| [context-menu-integration](../../components/context-menu-integration.md) | [overlays](overlays.md) | Use family contract |
| [data-table](../../components/data-table.md) | [collections](collections.md) | Use family contract |
| [date-picker](../../components/date-picker.md) | [pickers](pickers.md) | Use family contract |
| [date-range-picker](../../components/date-range-picker.md) | [pickers](pickers.md) | Use family contract |
| [dialog](../../components/dialog.md) | [overlays](overlays.md) | Use family contract |
| [dialog-container-transform](../../components/dialog-container-transform.md) | [motion](../foundations/motion.md) | Replace with inversion on input or fade on surface change |
| [divider](../../components/divider.md) | [layout](../foundations/layout.md) | Use family contract |
| [empty-error-state](../../components/empty-error-state.md) | [feedback](feedback.md) | Use family contract |
| [expansion-panel-accordion](../../components/expansion-panel-accordion.md) | [collections](collections.md) | Use family contract |
| [expressive-loading-indicator](../../components/expressive-loading-indicator.md) | [feedback](feedback.md) | Use dots or a measured rail |
| [expressive-shapes](../../components/expressive-shapes.md) | [layout](../foundations/layout.md) | Use square geometry |
| [file-chooser-integration](../../components/file-chooser-integration.md) | [pickers](pickers.md) | Use family contract |
| [floating-action-button](../../components/floating-action-button.md) | [buttons](buttons.md) | Move to the docked command bar or overflow |
| [floating-action-menu](../../components/floating-action-menu.md) | [buttons](buttons.md) | Move to the docked command bar or overflow |
| [floating-toolbar](../../components/floating-toolbar.md) | [buttons](buttons.md) | Move to the docked command bar or overflow |
| [focus-ring](../../components/focus-ring.md) | [interaction](../foundations/interaction.md) | Use family contract |
| [form-field-container](../../components/form-field-container.md) | [fields](fields.md) | Use family contract |
| [grid-list-image-list](../../components/grid-list-image-list.md) | [collections](collections.md) | Use family contract |
| [hover-wave](../../components/hover-wave.md) | [motion](../foundations/motion.md) | Replace with inversion on input or fade on surface change |
| [icon](../../components/icon.md) | [theme](../foundations/theme.md) | Use family contract |
| [icon-button](../../components/icon-button.md) | [buttons](buttons.md) | Use family contract |
| [layout-box](../../components/layout-box.md) | [media](media.md) | Use family contract |
| [layout-container](../../components/layout-container.md) | [media](media.md) | Use family contract |
| [layout-grid](../../components/layout-grid.md) | [media](media.md) | Use family contract |
| [layout-stack](../../components/layout-stack.md) | [media](media.md) | Use family contract |
| [link](../../components/link.md) | [buttons](buttons.md) | Use family contract |
| [liquid-glass-slide-to-confirm](../../components/liquid-glass-slide-to-confirm.md) | [overlays](overlays.md) | Use a confirmation dialog with explicit verbs |
| [list-and-list-item](../../components/list-and-list-item.md) | [collections](collections.md) | Use family contract |
| [material-bottom-sheet](../../components/material-bottom-sheet.md) | [overlays](overlays.md) | Use family contract |
| [material-standard-bottom-sheet](../../components/material-standard-bottom-sheet.md) | [overlays](overlays.md) | Use family contract |
| [media](../../components/media.md) | [media](media.md) | Use family contract |
| [menu](../../components/menu.md) | [overlays](overlays.md) | Use family contract |
| [multiline-text-field](../../components/multiline-text-field.md) | [fields](fields.md) | Use family contract |
| [navigation-bar](../../components/navigation-bar.md) | [navigation](navigation.md) | Use family contract |
| [navigation-drawer](../../components/navigation-drawer.md) | [navigation](navigation.md) | Use family contract |
| [navigation-rail](../../components/navigation-rail.md) | [navigation](navigation.md) | Use family contract |
| [notification-surface](../../components/notification-surface.md) | [tiles](tiles.md) | Use family contract |
| [numeric-field-spin-box](../../components/numeric-field-spin-box.md) | [fields](fields.md) | Use family contract |
| [overlay-and-scrim](../../components/overlay-and-scrim.md) | [overlays](overlays.md) | Use family contract |
| [page-transition](../../components/page-transition.md) | [motion](../foundations/motion.md) | Use family contract |
| [pagination](../../components/pagination.md) | [navigation](navigation.md) | Use family contract |
| [paginator](../../components/paginator.md) | [navigation](navigation.md) | Use family contract |
| [popover](../../components/popover.md) | [overlays](overlays.md) | Use family contract |
| [progress-indicator](../../components/progress-indicator.md) | [feedback](feedback.md) | Use family contract |
| [radio-group](../../components/radio-group.md) | [selection](selection.md) | Use family contract |
| [range-slider](../../components/range-slider.md) | [selection](selection.md) | Use family contract |
| [rating](../../components/rating.md) | [selection](selection.md) | Use family contract |
| [refresh-indicator](../../components/refresh-indicator.md) | [feedback](feedback.md) | Use family contract |
| [reorderable-grid](../../components/reorderable-grid.md) | [collections](collections.md) | Use family contract |
| [scaffold](../../components/scaffold.md) | [navigation](navigation.md) | Use family contract |
| [scroll-area-viewport](../../components/scroll-area-viewport.md) | [collections](collections.md) | Use family contract |
| [scrollbar](../../components/scrollbar.md) | [collections](collections.md) | Use family contract |
| [search](../../components/search.md) | [fields](fields.md) | Use family contract |
| [segmented-selection-toggle-group](../../components/segmented-selection-toggle-group.md) | [selection](selection.md) | Use family contract |
| [select](../../components/select.md) | [pickers](pickers.md) | Use family contract |
| [shape-rotation](../../components/shape-rotation.md) | [motion](../foundations/motion.md) | Replace with inversion on input or fade on surface change |
| [shortcut-hint](../../components/shortcut-hint.md) | [overlays](overlays.md) | Use family contract |
| [side-sheet](../../components/side-sheet.md) | [overlays](overlays.md) | Use family contract |
| [skeleton](../../components/skeleton.md) | [feedback](feedback.md) | Use family contract |
| [slider](../../components/slider.md) | [selection](selection.md) | Use family contract |
| [snackbar](../../components/snackbar.md) | [feedback](feedback.md) | Use family contract |
| [sort-header](../../components/sort-header.md) | [collections](collections.md) | Use family contract |
| [split-button](../../components/split-button.md) | [buttons](buttons.md) | Use family contract |
| [split-pane-resizable-divider](../../components/split-pane-resizable-divider.md) | [media](media.md) | Use family contract |
| [state-layer-ripple](../../components/state-layer-ripple.md) | [motion](../foundations/motion.md) | Replace with inversion on input or fade on surface change |
| [stepper](../../components/stepper.md) | [navigation](navigation.md) | Use family contract |
| [surface-and-elevation](../../components/surface-and-elevation.md) | [theme](../foundations/theme.md) | Use plane contrast and outlines |
| [switch](../../components/switch.md) | [selection](selection.md) | Use family contract |
| [tabs](../../components/tabs.md) | [navigation](navigation.md) | Use family contract |
| [text-field](../../components/text-field.md) | [fields](fields.md) | Use family contract |
| [theme-tokens](../../components/theme-tokens.md) | [theme](../foundations/theme.md) | Use family contract |
| [time-picker](../../components/time-picker.md) | [pickers](pickers.md) | Use family contract |
| [toolbar](../../components/toolbar.md) | [buttons](buttons.md) | Use family contract |
| [tooltip](../../components/tooltip.md) | [overlays](overlays.md) | Use family contract |
| [top-app-bar](../../components/top-app-bar.md) | [navigation](navigation.md) | Use family contract |
| [transition-collapse](../../components/transition-collapse.md) | [motion](../foundations/motion.md) | Use family contract |
| [transition-fade](../../components/transition-fade.md) | [motion](../foundations/motion.md) | Use family contract |
| [transition-grow](../../components/transition-grow.md) | [motion](../foundations/motion.md) | Use family contract |
| [transition-slide](../../components/transition-slide.md) | [motion](../foundations/motion.md) | Use family contract |
| [transition-zoom](../../components/transition-zoom.md) | [motion](../foundations/motion.md) | Use family contract |
| [tree](../../components/tree.md) | [collections](collections.md) | Use family contract |
| [typography-text](../../components/typography-text.md) | [typography](../foundations/typography.md) | Use family contract |
| [virtualized-grid](../../components/virtualized-grid.md) | [collections](collections.md) | Use family contract |
| [virtualized-list](../../components/virtualized-list.md) | [collections](collections.md) | Use family contract |

## Metro-only patterns

These `34` Metro-native surfaces, contracts, gestures, and motion families have no standalone `docs/components/*.md` specification yet; each is tracked in components.csv and analyzed in bhoo-gap-analysis.md.

| Pattern ID | Metro destination | Primary verified reference |
| --- | --- | --- |
| `metro-only:hub-windows-store` | [navigation](navigation.md) | Store Hub |
| `metro-only:hub-windows-phone` | [navigation](navigation.md) | Phone Hub |
| `metro-only:panorama` | [navigation](navigation.md) | Phone Hub, WP7 Panorama |
| `metro-only:pivot` | [navigation](navigation.md) | Pivots (Phone), WP8 Controls |
| `metro-only:semantic-zoom` | [collections](collections.md) | Semantic Zoom, Win8 Collections |
| `metro-only:live-tiles` | [tiles](tiles.md) | Tiles & Badges, WP8 Tiles |
| `metro-only:secondary-tiles` | [tiles](tiles.md) | Secondary Tiles |
| `metro-only:tile-badges` | [tiles](tiles.md) | Tiles & Badges |
| `metro-only:lock-screen-status` | [tiles](tiles.md) | Lock Screen (Phone), WP8 Lock Screen |
| `metro-only:toast-notifications` | [tiles](tiles.md) | Toast Notifications |
| `metro-only:periodic-notifications` | [tiles](tiles.md) | Periodic Notifications |
| `metro-only:push-notifications` | [tiles](tiles.md) | Push Notifications |
| `metro-only:raw-notifications` | [tiles](tiles.md) | Raw Notifications |
| `metro-only:scheduled-notifications` | [tiles](tiles.md) | Scheduled Notifications |
| `metro-only:charms-bar` | [overlays](overlays.md) | Contracts & Charms, Win8 Charms |
| `metro-only:search-contract` | [fields](fields.md) | Search, Contracts & Charms |
| `metro-only:share-contract` | [overlays](overlays.md) | Sharing Content, Custom Data Formats |
| `metro-only:settings-contract` | [overlays](overlays.md) | App Settings |
| `metro-only:devices-play-to-contract` | [media](media.md) | Devices & Personal Data, Audio-Aware Apps |
| `metro-only:print-contract` | [overlays](overlays.md) | Printing, Print UI Design |
| `metro-only:file-picker-contracts` | [pickers](pickers.md) | File Picker Contracts, File Pickers |
| `metro-only:lens-contract` | [media](media.md) | Lens (Phone), Camera UI |
| `metro-only:proximity-nfc` | [interaction](../foundations/interaction.md) | Proximity |
| `metro-only:geofencing-location` | [interaction](../foundations/interaction.md) | Geofencing, Location-Aware Apps |
| `metro-only:app-bar-edge` | [buttons](buttons.md) | App Bars, Edge-Based UI Animations |
| `metro-only:cross-slide` | [collections](collections.md) | Cross-Slide, Swipe Animations |
| `metro-only:touch-keyboard-input-pane` | [fields](fields.md) | Touch Keyboard |
| `metro-only:text-selection-grippers` | [fields](fields.md) | Selecting Text & Images |
| `metro-only:metro-animations-win81` | [motion](../foundations/motion.md) | Animation Overview & 10 family chapters |
| `metro-only:metro-animations-turnstile-continuum` | [motion](../foundations/motion.md) | Page Transitions, WP7 Navigation |
| `metro-only:speech-vcd` | [interaction](../foundations/interaction.md) | Speech (Phone), WP8 Services |
| `metro-only:snapped-narrow-views` | [layout](../foundations/layout.md) | Narrow Layouts, Multiple Windows, Win8 Views |
| `metro-only:app-lifecycle-splash` | [navigation](navigation.md) | Launch, Suspend & Resume, Splash Screens |
| `metro-only:hardware-back-button` | [navigation](navigation.md) | Back Buttons, WP7 Hardware Keys |
