# Live tiles on Windows Phone

Open Metro Lab → WP8 → Live tiles to see a temporary board. Leave it on screen for eight seconds. Scroll down for the small badge and weather. Switching examples restores the existing pins. On the phone, enable **Show live tile updates** in Personalization and hold an app in All apps to pin it. Pin **WP Photos** for a slideshow. In the WP8 layout, hold a pinned app in All apps for resize and unpin actions.

## Historical references

Microsoft's [Windows Phone 8 SDK overview](https://learn.microsoft.com/en-us/archive/msdn-magazine/2013/september/windows-phone-upgrading-windows-phone-7-1-apps-to-windows-phone-8) describes Flip, Cycle and Iconic. Flip gives the tile a second face. Cycle accepts up to nine pictures. Iconic combines a symbol with compact status. The [ShellTile and secondary tiles discussion](https://learn.microsoft.com/en-us/archive/msdn-magazine/2013/june/windows-8-building-apps-for-windows-8-and-windows-phone-8) explains how pins can open a specific destination. The [Windows 10 special tile catalog](https://learn.microsoft.com/en-us/windows/uwp/launch-resume/special-tile-templates-catalog) covers the later Photos slideshow, circular People animation and iconic badge.

Two supplied recordings guide the phone-specific details.

* **Windows Phone 8.0 Nostalgia**, CbvQmo4mEvg, 2.7–5.6 s. The People squares change shades, a wide Calendar shows the date on the right, and scrolling exposes a photo and a green Music + Videos tile.
* **Windows Phone 8 Stock Store app walkthrough**, ZHoH-dNMm98, 0–1.2 s. A small message icon carries a count, People changes individual squares, and Calendar pairs the abbreviated weekday with the day number.

## Implemented examples

| Pin | Content and interaction |
| --- | --- |
| People | WP8 uses a shifting square mosaic. The modern board retains the circular People animation. |
| WP Photos | Four local pictures crossfade with a centered crop. The tile opens Pictures in File Explorer. |
| Calendar | The local weekday and date alternate with a month and day. |
| Alarms & Clock | The back shows the enabled alarm or local time. |
| WP Music | Play a sample to change the title and artist shown on the back. The initial selection is the first track. |
| WP Threads | One sample unread conversation. Open Mira's thread to clear the badge for this session. |
| Weather | The WP8 tile flips to the sample temperature. The existing modern wide tile slides. |

The intervals, alternate faces and local data are implementation choices. Pictures come from the bundled gallery. No user photos, contacts, inbox, weather service or push notifications are accessed.

## Composing in Rust

Keep one `metro::live::Cycle` per pin. Pass monotonic milliseconds to `sample(now, running, count, dwell_ms, transition_ms)`. Render a `Frame` with `Phone::live_flip`, `live_photos` or `live_mosaic`. For count-based status, use `live_icon`. Place one target on the original tile after painting. The target should stay stationary when the content flips.

```rust
use bhoo::systems::metro::{Phone, WHITE, live, rect};

fn forecast(ui: &mut Phone<u8>, clock: &mut live::Cycle, now: f64, running: bool) -> live::Frame {
    let area = rect(8., 32., 112., 112.);
    let frame = clock.sample(now, running, 2, 7500., 480.);
    ui.live_flip(area, frame, |ui, face| {
        ui.fill(area, ui.accent);
        ui.text(area, ["Weather", "21°"][face], 20., WHITE, 1);
    });
    ui.target(area, "Weather", 1);
    frame
}
```

Request animation frames only while `moving` is true. Otherwise use the earliest `wake_after` among visible tiles. Call `pause(now)` for tiles omitted from the frame. The launcher pauses during navigation, editing, contact, focus, occlusion and backgrounding. Reduce motion presents fixed faces. Disabling live updates restores static tiles.

## Windows Phone 8.1 capture study

