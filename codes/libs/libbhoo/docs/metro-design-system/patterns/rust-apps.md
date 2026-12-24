# Composing Metro apps in Rust

Start with [WP Settings](../../../examples/wp_settings.rs). It runs as a native libbhoo window on Linux using Wayland and GLES. The renderer is independent of the page descriptions. The [launcher recipes](../../../../../apps/wplauncher/src/wplayouts.rs) use the same Rust layouts with a WASM painter. Neither host requires XAML or the Windows Phone SDK.

Run the native example from the libbhoo directory.

```sh
cargo run --features wayland --example wp_settings
```

Open **Display**, change the theme or text scale and press **Back**. Escape returns to the previous page when the app has a back target. Use Tab and Enter to try keyboard navigation. To exercise window creation and rendering without leaving a window open, append `-- --smoke-test`.

## A page with a measured form

```rust
use bhoo::systems::metro::{
    Phone,
    app::{CommandBar, Form},
    controls::Button,
    layout::{Insets, MetroPage, Theme, Type},
};

#[derive(Clone, PartialEq)]
enum Action { Automatic, More, Save, Cancel }

fn display(ui: &mut Phone<Action>, view: bhoo::Rect, theme: Theme,
           enabled: bool, offset: f32) -> f32 {
    let actions = [("Save", Action::Save), ("Cancel", Action::Cancel)];
    let height = CommandBar::measure(view.width - 32., actions.len(), theme);
    let page = MetroPage::new(view, Insets::default(),
                              theme.line(Type::Title) + 24., height + 16., 0.);
    let mut limit = 0.;
    page.compose(ui, theme, "display", |ui, body| {
        let scroll = Form::scroll(ui, body, theme, offset, |form| {
            form.text("brightness", Type::Section)
                .toggle("Automatic", enabled, Action::Automatic)
                .button("More options", Button::Standard, Action::More);
        });
        limit = scroll.limit;
    });
    CommandBar(Insets::xy(16., 8.).apply(page.commands)).show(ui, theme, &actions);
    limit
}
```

Use logical units. Pass the safe insets and keyboard height relative to the same viewport. A keyboard that covers the bottom inset replaces it. Use `MetroPage::phone` only for the launcher shell with its own 27-unit status strip and 47-unit navigation strip.

`Form::scroll` measures the description once and arranges it once. Keep the description free of side effects. The paint closure of `Form::child` runs only during arrangement. Use it to nest another layout or render a custom control. The caller owns the offset, clamps it to the returned limit and supplies it to the next frame. For long lists use a virtual collection instead.

## Picking a layout

