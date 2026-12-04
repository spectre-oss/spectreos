# Wisp Animation Benchmark & Optimization Plan (Low-End CPUs & Software Rendering)

This plan is authored prior to any animation code changes. It defines the hardware/software test setup, CPU-rendering verification, repeatable workloads, telemetry and presentation metrics, profiling methodology, and optimization acceptance criteria for Wisp animations — starting with **Recents** (**Slide**, **Cube**, and **Tilt** styles across open, real horizontal swipe, and close) with **App Drawer** and **Notification Shade** as regression checks.

---

## 1. Device & Host Setup

### Target Availability Check
Before running host benchmarks, check for attached real low-end Linux phone targets (`adb devices`, `ssh poco-f1`, `ssh pixel-4a` at `172.16.42.1`).
- **Observed on 2026-12-03**: No ADB device attached and `172.16.42.1` (`poco-f1` / `pixel-4a`) is unreachable (`Destination Net Unreachable` / SSH timeout).
- Therefore, baseline and before/after measurements are collected using reproducible **software-rendered host runs** under an isolated headless Wayland compositor (`weston 15.0.1`), while extending Wisp's native DRM/KMS compositor benchmark (`WISP_BENCH=1` / `WISP_PERF=1` in `src/compositor.rs`) with the same scenarios and percentile/deadline telemetry so on-device runs can be compared cleanly when hardware is attached.

### Host Environment (Recorded per Run)
Every benchmark JSON report records the live values at runtime:
- **CPU**: `<CPU>` (6 physical cores / 12 logical threads, `x86_64`)
- **OS / Kernel**: Arch Linux, Linux `7.3.6-arch1-2`
- **Wayland Compositor**: `weston 15.0.1` (`--backend=headless --renderer=pixman --no-config --shell=desktop --idle-time=0 --width=1200 --height=2000 --scale=2 --refresh-rate=60000`)
- **Output Geometry & Refresh Rate**: Logical `400 × 832` (matching Poco F1 `1080 × 2246 @ 2.7` logical layout and `test/recents-round-trip.md`), integer Wayland scale `2`, physical `800 × 1664` (`1.33 Mpx`), refresh rate `60.000 Hz` (`16.667 ms` frame budget, read live from `wp_presentation` / `wl_output`).
- **Font**: `/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf` (pinned via `BHOO_FONT`).
- **Build Settings**: `cargo build --manifest-path codes/apps/wisp/Cargo.toml --locked --release --features bench --bin wisp-bench` with a task-specific `CARGO_TARGET_DIR=<HOME>/spectreos/dist/cargo/wisp-anim-bench` (removed after final validation).

### Separate Reporting Profiles
Emulated / CPU-constrained host runs are **never** mixed with unconstrained host software runs or real device results. Every report keeps them in separate tables:

1. **Host Software (Unconstrained `llvmpipe`)**:
   - `LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe` (default Mesa `llvmpipe` thread pool across host cores).
   - Measures full software GLES3 rasterization and Wisp UI/command cost without artificial cgroup throttling.
2. **CPU-Constrained Low-End Software (`1-core / 1-thread llvmpipe`)**:
   - Pinned to a single host CPU (`taskset -c 0`), single-threaded Mesa software rasterizer (`LP_NUM_THREADS=1`), and optionally bounded via `systemd-run --user --scope -p CPUQuota=100%` (ensuring <= 1.0 CPU core total across all threads).
   - Simulates low-end Linux phone CPU fallback pressure (e.g. budget ARM Cortex-A53/A55 without hardware GLES acceleration) where frame times cross the `16.67 ms` 60 Hz deadline.
3. **Real Device DRM/KMS (`WISP_BENCH=1`, when attached)**:
   - Run directly on device DRM/KMS (`--features compositor`) with `WISP_BENCH=1 WISP_PERF=1`; reported in its own table with exact SoC, DRM mode resolution, scale, GPU/CPU renderer, and actual refresh rate.