The source is the supplied *Using Windows Phone 8.1 for 8 Months...* (iy6LtCS4ILI). Timestamps refer to the untrimmed recording. The implementation uses locally drawn interfaces and bundled sample images. The video itself is excluded from the build.

* **2:02–2:06** shows the Start screen scrolling to the Settings gear. The tapped gear lingers after the neighboring tiles depart.
* **2:06.8–2:07.3** shows the uppercase SETTINGS caption, lowercase system and applications headings, then successive rows entering from the right. Use `wp8::pivot_plane` for themed headings. The launcher estimates a 23 ms delay between rows.
* **2:07.6–2:10** shows ALARMS, the all heading, two alarm rows, rectangular switches and a circular add command. Use `wp8::square_switch` with a normalized thumb position. The example uses the launcher's primary time for the weekday row and stores extra one-time alarms separately.
* **2:13–2:16 and 2:27** show a feed with an orange header and text pivots. WP Feed uses local articles and the new, top and featured sections.
* **11:51.17–11:51.40** shows Weather rotating about a horizontal axis. At around 11:51.46 the article tile follows. The face changes from current conditions to five forecast columns. The caption and background rotate with the content.

### Sampling the flip

Measuring the visible blue height near the center column at approximately 60 frames per second gives the following normalized samples. A negative value denotes the reverse face. The camera moves slightly, so these are estimates.

| Elapsed time in ms | 0 | 33 | 67 | 83 | 133 | 183 | 233 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Signed height | 1 | .72 | .13 | −.16 | −.68 | −.92 | −1 |

Use `let frame = cycle.flip81(now, running, 2, 4500.);` followed by `ui.flip_tile81(bounds, frame, |ui, side| { /* paint the entire face */ });`. Apply a clip around the tile and put a single stable input target outside the rotating layer. The clock interpolates the measured heights, converts them to a rotation angle, and swaps the visible content at the edge. Rust supplies the perspective matrix. The WASM canvas renderer samples horizontal strips for X rotations and vertical strips for Y rotations.

The 4.5 second Weather dwell and 4.8 second Feed dwell provide a quick demonstration. These intervals are preview choices. In Metro Lab → WP8 → WP8.1 tile flip, the preview starts just before the first turn. Pause and step to compare the two faces.

### From Start to Settings

Around 2:06.3–2:07.2, the lower right clears first. The tapped gear lingers while the other tiles leave. Only the system strip remains briefly before the heading and list arrive. Timing estimates from the 30 fps inspection clip are relative to the first tile moving, with roughly one frame of uncertainty.

- **0–300 ms** — `wp8::departure81` delays the top and left tiles and holds the tapped tile until about 212 ms.
- **300–465 ms** — Start has cleared. Back can still reverse the launch.
- **465–855 ms** — `wp8::entrance_band` turns the heading about its leading edge, then the first row 42 ms later. Subsequent rows follow every 23 ms. Each uses its own vertical center and projects its touch bounds. Other WP8 apps share a single leading-edge entry as an approximation.

Use Metro Lab → WP8 → WP8.1 Settings to replay. The modern launch, separate classic tile toggle and reduced motion behavior are independent.

### From Start to the Store panorama

The supplied *Windows Phone 8 Stock Store app walkthrough* (ZHoH-dNMm98) shows the first compressed Store frame around 1.70 s. The previous music section and its loading label are visible to the left. Between 1.75 and 1.95 s the face expands, the search control rises and the title briefly extends past the right edge. The menu and title then travel left by different distances. The title settles around 2.45 s.

Use `wp8::HubEntrance::at(elapsed_ms)` with `Hub::show_entering` for the panorama and the same frame’s `command` value for the command bar. The launcher measures elapsed time from 420 ms after tile departure starts. Normalized positions and scale are estimates from the handheld video. The leading panel uses the last section label. WP Music reuses the curve. Store menu contents remain local to the demo. Try Metro Lab → WP8 → WP8 launch.

See [Composing Windows Phone 8 and 8.1 views in Rust](wp8-composition.md) for the component map and animation lifecycle.