The **Layouts** tab in [Metro Lab](http://127.0.0.1:8950/test.html) opens every example directly. In the phone app, open **All apps → WP Controls → Layouts**. Use **Back** to return to the menu.

| Example | Rust API and behavior |
| --- | --- |
| Page scaffold | `MetroPage::compose` pins the header and command area around clipped content. |
| StackPanel | `vertical` and `horizontal` allocate children in order. `BoxSpec` applies measurement, min/max size, alignment, margin and padding. |
| Grid | `layout::Grid` supports fixed, auto and weighted rows and columns. Supply intrinsic sizes to `measure`, call `arrange`, then use `cell` or `span`. |
| RelativePanel | `Anchor` positions each child relative to its parent or an already arranged sibling. |
| Canvas | `Canvas::at` resolves local coordinates inside the parent. |
| WrapPanel | `take` starts a new line when needed. Use `extent` to size the scrollable area. |
| ScrollViewer | `show` clips paint and hit targets. `reveal` computes an offset for an arranged focus rectangle. |
| ListView | `ListView::rows` uses one column. The template receives the original item index. |
| GridView | `GridView::show` renders only visible fixed-pitch cells. Use `Selection` with stable keys across sorting and resizing. |
| Start tile grid | `TileGrid::pack` places small, square, wide and large tiles on six half-size columns. |
| Grouped list | Build `GroupedList::sorted` from sorted keys when the data changes. `GroupedView` draws sticky headers and visible rows. |
| Semantic Zoom | `SemanticZoom::frame` produces detail and directory poses. `present` routes hits only to the active level. |
| SplitView | `SplitView::show` switches from an overlay to a docked pane when both fit. An overlay captures input above its background. |
| Pivot | `Pager` tracks swipes and taps. `Pivot::show` paints visible pages using its fractional position. |
| Panorama | `Panorama::sections` leaves a preview of the next section. Use section width minus the preview for drag pitch. |
| Adaptive layout | `Adaptive::new` chooses 4, 8 or 12 columns at widths below 600, from 600 and from 1008. |
| Visual states | `Adaptive::select` chooses a compact, medium or expanded value. The demo simulates widths inside a phone viewport. |
| Master-detail | `MasterDetail::new` returns the visible panes. Compact widths show one page at a time. Preserve selection in app state. |
| ContentPresenter | `ContentPresenter::show` scopes a template to a clipped region, including partially visible controls. |
| Navigation frame | `NavigationFrame` stores page IDs and offsets. Navigate, remember the offset, and call `back` to resume the previous page. |

## Frame and motion contracts

Implement `app::Application` with a typed action enum. Keep application state in `update`. Return whether motion is active from `view`. Use one `Host` per native window. `Host::frame` converts input seconds to milliseconds, sends pointer, scroll and Back actions, registers keyboard targets, and replays paint. Override `target_id` for dynamic lists so keyboard focus follows stable item IDs. The default IDs follow visible order.

For a custom painter, `Host::render` accepts libbhoo input and a viewport. Consume `host.ui.commands` and `host.ui.targets` after rendering. The launcher retains its own gesture dispatch and renderer for recorded Lumia transitions.

Navigation returns leaving and entered or resumed events. Keep side effects out of the paint callback because both pages can be drawn during a transition. `NavigationFrame::show` projects incoming hit bounds and removes outgoing targets. Call `finish` when switching to reduced motion. For a changing child rectangle retain an `AnimatedLayout` per stable item, use its `arrange` result for both rendering and hit testing, and request frames while `active` is true. Use `layout::interpolate` when several children share a clock.

For the phone control gallery, try **WP Controls → Status → More controls** for a masked field, selectable accent swatches, a chip, split commands and notification states. **Select** and **Input** contain the checkbox group, rating, stepper, picker and wheel examples.

### Windows Phone 8 layouts

Use `metro::wp8::StartGrid::pack` with an iterator of `Span` values to lay out four small cells per row. Keep the returned rectangles for both painting and hit testing. Pass the same viewport and scrolled rectangles to `wp8::departure` and `wp8::arrival`. The result is a turn fraction from zero (visible) to one (hidden). Use `wp8::app_turn` on the same millisecond clock for the app surface.

For a panorama, pass a fractional page position and the visible width of the following section to `wp8::Hub`. Its `show` callback receives each visible section's content bounds. Use `wp8::pivot` for text tabs and `wp8::command` for circular actions. See the Store, Threads and Music implementations in `codes/apps/wplauncher/src/wphubs.rs`.

### Themed settings controls

Choose one `controls::Plane` for the page and paint its background before drawing controls. Use `plane.ink()` for titles and `plane.muted()` for secondary text. The same plane works for nested pages and both sides of a transition.

```rust
use bhoo::systems::metro::{Phone, controls::Plane, rect};

fn preferences(ui: &mut Phone<u8>, plane: Plane, enabled: bool, position: f32) {
    ui.fill(rect(0., 0., 360., 640.), plane.canvas());
    let mut controls = ui.controls(plane);
    controls.checkbox(rect(16., 40., 328., 48.), "Show previews", enabled, 0);
    controls.switch_at(rect(16., 96., 328., 48.), "Sync", enabled, position, 1);
    controls.surface_button(rect(16., 152., 160., 48.), "Apply", 2);
}
```

Use `row` and `radio` on the same controls object for navigation and single-choice lists. The theme is local to that object. The original `Phone` shortcuts keep their dark defaults.