---

## 2. Verifying CPU Rendering

Software rendering is verified **both** at environment setup and programmatically inside the active GLES3 context before measurement begins:
1. Environment variables set explicitly: `LIBGL_ALWAYS_SOFTWARE=1` and `GALLIUM_DRIVER=llvmpipe`.
2. Immediately after EGL/GLES3 context creation, `wisp-bench` queries `GL_VENDOR`, `GL_RENDERER`, and `GL_VERSION` directly via `glow::Context::get_parameter_string`.
3. When `--require-software` is passed (default in the benchmark script), `wisp-bench` **fails fast with a non-zero exit code** unless `GL_RENDERER` (case-insensitive) contains `llvmpipe`, `softpipe`, or `swrast`.
4. All three GL strings, `LP_NUM_THREADS`, `taskset` CPU affinity mask (`sched_getaffinity`), CPU model, core count, Weston logical/physical dimensions, scale, and compositor-reported refresh rate (`refresh_hz`, `frame_budget_ms`) are written into the raw JSON output.

Verified on this host prior to planning:
`OpenGL ES 3.2 Mesa 26.3.1-arch1.3 / llvmpipe (LLVM 23.1.5, 256 bits)`.

---

## 3. Repeatable Workload Design

To make before/after comparisons strictly apples-to-apples:
- **Isolated XDG Environment**: Fresh temporary `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME`, and `XDG_RUNTIME_DIR` per invocation so host `~/.config/wisp/*.conf` never leaks persisted animation scale, theme, or Recents style.
- **Pinned Shell State**:
  - `anim_scale = 1.0x` (`anim_scale_idx = 2`), `reduced_motion = false`
  - `WISP_DISPLAY_CORNER_RADIUS = 26`
  - `dark_theme = false` (default Wisp palette), `wallpaper_idx = 0` (procedural obsidian/slate/sand preset)
  - `lockscreen.locked = false`, civil clock pinned to `12:00` (`set_clock_hm(12, 0)`), `desktop_registry.apps` cleared so host-installed `.desktop` files do not vary across machines
  - Deterministic sample notifications (4 fixed notifications for Notification Shade)
  - Upfront `prewarm_images` (all built-in high-res icons) and `prewarm_layers(phys_size, 2)` — identical to `src/compositor.rs` boot pre-warming.
- **Two Fixed Recents Scenes**:
  - **Light Recents (`light`, 3 cards)**: `[Contacts, Clock, Calculator]` — lightweight cards with modest geometry/text counts.
  - **Heavy Recents (`heavy`, 8 cards)**: `[Settings, Browser, Gallery, Music, FDroid, Messaging, Phone, Calendar]` — dense built-in live apps with lists, grids, icons, and text, completely deterministic (no host filesystem reads).
- **Warm-up & Repeated Runs**:
  - Each scenario runs **1 untimed warm-up iteration** (populating glyph/shape caches, shaders, and Mesa JIT LLVM pipelines) followed by **5 timed repetitions (`--repeats 5`)**.
  - Results report per-run raw data plus the median (and min/max) across repeats.

---

## 4. Scenarios (Single-Transition vs Continuous Stress)

Single-transition results and continuous stress results are measured and reported **separately**.

### A. Single-Transition Scenarios (Primary)
Each single-transition scenario resets to a deterministic settled starting state, injects the scripted trigger or touch sequence, and measures every presented frame until the animation settles cleanly:

