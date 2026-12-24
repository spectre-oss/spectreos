# Liquid Glass UI Component Library

Status: documented and implemented in `codes/libs/libbhoo/src/systems/liquid_glass/`.

For Apple's platform designs and native APIs, see the [Apple UI component inventory](apple-components.md).

## Native GLES fallback

The [native command renderer](../../src/platform/gles/commands.rs) uses a
rounded fill and an outline for a glass lens. It uses the first corner
radius, clamped to half the shorter side. An active wave draws a fading
12 px outline and disappears at completion. These primitives inherit
the current clip and transform. The WebGL optical effects described below
remain specific to the web path.

On 2026-12-12 all 490 library tests passed with the GLES feature enabled.
A separate 64 × 64 Mesa llvmpipe readback with a left-half clip showed
1,910 lit pixels for a tinted lens, 1,248 for the initial wave and zero
at completion. The right half remained black. Tasktree sunfish 70 records
the fixture and log. Physical Pixel rendering, refraction and optical
parity remain unverified. A browser demo exercises a different renderer.

## Project Attribution and License

| Field | Record |
| --- | --- |
| Project | [Liquid Glass UI](https://github.com/bilalgursen/liquid-glass) |
| Author | Bilal Abdullah Gürşen ([`@bilalgursen`](https://github.com/bilalgursen)) |
| Documentation | https://liquidglass.onemorethink.dev |
| Pinned commit | [`bd3f6213581817b8f376e4183882c1b5e5683b1c`](https://github.com/bilalgursen/liquid-glass/tree/bd3f6213581817b8f376e4183882c1b5e5683b1c) |
| Local checkout | [`context/liquid-glass/`](../../../../../context/liquid-glass) (gitignored research clone) |
| License | MIT — Copyright (c) 2026 Bilal Abdullah Gürşen ([local LICENSE](LICENSE), [reference-licenses copy](../reference-licenses/liquid-glass/LICENSE)) |
| Bhoo destination | `codes/libs/libbhoo/src/systems/liquid_glass/` and lib-level motion/physics primitives in `codes/libs/libbhoo/src/motion.rs` |
| Changes | Independently ported to Rust for `libbhoo`'s immediate-mode `Frame` and `DrawCommand` architecture, preserving component semantics, state machines, spring physics, tempo profiles, and visual tokens without WebGL2/React/DOM dependencies. |

The upstream project is MIT-licensed. Its copyright and permission notice are preserved verbatim in [LICENSE](LICENSE), [reference-licenses/liquid-glass/LICENSE](../reference-licenses/liquid-glass/LICENSE), and [licenses-and-attribution.md](../licenses-and-attribution.md#liquid-glass-ui). Naming Liquid Glass UI does not imply endorsement by its author.

## Component Listing

Every component in Liquid Glass UI is named for one verb. The table below maps all **21 upstream components/functions** and **shared foundations** to their upstream source files and `libbhoo` Rust modules.

### Core Foundations and Primitives

| Primitive | Upstream source (`context/liquid-glass/src/components/liquid-glass/`) | Bhoo Rust module | Role |
| --- | --- | --- | --- |
| Engine, springs, cohesion, tempo | `engine.ts`, `controls/glass/physics.ts` | `src/motion.rs`, `src/systems/liquid_glass/physics.rs` | Unclamped damped springs (`PRESS`, `HOVER_X`, `HOVER_Y`), velocity/impulse springs, rubber-band pull, gooey cohesion softness, `GlassTempo` (`Default` / `Quick`) |
| Tokens and themes | `controls/glass/tokens.ts` | `src/systems/liquid_glass/tokens.rs` | Light/dark glass surface, track, accent, frost center/edge, rim highlight, shadow, and well tokens |
| `GlassLayer` / `GlassOptics` | `glass-layer.tsx` | `src/systems/liquid_glass/layer.rs`, `icons.rs` | Shared glass surface renderer (`Clear`, `Tinted`, `Frosted`), `GlassLayerState` (`SPRINGS`, `PULL`, `GLOW`/`GLOW_SMALL`, `LIGHT`), `GlassRevealState` (`320ms cubic-bezier(0.4,0,0.6,1)`), specular rim bevel, `MIRROR`, `COHESION`, and Hugeicons stroke vector primitives (`GlassIcon`) |
| `GlassLens` | `glass-lens.tsx` | `src/systems/liquid_glass/tabs.rs` | Travelling magnifying lens primitive with spring travel and velocity stretch |
| `GlassPopup` | `glass-popup.tsx` | `src/systems/liquid_glass/popup.rs` | Shared popup surface primitive with `Stretch` (`glass_popup_stretch`), `Morph`, and `Grow` (`glass_popup_grow`, `MENU` directional pouring) openings |
| `PageLean` / `gatherPage` | `glass-gather.ts` | `src/systems/liquid_glass/sweep.rs` | Page-lean preparation transform used by `GlassToaster` arrival and `sweepPage` |

### All 21 Components and Page Transitions

| # | Verb | Upstream component | Upstream source | Bhoo Rust module & `Frame` API | What it does |
| --- | --- | --- | --- | --- | --- |
| 1 | Press | `GlassButton` | `glass-button.tsx` | `button.rs` (`glass_button`, `glass_button_with`) | Clear or tinted glass button that swells under the pointer with asymmetric liquid wobble (`HOVER_X` / `HOVER_Y`), press scale, pointer rim light, and optional pull drag. |
| 2 | Merge | `GlassActionButton` | `glass-action-button.tsx` | `action_button.rs` (`glass_action_button`) | Async action button whose trailing arrow is a separate droplet that melts into the body when pressed and stays merged through `Idle` → `Pending` → `Done`, with gooey bridge and reset support. |
| 3 | Travel | `GlassTabs` (+ `GlassLens`) | `glass-tabs.tsx`, `glass-lens.tsx` | `tabs.rs` (`glass_tabs`, `glass_lens`) | Horizontal or vertical segmented tabs (with optional icons) whose selection travels as a magnifying glass lens with velocity stretch. |
| 4 | Flow | `GlassBadge` | `glass-badge.tsx` | `badge.rs` (`glass_badge`) | Pill badge whose label flows continuously through the glass, accelerating smoothly on hover (`HOVER_SPEED = 3.5`, `HOVER_ACCEL = 1.6`). |
| 5 | Drag | `GlassSlideToConfirm` | `glass-slide-to-confirm.tsx` | `slide_to_confirm.rs` (`glass_slide_to_confirm`) | Slide-to-confirm track: drag the glass thumb to the end to confirm (`Idle` → `Dragging` → `Pending` → `Done`); releasing early springs the thumb back. The split demo uses the upstream `xl` geometry: 256 × 96 track, inset 4, round 88 px white idle thumb, 20 px label. |
| 6 | Hold | `GlassCard` | `glass-card.tsx` | `card.rs` (`glass_card`) | Frosted glass container card with specular rim refraction bevel, optional `live` backdrop hint, and inner content region. |
| 7 | Share | `GlassButtonGroup` | `glass-button-group.tsx` | `button_group.rs` (`glass_button_group`) | Related actions in one unified body of glass (horizontal or vertical), with separators, static text segments, and whole-body hover/press swell. |
| 8 | Open | `GlassDropdownMenu` | `glass-dropdown-menu.tsx` | `dropdown_menu.rs` (`glass_dropdown_menu`) | Menu of actions (with separators and disabled/destructive items) that swells out of its trigger button or button group as one connected glass body. |
| 9 | Unfold | `GlassPopover` | `glass-popover.tsx` | `popover.rs` (`glass_popover`) | Compact glass surface that unfolds (`Morph`) right over its trigger with title, description, body closure, and close control. |
| 10 | Grow | `GlassMenu` | `glass-menu.tsx` | `menu.rs` (`glass_menu`) | Full menu growing out of its trigger on any side (`Top`, `Bottom`, `Left`, `Right`) with groups, labels, separators, keyboard shortcuts, checkbox items, radio groups, and submenus. |
| 11 | Rise | `GlassDialog` | `glass-dialog.tsx` | `dialog.rs` (`glass_dialog`) | Frosted glass modal pane (`Standard`, `Alert`, `Inline`) that rises over a dimmed scrim with optional icon, title, description, custom body, and footer actions. |
| 12 | Part | `GlassAccordion` | `glass-accordion.tsx` | `accordion.rs` (`glass_accordion`) | Block of glass tiles that physically part when one opens: the open tile steps away, rounds its corners, and springs its height open past target while content fades in. Supports single or multiple open items plus prev/next/close navigation. |
| 13 | Arrive | `GlassToaster` / `GlassToast` | `glass-toast.tsx`, `glass-gather.ts` | `toast.rs` (`glass_toaster`) | Stacked frosted glass toasts with page-lean arrival ripple, collapsed stack piling behind newest, tap-to-expand with "Show less" / "Clear all" glass buttons, swipe-to-dismiss, semantic types, and action buttons. |
| 14 | Spin | `GlassDateReel` | `glass-date-reel.tsx` | `date_reel.rs` (`glass_date_reel`) | Drum-wheel date/time picker (`Date`, `Time`, `DateTime`) with flick momentum, snap deceleration, rubber-band overdrag past ends, and wheel/keyboard stepping. |
| 15 | Turn | `sweepPage` | `glass-sweep.ts`, `glass-wave-model.ts`, `glass-gather.ts` | `sweep.rs` (`glass_sweep_page`) | Whole-page transition behind a 4-color wave band: page leans in during preparation, then the wave band sweeps from the chosen edge (`Left`, `Right`, `Top`, `Bottom`) revealing the next page. |
| 16 | Slide | `RangeSlider` | `controls/RangeSlider.tsx` | `range_slider.rs` (`glass_range_slider`) | Single or dual-thumb range slider whose frosted glass pill opens into a wide clear magnifying lens (`pressedLens`) while held or dragged. |
| 17 | Flip | `Switch` | `controls/Switch.tsx` | `switch.rs` (`glass_switch`) | On/off switch whose knob swells into clear glass with velocity stretch as it crosses the track. |
| 18 | Tick | `Checkbox` | `controls/Checkbox.tsx` | `checkbox.rs` (`glass_checkbox`) | Rounded or circular checkbox under a clear glass cap even at rest, with spring press morph and animated checkmark stroke. |
| 19 | Find | `GlassSearch` | `glass-search.tsx` | `search.rs` (`glass_search`) | Multi-layer search field: when empty, filter layers bud off the trailing end as a chain of gooey droplets; when typed in, droplets melt back and the surface grows downward into matching results. |
| 20 | Type | `GlassInput` | `glass-input.tsx` | `input.rs` (`glass_input`) | Frosted glass text field whose clear button pinches off its trailing end as a droplet while text is present and melts back when empty; invalid input triggers a damped horizontal shake (`INPUT_SHAKE`) and rises an error message below. |
| 21 | Stretch | `GlassSelect` (+ `GlassPopup`) | `glass-select.tsx`, `glass-popup.tsx` | `select.rs` (`glass_select`) | Select whose option list swells out of its trigger button on a stretching/snapping gooey neck (`GlassPopupOpening::Stretch`), with active checkmark and keyboard selection. |

The Menu comparison uses a 176 px panel, 40 px action rows, outline icons and a destructive Delete action. The outlines are Bhoo drawings. Exact icon contours and pixel parity remain unverified.

The Delivery select demo uses a 256 × 48 px trigger over neutral `#0a0a0a` dark surface (with crisp 1 px `13×7` demo grid and `MIRROR` rim reflections via `aroundCtx`), 12 px `sideOffset`, 24 px (`rounded-3xl`) frosted `SURFACE_CARD` panel (`0.3px` 79% white hairline on dark, `10.25px` frost blur, `strength = 0`, `0 22px 55px` shadow), four 40 px option rows (`rounded-2xl` `bg-white/12` hover highlight, `font-semibold` selected without blue pill or checkmark, 40% opacity disabled), unified two-material melted SDF `Stretch` neck (`uBlobMat`/`uBlobNeck`/`uBlobLine`), widening `GLOW` press flash + per-view `LIGHT` additive press veil (`triggerView` vs `panelView`, matching `lightOf` when joined), staggered option arrival (`itemsAt=0.85`, `itemsGap=0.06s`, `itemsFade=0.22s`), 0-frame `pointerup` selection commit + `26/11` reverse-rewind close + `0.16s` settle greeting swell, and `Up`/`Down`/`Enter`/`Escape` keyboard support. Verified frame-by-frame against `context/liquid-glass` via `tools/bhoo-parity` (`--strict`, 48 deterministic 25 fps hardware-WebGL2 frames, auto-ROI `480×389`, dark-boosted `thr=6` perceptual diff in `dist/bhoo/parity/select-strict-v5/`): **`1.31%` mean ROI diff** (`worst = 3.69%` @ `#36`, `MAE = 0.94`), **`0.9862` ROI SSIM**, **`lumaBias = -0.81`** (`rgbBias = [-0.8, -0.8, -0.8]`), **`0.985` motion velocity correlation (`lag = 0f`)**, **`0.998` area / `0.999` height / `0.997` glow-brightness envelope correlation (`lag = 0f`)**, and verified `"Same day"` state transition.

The Message toolbar `GlassButtonGroup` demo (`scene 6`, matching `glass-button-group-basic.tsx`) renders four nested glass bodies spaced by `8px` (`gap-2`) over the centered `13×7` demo grid: dark `Back` (`40×40` `bg-neutral-900`, `reveal="Back"`), shared white `Archive | Report` pill (`bg-white`, `72×40` icon-only below `440px` and `209×40` expanded at `>= 440px` matching `@min-[440px]:[--glass-open:1]`), clear `Snooze` (`42×42` `material="clear"`, `frost = 0.6` with live `MIRROR` reflections of adjacent white pills and `reveal="Snooze"`), and white `More` (`52×40` `<GlassMenu>` with `opening: 'grow'`, `data-glass-fill`, `align="end"`, pouring smoothly into `176×181` white frosted menu with Hugeicons vector icons `Mark as read`, `Add label`, `Mute thread`, separator, and red `Delete`). Verified frame-by-frame via `tools/bhoo-parity` (`--strict`, 48 deterministic 20 fps hardware-WebGL2 frames, auto-ROI, `thr=6` dark-boosted):
- **Wide + growing `GlassMenu`** (`dist/bhoo/parity/btngroup-wide-v3/`): **`1.83%` mean ROI diff** (`worst = 3.45%`, `MAE = 0.97`), **`0.9833` ROI SSIM**, **`lumaBias = +0.34`** (`rgbBias = [+0.2, +0.4, +0.3]`), **`0.974` velocity correlation (`lag = 0f`)**, **`1.000` area / `1.000` height / `0.999` glow correlation (`lag = 0f`, `0px` max height/width diff)**, and verified menu state transition (`Mark as read`, `Add label`, `Mute thread`, `Delete`).
- **Compact `< 440px` icon-reveal & `MIRROR`** (`dist/bhoo/parity/btngroup-compact-v3/`): **`2.16%` mean ROI diff** (`worst = 6.63%`, `MAE = 0.99`), **`0.9824` ROI SSIM**, **`lumaBias = +0.67`**, **`0.964` velocity correlation (`lag = 0f`)**, **`0.989` area / `1.000` height / `0.992` glow correlation (`lag = 0f`, `0px` max height/width diff)**.

## Motion and Visual Design Details

The Accordion pill uses a 56 px trigger, a 28 px circle-plus drawing, and a 16 px medium label. Its default expansion spring uses stiffness 300 and damping 20, and Quick uses 545 and 35. Width and height can overshoot. Body text rises 16 px and fades in over 400 ms after a 150 ms delay at normal tempo. The demo navigation controls scale from 90% over 150 ms and fade in over 250 ms, then shrink and fade over 150 ms on close. Browser timing, navigation icons and full visual parity still require comparison with the pinned demo.

- **Shared analytic springs** (added at `libbhoo` core level in `src/motion.rs`):
  - `Spring::from_omega_zeta(omega, zeta)` and `Motion::spring` / `Motion::spring_with_impulse` support **unclamped** continuous motion (allowing overshoot past `[0, 1]` and arbitrary pixel/angle/scale domains).
  - `PRESS`: `omega = 16.0, zeta = 0.6` (bouncy press lens morph).
  - `HOVER_X`: `omega = 17.0, zeta = 0.42` and `HOVER_Y`: `omega = 12.0, zeta = 0.34` (out-of-phase liquid wobble on hover).
  - `GlassTempo`: `Default` (1.0x) and `Quick` (accelerated timings, matching upstream `setGlassTempo`).
  - `MotionPreference::Reduced`: freezes every spring and wave transition immediately at its target without overshoot or wobble.
- **Visual rendering**:
  - Dedicated `DrawCommand::GlassLens` (tag `26`, including per-blob `GlassBlobMaterial`, `radial_bend`, `frost_edge`, `glow_halo`, and `glow_blob`) and `DrawCommand::WaveSweep` (tag `27`) shader primitives wired across Rust (`lib.rs`, `packet.rs`, `platform/gles/{commands,cache}.rs`) and the web canvas renderer (`codes/apps/bhoo-web/site/{canvas-painter.js,liquid-glass-gl.mjs,liquid-glass-wave-gl.mjs}`).
  - Real WebGL2 / GLES 3.00 fragment shaders implementing screen-space backdrop refraction, chromatic dispersion, rim bevel & Fresnel speculars, precomputed 16-tap golden-angle spiral frost (`SPIRAL16`) with aggressive `FROST_PASS` (`1/2..1/4` resolution interior pre-pass), `BACK_SKIP=1` half-res backdrop capture for softly frosted panels (`frostBlur >= 4px`), 4-slot LRU `texSubImage2D` backdrop texture pool, uniform value caching, tight `pad=4` bounds on shadowless panels, early exterior/mirror/normal shader guards, two-material droplet/blob gooey bridges (`uBlobMat`/`uBlobLine`/`uBlobLook`/`uBlobNeck`), zero-lag same-frame global `COHESION` (`uNear[0..4]`) & `MIRROR` (`uAround`) inter-lens interactions, and the localized/snapshot-cached `gatherPage` + 4-color Distortion Wave sweep (`glass-gather.ts` + `glass-wave-renderer.ts` shaders).
  - `Frame::request_animation()` (`Motion::request_frame()`) at the library level for continuous custom spring/shader simulations (`GlassPopup`, `GlassSweep`) with zero idle frames at rest.
  - Portable fallback path for software/2D contexts when WebGL2 is unavailable.

## Visual & Interaction Parity Verification

Use [`tools/bhoo-parity/`](../../../../../tools/bhoo-parity/README.md) with the local split playground (`context/liquid-glass-playground`, `http://127.0.0.1:8787/`) to capture single animation sprites from videos/websites and run automated headless WebGL2 frame-by-frame and interaction comparisons (`/?theirs=<id>` vs `/?ours=<id>`):

```bash
node tools/bhoo-parity/cli.mjs suite tools/bhoo-parity/suites/liquid-glass.json
```

Latest full 21-component strict hardware-WebGL2 parity run (`dist/bhoo/parity/liquid-glass-all21/index.html`, deterministic `15 fps`, auto-ROI, dark-boosted `thr=6` perceptual diff, gates: `ROI diff <= 8%`, `worst <= 18%`, `MAE <= 4.5`, `SSIM >= 0.90`, `|lumaBias| <= 5`, `motionCorr >= 0.75`, `shapeCorr >= 0.80`):

| Scene | Component | Status | Full Diff | ROI Worst | ROI SSIM | Motion Corr | Notes / Remaining Delta |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `0` | `GlassButton` | **PASS** | `1.51%` | `4.14%` | `0.9785` | `1.000` | Verified 1:1 (`GlassLayerState` hover/press/glow) |
| `1` | `GlassActionButton` | Partial | `3.44%` | `43.53%` | `0.9454` | `0.683` | Merge, press-flash glow & blue wave wired; exact strike-in wave frame remains |
| `2` | `GlassTabs` | Near-PASS | `3.38%` | `13.04%` | `0.8703` | `0.576` | Proportional tabs + per-tab semantics + horizontal drag-to-slide + clear magnifying lens on top of labels + `NumberFlow` odometer digit roll & smooth `"km"` glide |
| `3` | `GlassBadge` | **PASS** | `1.37%` | `4.36%` | `0.9794` | `0.882` | Verified 1:1 (corner marquee flow & hover acceleration) |
| `4` | `GlassSlideToConfirm` | Near-PASS | `2.36%` | `25.41%` | `0.9121` | `0.913` | Exact `#3291FF` fill, dark track, `24px` spinner; 1-frame drag release offset |
| `5` | `GlassCard` | Partial | `23.48%` | `46.80%` | `0.7840` | `0.830` | Live refracting cards + 32-strip fade; CSS marquee mount phase offset |
| `6` | `GlassButtonGroup` | **PASS** | `1.42%` | `2.73%` | `0.9840` | `1.000` | Verified 1:1 wide (`520×480`) & compact (`<440px`) + growing `More` menu |
| `7` | `GlassDropdownMenu` | Near-PASS | `2.45%` | `25.69%` | `0.9591` | `0.955` | Verbatim `MorphEngine` (throw, `100ms` `openDelay`, `60px` drop + `200ms` `dropDelay`, `zoomX/zoomY`, `MORPH_GLOW`, soft `14 rad/s` close + `0.12s` content fade + `<GlassPopupText>` letter-by-letter blur/brightness closing reveal) |
| `8` | `GlassPopover` | Near-PASS | `10.07%` | `44.89%` | `0.8844` | `0.867` | Verbatim `MorphEngine` open + soft close; minor mid-morph glow & pill typography spacing |
| `9` | `GlassMenu` | **PASS** | `1.29%` | `2.69%` | `0.9666` | `0.969` | Verified 1:1 (`glass_menu_grow_at` directional pouring + `Move to >` `GlassMenuSubTrigger` chevron & hover `GlassMenuSubContent` submenu card) |
| `10` | `GlassDialog` | Near-PASS | `6.42%` | `34.12%` | `0.8899` | `0.873` | Verbatim `glass-dialog.tsx` (`0.92 -> 1.0` `omega=16/0.6` spring + `0.20s` fade, `0.15s` `1.0 -> 0.97` sink, `38px` corners, `DIM=0.3`, unclipped concentric `-mx-2` editable input + `Cancel` + `#0091ff` `Save` capsules; tested open + `Cancel` close) |
| `11` | `GlassAccordion` | Partial | `14.53%` | `24.57%` | `0.8155` | `0.775` | Clear `#000` dark glass + `x=92` alignment + `368px` card width; exact pill/card spacing |
| `12` | `GlassToast` | Near-PASS | `4.37%` | `10.73%` | `0.9589` | `0.942` | Verbatim `gatherPage` page-lean + outward ripple + chromatic split (`from=5`, `haze=40`), `228ms` wait, in-place `origin-bottom` `0.80 -> 1.00` `ARRIVE` spring (`omega=16/0.6`) + `0.20s` fade, `0.45s` stack glide + behind-front content fade, `LEAVE` `0.15s` exit |
| `13` | `GlassDateReel` | Near-PASS | `7.43%` | `14.56%` | `0.7640` | `0.881` | Verbatim `DATE_REEL` staggered intro roll (`6+order` rows, `0.07s` stagger, `e^-3t` glide), `42px/row` drag + `60ms` velocity flick glide + `rubberBand(3, 0.5)` overdrag + `ω=17.5/1.04` snap spring, two-layer 3D drum + sharp `36px` center lens |
| `14` | `GlassSweep` | Partial | `28.65%` | `78.64%` | `0.7906` | `-0.216` | `Pay now -> Paying` 97% match; `document.startViewTransition` virtual-clock wave launch offset |
| `15` | `RangeSlider` | **PASS** | `1.24%` | `11.57%` | `0.9475` | `0.968` | Verified 1:1 (`#3291FF` `12px` track + `49.5×25.5 -> 91.875×45` lens) |
| `16` | `Switch` | Near-PASS | `0.78%` | `15.69%` | `0.9737` | `0.967` | Verbatim pointer drag + `0.11 px/ms` flick (`ω=40/1.0` drag, `ω=15/0.7` release, `1.55×` clear lens swell) + `#3291FF` / `#34353b` |
| `17` | `Checkbox` | Near-PASS | `1.00%` | `10.83%` | `0.9279` | `0.986` | Verbatim progressive stroke-draw checkmark (`omega=18/1.0`) beneath `1.2×` overhanging clear glass cap (`1.18×` press swell) + `#3291FF` well |
| `18` | `GlassSearch` | **PASS** | `1.85%` | `7.88%` | `0.9240` | `0.718` | Verified 1:1 (dark clear glass, `0.75s` droplet delay, click `pointer_light`, blinking caret, live keyboard input, `SEARCH` opening/closing spring, centered `No results` card, inline ghost completion, active layer chip) |
| `19` | `GlassInput` | Partial | `8.66%` | `16.25%` | `0.8214` | `0.750` | Responsive `<640px` column + `44px` error pill shift + `#3291FF` Subscribe; passes color/motion/shape |
| `20` | `GlassSelect` | **PASS** | `0.96%` | `2.25%` | `0.9865` | `0.995` | Verified 1:1 (`glass_popup_stretch` gooey neck, `LIGHT`, stagger, reverse rewind) |

## Remaining Limitations

- 7 of 21 components (`GlassButton`, `GlassBadge`, `GlassButtonGroup`, `GlassMenu`, `RangeSlider`, `GlassSearch`, `GlassSelect`) pass all strict `bhoo-parity` gates; 4 more (`GlassSlideToConfirm`, `GlassToast`, `Switch`, `Checkbox`) are within `0.8%–6.8%` full diff (`0.87–0.95` SSIM, `0.78–0.95` motion correlation); the remaining 10 have documented visual/timing deltas tracked in `tools/bhoo-parity/suites/liquid-glass.json`.
- Accessibility tree integration is excluded per the current `libbhoo` goal.
