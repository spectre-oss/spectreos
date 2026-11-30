# Building libbhoo apps across platforms

Put UI state and rendering in the app's library crate. Give each platform entry
point the same state model and have it translate input, window size, and host
events into that model. Put platform I/O behind a small interface and keep
blocking USB, filesystem, or network calls off the render thread.

## Choose a host

| Target | Renderer and host | What to verify |
| --- | --- | --- |
| Linux Wayland, x86-64 or ARM64 | Enable libbhoo's `wayland` feature and use `bhoo::window`. This creates an EGL surface and an OpenGL ES 3 context. | Run on the target architecture in an active compositor session. Check graphics driver, scale, text, input, and device permissions. |
| Browser and WebXDC | Build the shared app library for `wasm32-unknown-unknown` and paint the Bhoo command packet with the Canvas2D host. | Test desktop and mobile sizes, fonts, pointer and keyboard input, and reduced motion. Bundle every asset for WebXDC and use a simulated backend where the sandbox lacks the device API. |
| macOS and Windows | The shared core and browser preview can be reused. A native package needs a platform window, input integration, and a renderer that consumes Bhoo draw commands. | Build, sign, and test on the actual target before advertising a native build. The Linux `wayland` feature does not provide these desktop runners. |

`codes/utils/spectre-installer` is an example of shared Rust app state with
separate native Wayland and app-only WebDebug entry points. The native host
calls the USB stack directly. WebDebug and WebXDC use a simulated install.

## Build and verify

From `codes/utils/spectre-installer`:

```sh
cargo build --locked --release --features native-wayland --bin spectre-installer-wayland
./target/release/spectre-installer-wayland --preview

rustup target add wasm32-unknown-unknown
cargo build --locked --release --lib --target wasm32-unknown-unknown
cargo test-web
```

Build the native binary on an appropriate Linux baseline, or use a linker
targeting a specific glibc version. With Zig, a linker wrapper can execute
`zig cc -target x86_64-linux-gnu.2.35 "$@"`. Point
`CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER` at that executable and pass
`--target x86_64-unknown-linux-gnu` to Cargo. For ARM64 use a matching
target triple and toolchain. Inspect the released binary with
`readelf --version-info` and verify it on the oldest system you support.
The native GLES path loads the system's Wayland, EGL, and GPU driver libraries.

In CI, compile the shared crate and WebAssembly separately from the native
host. Smoke-test native rendering with Weston and surviving input and resize
cases with a real compositor. Exercise browser and WebXDC layouts independently.
Keep captures of wide and narrow screens, and publish checksums alongside the
binaries you tested.

## GPU and text

Use the existing native GLES renderer for textures, text atlases, and clipping.
For a fullscreen effect, `window::run_with_background` runs a GLSL ES 3.00
fragment shader before the UI using the window's EGL context. Declare
`u_time` and `u_res` in the fragment shader. The runner provides their values. Pace frames with `Frame::wake_at`,
respect reduced motion, and measure frame time on the weakest GPU you support.
Avoid regenerating an image or shaping unchanged text in each frame.

The native renderer shapes text with HarfRust and rasterizes glyphs into an
atlas. The web renderer uses Canvas text. Bundle the same licensed typeface for
both hosts and select it explicitly so system defaults do not change the
design. Compare wrap points and baselines at 1× and 2× scale. Browser and
native text rasterization may produce slightly different pixels even with the
same font.

Shiraz's GPU backend and benchmarks are useful references for measuring frame
pacing and reducing uploads. They serve the Android compatibility runtime.
Keep them separate from libbhoo's renderer unless both projects have a concrete
shared graphics requirement and comparable measurements.