| Category | Scenario ID | Style | Scene | Action / Scripted Input |
|---|---|---|---|---|
| Recents Open | `recents_open_slide_light`, `recents_open_slide_heavy` | Slide | light / heavy | From Home -> `open_overview_now(t)` (380 ms horizontal entry) |
| Recents Swipe | `recents_swipe_slide_light`, `recents_swipe_slide_heavy` | Slide | light / heavy | Settled Overview at card 0 -> real touch drag right (`x: 90 -> 330, y: 420` over 180 ms in 16 ms touch steps, release) -> `OverviewGlide` settle to card 1 -> reverse drag left (`x: 330 -> 90, y: 420` over 180 ms, release) -> settle back to card 0 |
| Recents Close | `recents_close_slide_light`, `recents_close_slide_heavy` | Slide | light / heavy | From settled Overview -> `go_home_now(t)` (240 ms exit slide + Home fade) |
| Recents Open | `recents_open_cube_light`, `recents_open_cube_heavy` | Cube | light / heavy | Same open sequence with `RecentsAnimation::Cube` |
| Recents Swipe | `recents_swipe_cube_light`, `recents_swipe_cube_heavy` | Cube | light / heavy | Same real touch swipe + glide with `RecentsAnimation::Cube` |
| Recents Close | `recents_close_cube_light`, `recents_close_cube_heavy` | Cube | light / heavy | Same close sequence with `RecentsAnimation::Cube` |
| Recents Open | `recents_open_tilt_light`, `recents_open_tilt_heavy` | Tilt | light / heavy | Same open sequence with `RecentsAnimation::Tilt` |
| Recents Swipe | `recents_swipe_tilt_light`, `recents_swipe_tilt_heavy` | Tilt | light / heavy | Same real touch swipe + glide with `RecentsAnimation::Tilt` |
| Recents Close | `recents_close_tilt_light`, `recents_close_tilt_heavy` | Tilt | light / heavy | Same close sequence with `RecentsAnimation::Tilt` |
| Regression | `drawer_open_close` | — | — | From Home -> open App Drawer (`340 ms`) -> settle -> close App Drawer (`260 ms`) |
| Regression | `shade_open_close` | — | — | From Home -> open Notification Shade + QS (`stage 2`, `380 ms`) -> settle -> close (`stage 0`, `280 ms`) |

### B. Continuous Stress Scenarios (Reported Separately)
Zero-gap back-to-back animations driven continuously for a fixed cycle count (matching and extending `WISP_BENCH=1` in `src/lib.rs:2767`):
- `stress_recents_slide_heavy`: Continuous open -> swipe right -> swipe left -> close loop (Slide, heavy 8-card scene, 3 full cycles).
- `stress_recents_cube_heavy`: Same continuous loop for Cube (heavy 8-card scene, 3 full cycles).
- `stress_recents_tilt_heavy`: Same continuous loop for Tilt (heavy 8-card scene, 3 full cycles).
- `stress_mixed_suite`: Extended `drive_benchmark_step` sequence exercising Drawer, Shade, Settings, Home, and Recents (open, swipe, close) across Slide, Cube, and Tilt.

---

## 5. Metrics & Telemetry

