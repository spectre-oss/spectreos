# `bhoo-parity` — Animation Sprite Extractor, Background Frame Comparator & Interaction Verifier

`tools/bhoo-parity/` is a standalone Node.js + Playwright (headless Chromium WebGL2) + `ffmpeg` tool for `libbhoo` component and animation parity work.

## Capabilities

1. **Video → One Sprite Sheet (`video-sprite`)**
   - Uses `ffprobe` + `ffmpeg` to extract frames from any `.mp4` / `.webm` / `.mov` / `.gif` video.
   - Measures frame-to-frame motion velocity (`analyzeMotion`) to automatically locate motion onset, peak velocity, settle frame, and active duration.
   - Supports `--auto-trim` to strip static leading/trailing frames around an animation.
   - Outputs ONE labeled sprite sheet (`sprite.png`), ONE raw grid sprite (`sprite-raw.png`), `frames.json`, and a self-contained interactive `inspector.html` scrubber.

2. **Website → One Sprite Sheet (`web-sprite`)**
   - Launches headless Chromium with **auto hardware GPU WebGL2** (`ANGLE` / `gl-egl` on Linux, automatic SwiftShader fallback, or `--software` to force SwiftShader) for ~15–20 ms screenshots instead of multi-hundred-millisecond software stalls.
   - Supports **deterministic virtual-clock frame stepping** (`--deterministic-fps <n>`, default `20` fps; `--realtime` opt-out): freezes `performance.now`, `Date.now`, `requestAnimationFrame`, `setTimeout`, and `setInterval` after page load and sub-steps in `<= 16.67 ms` ticks so `REF` and `OURS` capture exact synchronized frames (`0.00 ms` skew, zero dropped frames) at 20–60 fps!
   - Executes deterministic scripted interactions (`move`, `hover`, `down`, `up`, `click`, `press`, `drag`, `wheel`, `type`, `key`, `wait`, `snapshotState`, `eval`) using viewport coordinates (`x, y`), normalized coordinates (`rx, ry`), center-relative offsets (`cx, cy`), CSS selectors (`selector`), or semantic labels (`label` — matches both DOM text/ARIA and `libbhoo`'s `window.__bhooParity.semantics`!).
   - Captures frames synchronously into ONE sprite sheet (`sprite.png`, `sprite-raw.png`, `frames.json`, `inspector.html`) with event markers, motion curves, state snapshots, and console/page error telemetry.

3. **Background Headless 1:1 Frame, Color & Animation Compare (`compare`)**
   - Compares any **REF** (`https://...` / `http://...` website, local video file, or previously extracted sprite folder) against **OURS** (`libbhoo` URL or sprite folder) in the background with identical scripted interactions.
   - **Auto-ROI cropping** (crops away surrounding flat/black background to the tight union bounding box of active component pixels + 20 px pad, opt-out via `--no-crop-roi`) so empty dark margins never dilute diff percentages.
   - **Strict dark-mode perceptual color diff** (default `thr = 6` with **1.5× low-luma `< 48` boost**), measuring `roiChangedPct`, `roiMae`, `roiActiveMae`, `roiLumaBias`, `roiRgbBias [ΔR, ΔG, ΔB]`, `roiP95Delta`, `roiSsim`, and `diffBbox`.
   - **Color-signed 5× amplified DIFF heatmap** with top legend bar: `ORANGE/YELLOW` = OURS brighter, `CYAN/BLUE` = OURS darker, `MAGENTA` = hue/channel shift — exposing subtle dark-surface tint, rim, and glow errors at a glance.
   - **Silhouette & glow-brightness envelope tracking** (`analyzeFrameShape`): compares active pixel area (`areaCorr`), silhouette height/width (`heightCorr`, `maxHeightDiff`, `maxWidthDiff`), centroid drift (`maxCentroidShift`), and mean glow luma (`glowLumaCorr`) over time.
   - Verifies **strict 9-gate visual, color, animation & interaction parity**:
     - Zero console / uncaught page / WASM errors (`zero_runtime_errors`)
     - WebGL2 context active (`webgl2_context`)
     - ROI frame-by-frame pixel & SSIM tolerances (`roi_pixel_parity`: `mean <= 8%`, `worst <= 18%`, `MAE <= 4.5`, `SSIM >= 0.90`)
     - Signed brightness & RGB tint neutrality (`color_and_brightness_parity`: `|lumaBias| <= 5.0`, `glowLumaCorr`)
     - Visual motion response to the same gesture (`interaction_visual_response`)
     - Motion-curve Pearson correlation & frame lag (`animation_motion_curve`)
     - Silhouette & brightness envelope parity (`animation_shape_and_glow_envelope`)
     - Before → After rendered text & control state transitions (`interaction_state_transition`, optional `--expect-text`)
   - Outputs ONE unified stacked ROI comparison sprite (`combined-sprite.png`: legend + `REF` / `OURS` / `DIFF` rows with 2× legible `#idx tS ROI% L±x S:ssim` headers), individual sprites, `report.json`, and an interactive `comparison.html` viewer (Side-by-Side, Swipe Curtain, Onion Skin, Full Combined Sprite, clickable dual motion/area/diff SVG charts, keyboard stepping).

4. **Multi-Scenario Parity Suite (`suite`)**
   - Runs a JSON suite of component/interaction scenarios sharing a single headless Chromium instance (e.g. [`suites/liquid-glass.json`](suites/liquid-glass.json)) and emits a unified `index.html` dashboard + `suite-report.json`.

5. **Background File Watcher (`watch`)**
   - Watches `libbhoo` source / shader / playground files, optionally runs `--build-cmd` on edit, re-runs headless frame-by-frame comparisons automatically in the background, logs live `IMPROVED` / `REGRESSED` metric deltas, appends `history.jsonl`, and updates `latest/comparison.html`.

---

## Quick Start

### 1. Extract an animation sprite from a video
```bash
node tools/bhoo-parity/cli.mjs video-sprite /path/to/reference.mp4 \
  --fps 20 --auto-trim --cols 8 \
  --out dist/bhoo/parity/ref-video
```

### 2. Capture an interactive website animation into one sprite
```bash
node tools/bhoo-parity/cli.mjs web-sprite "http://127.0.0.1:8787/?theirs=14" \
  --width 520 --height 420 --fps 12 --post-wait-ms 2200 \
  --actions "click:label=Pay now" \
  --out dist/bhoo/parity/theirs-sweep
```

### 3. Compare reference (website or video) vs `libbhoo` headlessly
```bash
# Website vs libbhoo (strict 25fps deterministic virtual-clock + auto-ROI)
node tools/bhoo-parity/cli.mjs compare --strict \
  --name "GlassSelect" \
  --ref "http://127.0.0.1:8787/?theirs=20" \
  --ours "http://127.0.0.1:8787/?ours=20" \
  --width 520 --height 560 \
  --deterministic-fps 25 --max-frames 48 \
  --pre-ms 40 --post-ms 520 \
  --expect-text "Same day" \
  --actions '[{"type":"click","label":"Choose a speed","cx":0,"cy":14,"holdMs":80},{"type":"wait","ms":760},{"type":"move","label":"Same day","cx":0,"cy":148,"steps":3,"holdMs":160},{"type":"click","label":"Same day","cx":0,"cy":148,"holdMs":80}]' \
  --out dist/bhoo/parity/select-strict-v5

# Video vs libbhoo (aligned at animation motion onset)
node tools/bhoo-parity/cli.mjs compare \
  --ref /path/to/reference.mp4 \
  --ours "http://127.0.0.1:8787/?ours=14" \
  --actions "click:label=Pay now" \
  --align-motion \
  --out dist/bhoo/parity/video-vs-bhoo
```

### 4. Run the Liquid Glass parity suite
```bash
node tools/bhoo-parity/cli.mjs suite tools/bhoo-parity/suites/liquid-glass.json \
  --out dist/bhoo/parity/liquid-glass-suite
```
Open `dist/bhoo/parity/liquid-glass-suite/index.html` or any scenario's `comparison.html` / `combined-sprite.png`.

### 5. Watch `libbhoo` files and compare in the background on every edit
```bash
node tools/bhoo-parity/cli.mjs watch \
  --ref "http://127.0.0.1:8787/?theirs=1" \
  --ours "http://127.0.0.1:8787/?ours=1" \
  --actions "click:center-12,0" \
  --watch codes/libs/libbhoo/src \
  --watch codes/apps/bhoo-web/site \
  --out dist/bhoo/parity/watch-action-btn
```

### 6. Run the self-test suite
```bash
node tools/bhoo-parity/test.mjs
```

---

## Action Shorthand & JSON Script Reference

Inline `--actions` shorthand (semicolon-separated):
- `wait:200`
- `hover:center` / `move:center+40,-20`
- `click:center` / `click:label=Pay now` / `click:selector=.btn`
- `press:center:260` (press & hold `260ms`, then release)
- `drag:center+0,-20->center+0,110:320`
- `wheel:center:120`
- `type:hello` / `key:Enter`

Or pass a JSON array or path to a `.json` file with full step objects (`type`, `cx`/`cy`, `rx`/`ry`, `x`/`y`, `selector`, `label`, `from`, `to`, `steps`, `durationMs`, `holdMs`, `holdEndMs`, `release`, `snapshotAfter`).

---

## Output Files

- `sprite.png` — single labeled contact sheet with frame index, timestamp, and event/peak tags
- `sprite-raw.png` — zero-padding lossless grid sprite (re-importable via `--ref <dir>` or `sliceSprite()`)
- `combined-sprite.png` — single stacked `REF` / `OURS` / `DIFF` comparison sheet with `%diff` and `SSIM` headers
- `frames.json` / `report.json` — machine-readable timestamps, per-frame metrics, motion curves, state snapshots, and parity check results
- `inspector.html` / `comparison.html` — standalone interactive frame-by-frame HTML viewers (work directly via `file://` URLs with zero server required)
