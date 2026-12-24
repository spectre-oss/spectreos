# Composing Windows Phone 8 and 8.1 views in Rust

Use the same renderer and action type as the rest of Metro. Keep the pager, scroll position, clock, persistence and data in the application. Build a fresh command list for the current frame. The WP8 namespace is available on both native and WASM targets.

```rust
use bhoo::systems::metro::{Phone, Symbol, BLUE, controls::Plane, layout, wp8};

#[derive(Clone, Copy)]
enum Action { Edit, Toggle, Add, More }

let mut ui = Phone::new(BLUE);
let safe = layout::MetroPage::phone(360., 800.).content;
let page = wp8::PageLayout::new(safe, 104., 55.);
page.heading(&mut ui, "ALARMS", "all", Plane::Dark);
let rows = layout::ListView::rows(page.body, 98., 0.);
wp8::AlarmRow {
    time: "7:00 AM", description: "On · Morning alarm", repeat: "weekdays",
    enabled: true, position: 1.,
}.show(&mut ui, rows.cell(0), Action::Edit, Action::Toggle);
wp8::AppBar(page.bar).show(
    &mut ui, &[("Add alarm", Symbol::Glyph("+"), Action::Add)],
    Some(("Clock tools", Action::More)),
);
```

The plus and arrow commands draw strokes around the center of the ring. Touch targets cover their slots. Pass a switch position between 0 and 1 while the thumb moves. For longer lists use ListView::show to clip and scroll rows.

| Surface | Reusable parts |
| --- | --- |
| Start | wp8::StartGrid, TileFace, WeatherTile, ForecastDay, forecast, store_bag |
| Live content | live::Cycle::flip81, Phone::flip_tile81, live_mosaic, live_photos, live_icon |
| All apps | layout::ListView, wp8::app_row, command |
| Settings | wp8::PageLayout, pivot_plane, settings_row, entrance_band, layout::Pager and Pivot |
| Alarms | wp8::AlarmRow, square_switch, AppBar |
| News | wp8::pivot, story_row, layout::Pivot |
| Store and Music | wp8::Hub::show_entering, HubEntrance, app::NavigationFrame |
| Forms | controls::Plane and the shared Metro checkbox, slider, text and selection controls |

## Driving a transition

Choose wp8::Transition::Classic, Page, Staggered, Panorama or Return. Call sample(view, elapsed_ms, classic_tiles, reduced_motion) using elapsed time since the tap. Use the same clock for all visible elements. The classic_tiles argument selects the original departure rather than the 8.1 timing. Continue requesting frames through the gap until Phase::Settled.

| Phase | Paint |
| --- | --- |
| Tiles | Use departure or departure81 per tile. LaunchPlane::show projects content and hit bounds together. |
| Gap | Keep the system strip visible. |
| Plane | Use the returned plane's show method around the page. |
| Bands | Pass elapsed time to entrance_band for header index 0 and rows starting at 1. |
| Hub | Pass the frame to Hub::show_entering. Offset the bottom bar by its height times frame.command. |
| Returning | Use arrival per tile and the returned amount to turn the outgoing page. |
| Settled | Paint the destination directly. This also applies immediately with reduced motion. |

The phone examples are in Metro Lab under WP8. See [the footage and timing notes](live-tiles.md) for the measured sequences. These APIs cover the phone samples in this workspace. They do not emulate Windows services or the full Windows desktop SDK.
