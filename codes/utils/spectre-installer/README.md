# SpectreOS Installer

Desktop installer prototype for Google Pixel 4a and Poco F1. The Linux desktop
binary opens a native libbhoo window on Wayland and uses Rust USB Fastboot.

## Debug the app in its own frame

From this directory, run `cargo test-web` and open http://127.0.0.1:8789/.
The page contains just the app canvas. Click **Check connection** to exercise
the simulated detection flow without USB or a connected phone.

For the browser smoke test, start Chromium with
`--remote-debugging-port=9792 about:blank` and run
`node test/web-smoke.mjs` using Node.js with WebSocket support. Set
`SCREENSHOT` to save a capture of the resulting frame.

## Check a real phone

Run the Wayland Linux x86-64 binary from a Wayland session. It draws with
libbhoo's EGL/OpenGL ES 3 renderer and uses the locally vendored
[fastboot-rs](https://github.com/boardswarm/fastboot-rs) protocol and nusb to
speak USB Fastboot directly. The host needs its Wayland and EGL graphics
libraries, a supported system font, and permissions to access the phone's USB
device.

The native window reads the device count, selected product, bootloader lock and
Fastboot mode. Image verification, downloads, and writing phone partitions
are still pending. The native window renders the Aurora Veil background in GLES and draws the
wizard, artwork, phone frames and installation preview with libbhoo. Use
`spectre-installer-wayland --preview` to exercise the simulated install without
USB. The normal launch reads USB Fastboot.

To build the native binary:

```sh
cargo build --locked --release --bin spectre-installer-wayland --features native-wayland
```

Google's Apache-2.0 [fastboot-mobile reference](https://github.com/google/fastboot-mobile/tree/06e250dc09a50c8a4557221cb4ef80d10c24a491)
is checked out under `context/fastboot-mobile`. It targets Android hosts over
USB OTG. The installer does not include its source.

The fullscreen background adapts [Radiant Aurora Veil](https://radiant-shaders.com/shader/aurora-veil)
from revision [59e9f48](https://github.com/pbakaus/radiant/blob/59e9f48c0ad9a3db2fbeb8898b4390d5a1eabb40/static/aurora-veil.html).
The installer uses dark grayscale output, a lower render resolution, and a static frame for reduced motion.
See the [MIT license](web/LICENSE-AURORA-VEIL.txt).

The welcome flow goes from the SpectreOS intro to a searchable Pixel 4a and Poco F1 selector, then the
version selector and Fastboot instructions. The preview shows the version from
the source tree and simulates detection. The desktop host polls fastboot only
while the instructions are open. The illustrations share a responsive scale based on chassis dimensions:
[Pixel 4a](https://support.google.com/pixelphone/answer/16043605?hl=en-GB) at
69.4 × 144 mm and [Poco F1](https://www.mi.com/uk/poco-f1/specs/) at 75.2 × 155.5 mm.
The welcome artwork uses Koboyo's [Ghost Character Looking Pleased](https://koboyo.com/icons/ghost-character-looking-pleased), recolored in gray. Its license is
in [LICENSE-KOBOYO.txt](web/LICENSE-KOBOYO.txt).

In WebXDC and WebDebug, **Simulate installation** can be selected as soon
as the Fastboot instructions appear. The simulated install shows a progress
bar, rotates through three slides, and offers **Start over** at completion.
It requires no phone and writes no device data.

The simulated install keeps progress and a cumulative log beside the slideshow
on desktop. The slideshow stacks below the log on narrow windows.

The window grows beyond the viewport only when the measured page content needs
more room. Short windows use compact spacing and smaller device previews.

The Fastboot screen illustrates the button combination and USB connection.
The desktop host checks for the selected model in bootloader fastboot and
reports the lock state. WebXDC simulates verification before enabling the
install preview.

Drag or swipe the slideshow horizontally to browse slides. Manual navigation
pauses automatic slide changes for the current walkthrough. The terminal-style
installation log can be expanded or collapsed.

The installer uses the same pinned [Manrope font](https://github.com/google/fonts/tree/e7db6ca603fd4862010383ff17ffd6cc4ffac1c0/ofl/manrope)
as Shiraz's browser demo. See [SIL OFL 1.1](web/fonts/Manrope-OFL.txt).
See also [Building libbhoo apps across platforms](../../../docs/writing-spectreos-apps/multiplatform.md).

The native assets under `assets/fonts` are static 450 and 650 weight instances
of the pinned Manrope variable font, generated with FontTools. The native
renderer selects the 650 instance for heading weights. The browser uses the
original variable font.