For every presented frame in an active animation window:
- **Presentation Intervals (`present_dt_ms`)**: Computed from consecutive `wp_presentation_feedback::Presented` timestamps (`tv_sec * 1e9 + tv_nsec` on Weston's `CLOCK_MONOTONIC_RAW` clock; on DRM device, consecutive hardware VBlank timestamps/sequences).
  - **Average FPS**: `1000.0 / mean(present_dt_ms)` (and total presented frames / animation wall duration).
  - **p50 / p95 / p99 presentation intervals (ms)**: Exact empirical percentiles over all in-animation presented frame intervals.
  - **Missed Refresh Deadlines**: Count and percentage of frames where `present_dt_ms > frame_budget_ms * 1.25` (or presentation `seq` delta `> 1` / discarded feedback event). Frame budget uses the actual reported refresh rate (`1000.0 / refresh_hz`, e.g., `16.667 ms` at 60 Hz).
- **Wisp Process CPU Time per Animation**:
  - `cpu_process_ms`: `clock_gettime(CLOCK_PROCESS_CPUTIME_ID)` delta across the animation (includes all threads, including Mesa `llvmpipe` worker threads).
  - `cpu_user_ms` and `cpu_sys_ms`: `getrusage(RUSAGE_SELF)` deltas.
  - `cpu_ms_per_frame`: `cpu_process_ms / presented_frames`.
- **Per-Frame Pipeline Breakdown (mean & p95 in ms)**:
  - `ui_ms`: `bhoo::Ui::frame_into` + `WispShell::show` (animation sampling, gesture handling, layout, draw-command generation).
  - `render_record_ms`: `bhoo::GlesRenderer::render` (atlas prep, command execution, GLES3 draw/FBO calls before `glFinish`).
  - `gl_finish_ms`: `glFinish()` wait (forces Mesa `llvmpipe` software rasterization to complete inside the measured render bucket instead of leaking into `eglSwapBuffers`).
  - `render_total_ms`: `render_record_ms + gl_finish_ms`.
  - `submit_ms`: `wp_presentation.feedback` + `eglSwapBuffers` + `wl_display.flush` (buffer handoff and compositor frame pacing).
- **Scene Complexity Counters (mean & max per frame)**:
  - `cmds` (`DrawCommand` count), `quads`, `flushes`, `layers` (offscreen FBO binds), `glyph_rows`, `image_rows`.

---

## 6. Profiling & Instrumentation Overhead Verification

Before choosing any optimization:
1. **Identify the worst scenario** from the baseline results (highest missed deadlines, worst p95/p99 presentation intervals, and highest `cpu_process_ms`).
2. **Measure instrumentation overhead**: Run the worst scenario with `--telemetry=full` (per-frame `Instant`, `glFinish`, `GlesRenderStats`) vs `--telemetry=minimal` (no per-frame `glFinish` or fine-grained timers; only animation wall time, presentation timestamps, and process CPU time) and record the delta.
3. **CPU sampling profile with `gprofng`**:
   - Build a release binary with debug symbols (`CARGO_PROFILE_RELEASE_DEBUG=true`) in the task-specific target directory.
   - Profile the worst scenario under `gprofng collect app -p on` (timer-based CPU sampling, works without root / `perf_event_paranoid=2`) and inspect top functions via `gprofng display text -functions` and `-callers-callees`.
   - Explicitly account for CPU time across:
     - animation sampling
     - layout and `WispShell::show` draw-command generation
     - GLES command execution / state flushes / offscreen FBO layers
     - `llvmpipe` software rasterization & fragment shading
     - texture uploads / mipmap generation / copies
     - unnecessary redraws or duplicate command replays.

---

## 7. Exact Commands

All task-specific builds use `CARGO_TARGET_DIR=<HOME>/spectreos/dist/cargo/wisp-anim-bench`.

### Build benchmark binary (release)
```sh
CARGO_TARGET_DIR=<HOME>/spectreos/dist/cargo/wisp-anim-bench \
  cargo build --manifest-path codes/apps/wisp/Cargo.toml \
  --locked --release --features bench --bin wisp-bench
```

### Run reproducible software-rendering benchmark (both host profiles)
```sh
python3 tools/bench-wisp-animations.py \
  --target-dir <HOME>/spectreos/dist/cargo/wisp-anim-bench \
  --profile both \
  --repeats 5 \
  --output <HOME>/spectreos/dist/wisp-bench/baseline
```
*(Runs isolated `weston --backend=headless --renderer=pixman --no-config --shell=desktop --idle-time=0 --width=1200 --height=2000 --scale=2 --refresh-rate=60000` with `LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe`, first unconstrained and second under `taskset -c 0 LP_NUM_THREADS=1 systemd-run --user --scope -p CPUQuota=100%`.)*

### Measure instrumentation overhead
```sh
python3 tools/bench-wisp-animations.py \
  --target-dir <HOME>/spectreos/dist/cargo/wisp-anim-bench \
  --profile lowend \
  --scenarios recents_swipe_cube_heavy \
  --repeats 5 \
  --overhead-check \
  --output <HOME>/spectreos/dist/wisp-bench/overhead
```

### Profile the worst scenario (`gprofng`)
```sh
CARGO_TARGET_DIR=<HOME>/spectreos/dist/cargo/wisp-anim-bench \
  CARGO_PROFILE_RELEASE_DEBUG=true \
  cargo build --manifest-path codes/apps/wisp/Cargo.toml \
  --locked --release --features bench --bin wisp-bench

python3 tools/bench-wisp-animations.py \
  --target-dir <HOME>/spectreos/dist/cargo/wisp-anim-bench \
  --profile lowend \
  --scenarios stress_recents_cube_heavy \
  --repeats 1 \
  --gprofng \
  --output <HOME>/spectreos/dist/wisp-bench/profile
```

### Capture matched-progress visual frames & compare before vs after
```sh
python3 tools/bench-wisp-animations.py \
  --target-dir <HOME>/spectreos/dist/cargo/wisp-anim-bench \
  --profile host \
  --capture-dir <HOME>/spectreos/dist/wisp-bench/captures-before

# After optimization:
python3 tools/bench-wisp-animations.py \
  --target-dir <HOME>/spectreos/dist/cargo/wisp-anim-bench \
  --profile host \
  --capture-dir <HOME>/spectreos/dist/wisp-bench/captures-after \
  --compare-captures <HOME>/spectreos/dist/wisp-bench/captures-before
```

### Run on a real device (when attached via SSH)
```sh
WISP_BENCH=1 WISP_PERF=1 WISP_UNLOCKED=1 WISP_SCALE=2.7 ./wisp
```

### Run unit tests and feature checks
```sh
CARGO_TARGET_DIR=<HOME>/spectreos/dist/cargo/wisp-anim-bench \
  RUST_MIN_STACK=16777216 cargo test --manifest-path codes/apps/wisp/Cargo.toml --locked
CARGO_TARGET_DIR=<HOME>/spectreos/dist/cargo/wisp-anim-bench \
  cargo check --manifest-path codes/apps/wisp/Cargo.toml --locked --features compositor
CARGO_TARGET_DIR=<HOME>/spectreos/dist/cargo/wisp-anim-bench \
  cargo check --manifest-path codes/apps/wisp/Cargo.toml --locked --features wayland
```

### Clean up task-specific Rust target directory after validation
```sh
rm -rf <HOME>/spectreos/dist/cargo/wisp-anim-bench
```

---

## 8. Optimization Acceptance Criteria

An optimization is accepted only if **all** of the following hold on the identical release build and workload:
1. **Fewer missed refresh deadlines** (count and % of frames exceeding the actual refresh budget) on the target bottleneck scenarios, especially under the low-end CPU-constrained software profile.
2. **Lower Wisp process CPU cost (`cpu_process_ms` and `cpu_ms_per_frame`)** on the same workload, verified across 5 repeated runs (median improvement clearly exceeding run-to-run noise).
3. **Improved or non-regressed tail pacing (`p95` and `p99` presentation intervals)** reported alongside `p50` and average FPS.
4. **No regressions** on App Drawer (`drawer_open_close`), Notification Shade (`shade_open_close`), or Slide Recents.
5. **Visual & behavioral fidelity preserved**:
   - Existing Slide, Cube, and Tilt styles, animation durations/curves, touch swipe gesture response (`OverviewHorizontal`, `OverviewGlide`), and reduced-motion (`anim_scale = 0` / `MotionPreference::Reduced`) remain intact.
   - Verified via `cargo test` (including gesture and reduced-motion tests) and **matched-progress frame-by-frame pixel comparisons** against baseline captures (reporting exact max channel diff and differing pixel percentages for every checkpoint).
   - Any optimization that would simplify visual appearance for CPU fallback is **not** silently enabled; it would be proposed separately with explicit visual and performance tradeoffs.
