# Composing Metro phone controls in Rust

The application owns the model. Each frame creates a Phone, paints the current values and registers typed actions. Dispatch the result of hit testing to the model and rebuild the frame. Use a single logical coordinate space for painting and hit testing.

```rust
use bhoo::systems::metro::{Phone, BLUE, rect, controls::{Check, Plane}};

#[derive(Clone, Copy)]
enum Action { All, Item(usize) }

let mut folders = [true, false];
let mut phone = Phone::new(BLUE);
let mut ui = phone.controls(Plane::Dark);
ui.check_box(rect(16., 40., 328., 48.), "All folders",
             Check::aggregate(folders), Action::All);
for (i, label) in ["Pictures", "Documents"].iter().enumerate() {
    ui.check_box(rect(40., 96. + 52. * i as f32, 304., 48.), label,
                 Check::aggregate([folders[i]]), Action::Item(i));
}
match phone.hit([60., 55.]).copied() {
    Some(Action::All) => {
        let next = Check::aggregate(folders).next_value();
        folders.fill(next);
    }
    Some(Action::Item(i)) => folders[i] ^= true,
    None => {}
}
assert_eq!(folders, [true, true]);
```

- [Buttons](buttons.md) include standard, primary, toggle, link, split and icon buttons. A missing optional action disables the corresponding target.
- [Selection](selection.md) includes check boxes, chips, segments, ratings and swatches. Use the height returned by segments when placing the next group.
- [Fields](fields.md) use a 24-unit label, a 48-unit field and optional error text. Reserve 104 units. The host owns focus, editing and the input method. A secret field masks its display and omits the value from its target.
- [Pickers](pickers.md) use picker and option for immediate choices. Use Draft for deferred edits and wheel for five 48-unit rows per column. The application supplies localized labels, valid neighbors and actions. DateValue clamps invalid days when the month or year changes.
- [Feedback](feedback.md) includes banners, progress bars, progress dots and empty states. Pass elapsed milliseconds to progress_dots and stop requesting frames during reduced motion.

See [WP Controls](../../../../../apps/wplauncher/src/wpcontrols.rs) for an interactive example. The family crosswalk is a design inventory. Platform choosers, semantics and input adapters remain host responsibilities.
