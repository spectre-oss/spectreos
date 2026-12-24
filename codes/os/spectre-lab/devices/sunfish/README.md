# SpectreOS Lab · Sunfish

The default target verifies existing images only. Historical commands using
`scripts/` and `tests/` run from the Lab root via compatibility links.

See the [Sunfish hardware tasks](features.md) and [kernel source rule and Lab evidence](runs/lab-evidence.md).

From this device directory, run `make check` for the ARM64 RAM filesystem and `make check-ui`
for host tests and an ARM64 GLES type check. The latter uses cached
crates and the aarch64-unknown-linux-gnu Rust target. The build reuses
the local task 107 BusyBox 1.37.0. Override with `BUSYBOX=/absolute/path`
to a static ARM64 build with the applets listed in `scripts/pack.sh`.
The packer needs GNU cpio, gzip and the AArch64 GNU cross compiler.

`dist/os/spectre-lab/lab.cpio.gz` contains a C PID 1 and a USB ACM
inventory of kernel release, DRM connections, backlight maxima and input
names. PID 1 requests a bootloader restart after the script exits or a 35-second timer expires. The timer requires a running kernel and scheduler.
This archive alone cannot be passed to fastboot. Recovery is untested.
It contains no modules, SSH, Mesa, GUI or storage setup.

## Reuse

- Use the existing kernel at `../../kernel` with a separate build output.
  Start from the Sunfish config fragments in `../spectre-nix/kernel/configs`.
  Preserve the panel, touch, USB, power, clock and recovery dependencies.
  The minimal config and timing measurements remain open.
- `ui` is a Rust library using `../../libs/libbhoo` directly. The device
  and host views share the same drawing API. A DRM/KMS backend, input
  loop and rendering measurements still need implementation. The existing
  ARM64 Nix closure has libdrm, Mesa and GBM. Check Freedreno and actual
  GPU firmware availability separately before reporting acceleration.
- The host can reuse `../../utils/spectre-installer/src/usb.rs` and its
  vendored fastboot-protocol. Feed the product, is-userspace and unlocked
  replies into the host view. Detection is informational only. Keep the
  USB transport and any boot operations outside the device UI.
- For future temporary boot packaging inspect the existing
  `../spectre-nix/devices/pixel-4a/firmware/build-uboot-embedded-control.py`.
  Keep its storage-disabled diagnostic separate from normal images.
  Preserve image verification, same-device serial, slot and recovery checks
  from `../spectre-nix/scripts/run-pixel4a-uboot-ram-probe.sh`.
  The Lab build runs offline. The guest exports the inventory through USB ACM.

## Offline build targets

Run `make kernel` for the separate ARM64 kernel output. The first run uses
the task 103 config and drops unused subsystems. Reconfigure explicitly
with `bash kernel/build.sh configure` to apply changes to the symbol list.
The local toolchain uses LLVM 22 and the task evidence directory for bc.
Only the EFI kernel and Sunfish DTB are requested. No modules are staged.

`make baseline` packages the existing task 103 kernel with Lab.
`make image` packages the reduced kernel. Both use the local task 107
BusyBox, task 108 boot wrapper workflow and saved board DTB input.
Look under `dist/os/spectre-lab/{baseline,minimal}` from the workspace.
The verifier unpacks the image, checks the embedded payload and checks
that UFS and both MMC controllers are disabled. Keep these experimental
images offline until supervised recovery and phone health are confirmed.
The GUI is still a separate library. The USB inventory currently uses the
existing display probe protocol and adds input names.

## Local timing observations

The initial reduced EFI kernel build took 312.695 seconds after tool
setup. Recompiling the panel object and relinking the kernel took 11.335
seconds. The initial image target with an already built kernel took
29.27 seconds. On the same machine, repacking a changed kernel in a
populated U-Boot tree took 6.741 seconds. An unchanged full `make image`
took 8.449 seconds including the kernel check and image verification.
These observations do not predict phone startup time.

The packer locks the selected packaging directory and verifies a temporary
image before replacing boot.img. Staging files can change even on failure.
Always check SHA256SUMS against the intended inputs. Packaging with Python
assertions disabled is rejected. Lab uses the provided initrd directly.
U-Boot still runs its own configuration and dependency checks.

## DRM report

The inventory runs `/init drm` to query the first DSI connector found
on card0 through card7. It opens primary nodes read-only and sets the
atomic client capability only on its own descriptor. It never requests
a mode change or forced connector probe. The snapshot can be stale or
change between queries.

- `drm_dsi` gives the card index, connector object ID and Linux connection
  code. An unobserved DSI connector does not establish that the panel is absent.
- `drm_available` lists cached connector modes. `drm_configured` comes from
  GETCRTC via the current encoder. Both include refresh and pixel clock.
- `drm_active` reads the CRTC ACTIVE property. Values 1 and 0 mean active
  and inactive. A value of -1 indicates missing evidence. If the connector
  has no current encoder or CRTC the report omits the field.
- Resource counts above 32 connectors, 32 modes or 64 properties leave
  partial evidence. No field proves visible output or GPU acceleration.

`make check` compiles the helper for ARM64 and runs host fixtures through
the production USB frame reader. The tests do not open a real DRM device.

## Optional USB SSH image

`make ssh-image` creates a separate `ssh/minimal/boot.img` under the
Lab output. It reuses the Nixpkgs source digest for Dropbear 2026.91 and
the task 107 BusyBox 1.37.0 source. Dropbear's license is included in
the archive. Keep the corresponding BusyBox source and configuration
with any distribution. Keep the client directory private. Never publish
the whole build directory.

Only the generated client public key enters authorized_keys. The server
generates its own Ed25519 host key in RAM. Password authentication and
forwarding are compiled out. The gadget combines ACM with NCM. Dropbear
binds to usb0 at 172.16.42.1 port 2222. The report includes the public
host key. This assumes a physically trusted USB connection.

For a supervised test, the host NCM link needs 172.16.42.2/30 without
a gateway. Run `python3 scripts/connect.py PORT NEW_REPORT` on the same
verified USB topology port during enumeration. It consumes the single
ACM report, checks the reported storage status and network route and
uses a temporary known_hosts file. Do not run another serial reader.
If the host address was missing when ACM arrived, configure it and use
`python3 scripts/connect.py PORT SAME_REPORT --retry` only during that
same uninterrupted boot. It rechecks the report, interface, route and SSH
host key without consuming ACM again. Start fresh after any reconnect.
The guest requests a bootloader restart after the 240-second test
window, with a second 270-second PID 1 timer. These timers depend on
a running kernel. The direct image enumerated ACM and NCM on a physical Pixel 4a.
Enumeration alone does not confirm static glibc account lookup or login.

## Rendering the inventory

`make cpu-ui` cross-builds the static ARM64 lab-view program.
The SSH profile includes it and the Manrope license. Inside the RAM
environment, `lab-view </tmp/report >/tmp/frame.xrgb` produces one
1080 × 2340 little-endian XRGB8888 buffer with a 4320-byte stride.
The program never changes the panel mode. Presentation is separate.
The host preview uses tests/sample.report with synthetic data.
Run `make check-ui` for invalid input, dimensions and activity changes.

The CPU backend supports only the opaque rectangles and single-line
text used by this view. It truncates long rows and uses simple glyph
placement for diagnostic labels. It does not implement full text
shaping, GPU rendering, scrolling or touch interaction. The outline
adapter is derived from libbhoo's GPL-3.0-only GLES font code. The
[Manrope regular and bold files](../../../../utils/spectre-installer/README.md)
come from the installer and retain their [SIL OFL 1.1 notice](../../../../utils/spectre-installer/web/fonts/Manrope-OFL.txt).

### Direct SSH RAM diagnostic (task 116)

From the repository root, run `bash codes/os/spectre-lab/scripts/image.sh direct`
after verifying the original SSH minimal build. This mode checks the minimal
manifest and staged kernel inputs, reuses the SSH archive, and writes a separate
`dist/os/spectre-lab/ssh/direct/boot.img` and manifest. The original SSH image
remains in `ssh/minimal`. The direct boot command skips both U-Boot ACM probes.
Linux still sets up ACM and NCM. Watchdog settings are unchanged.

`LAB_VERIFY_KERNEL` means U-Boot is about to call `sunfish_ram`. It does
not establish that verification succeeded or EFI ran. `LAB_BOOT_RETURNED`
means that command returned to U-Boot, which then requests a reset.
Use the USB report and authenticated SSH session to confirm Lab startup.

### Automatic display and single-finger test

After building the SSH profile, run `make touch-image` in this directory.
The separate `ssh/touch` image reuses the staged kernel and SSH credentials.
Only the public client credential goes into RAM. The guest renders its own
inventory and tries DRM/KMS on card0 using the existing 1080×2340 DSI mode.
It requests a 32-bit dumb buffer, uses its reported pitch and restores the
saved CRTC at normal timeout. If setup fails it tries the existing XRGB
fb0 at the same geometry. The fallback does not save console contents.

During enumeration run `python3 scripts/touch-monitor.py PORT PRIVATE_DIR`
as the only ACM reader, with an empty private directory. It validates the
inventory and records only changes in aggregate counters after the report.
Keep the report private. Use `connect.py --retry` for SSH during this boot.
Open Touchscreen. Tap Start or hold Power for 0.5 seconds on the instruction page.
Trace all four edges and both diagonals. Mint marks persist across lifts
until a 0.5 second Power hold exits to the launcher. Large jumps over 90 pixels
are left disconnected. A gap can also mean a fast swipe, so repeat slowly.
The dotted guides are visual aids, with no automatic pass score. The presenter
reads stmfts slot zero. It has no multitouch gestures or navigation controls.
The session requests Fastboot after 900 seconds of presentation. PID 1
has a 930-second fallback, both dependent on a running kernel.

See the [portable driver lab plan](../../ITERATION.md) for Tasktree 125–133.

### Power key in the touch profile

Release Power before 500 ms to blank the display. Release after 500 ms
and before 1500 ms to select. At 1500 ms the power menu opens with Cancel
highlighted and consumes the release. Tap an action or use Volume and a
medium hold to choose Cancel, Restart, Go to Fastboot or Power off.
A second long hold closes the menu. Leaving Lab loses all RAM files.
While blanked, pressing Power only wakes the phone and restores
the same framebuffer and display mode. Linux, the USB monitor and the
15-minute recovery timer keep running. Touch events are drained while off.
Only the pm8941_pwrkey device advertising KEY_POWER is used. Repeats and
volume events do not toggle the screen. The fb0 fallback requests FBIOBLANK.

The ACM monitor reports key discovery, requested blank state, CRTC mode
validity, backlight power, successful toggles and failed requests. A readback
of -1 means unavailable. Confirm the panel visually, tap while off, then
restore it and verify a new touch trail. This tests display blanking only.
System suspend and power consumption require separate measurements.

### Test launcher

The touch profile starts with a single-column list. Tap the top-right
four-square icon to switch to a two-column grid. The list icon switches
back. All eleven compact list rows fit on screen. Swipe vertically in grid mode
to scroll. The grid remembers its position. Tap a test to open it. Tap All tests to return at the same
position. Touchscreen draws trails. Power key uses the global display
hold and wake behavior. Colors and Contrast cycle through five full-screen samples on tap,
then return to the grid. Torch uses white:flash brightness 51 of 255 for up to
three seconds. Tap again to stop. A worker resets brightness on timeout,
page exit, display sleep or presenter exit. Confirm light output visually.
The other six tiles inspect the boot inventory.
They do not poll live state or automatically assign a hardware pass.

The default lab-view invocation retains the original inventory renderer.
`lab-view launcher` streams the list, grid and power menu surfaces in that order.
`lab-view list` outputs the list alone.
`lab-view grid` emits a 1080×3534 XRGB surface. The presenter composites
the fixed header, scrolled viewport and bottom fade onto 1080×2340.
`lab-view N` renders detail N (0–9) from the same report. Keep the
geometry in ui/src/launcher.rs and init/launcher.h synchronized.

The touch image retries an unbound 7-0049 once before inventory only when
the compatible string identifies STMFTS5 and the kernel reported a probe
timeout (-110). The first grid run required a manual retry. Check counters
on a subsequent cold boot before claiming automatic recovery.

### USB serial shell (task 130)

Run `make serial-image` here after preparing the SSH profile and staged
kernel. Use the supervised RAM boot procedure with the verified
`dist/os/spectre-lab/ssh/serial/boot.img`. From the workspace root run

```sh
lab=codes/os/spectre-lab/scripts/lab-serial
"$lab"                         # interactive terminal, exit to disconnect
"$lab" labctl status
"$lab" 'uname -r; ls /sys/class/input'
"$lab" 'cat >/tmp/test' < local-file
"$lab" 'cat /tmp/test' > returned-file
```

Use `"$lab" labctl fastboot` or `"$lab" labctl reboot` only to end Lab.
Both discard RAM files. Verify the resulting device mode independently.

The host needs OpenSSH, Python 3, the local client key and ordinary
read/write access to the ACM device. No IP setup or sudo is needed on
the configured host. Use a trusted physical cable. The client learns
the temporary host key from that cable on every connection. It checks
the key for that session only. Dropbear authenticates the client key
before granting a root shell. Only one shell can use interface 02 at
a time. Use `--port BUS-PORT` before the command to select a device.
Interface 00 remains available to the telemetry monitor. No SFTP server
is included. Run `python3 codes/os/spectre-lab/scripts/test-serial-live.py`
with one serial Lab connected to check commands and binary transfer.

### Lab commands over network SSH

The touch image includes a static ARM64 helper. Inside the authenticated
Lab shell use `labctl status` for current presenter counters, `labctl fastboot`
to restart into the bootloader, or `labctl reboot` for a normal reboot.
Both restart actions end the RAM session immediately and lose its temporary
files. Neither flashes the phone or changes the slot.

From the host, use the same verified port and private report from the
current uninterrupted USB session. The host NCM address must be configured.

```sh
python3 scripts/connect.py "$PORT" "$REPORT" --retry --action status
```

Replace `status` with `fastboot` or `reboot` only when ready to end the
session. With no action the helper opens an interactive SSH shell.
A dropped SSH connection alone does not establish a successful restart.
Check the returned device and mode. Never reuse a previous boot's report.

### Volume-key navigation

On the launcher, Volume Down selects the next test and Volume Up the
previous one. The first test starts highlighted. Hold Power for 0.5 seconds to open the
highlighted test or return from a test. On the Touchscreen introduction,
a medium hold starts tracing and All tests returns to the launcher.
If scrolling moves the selection offscreen, the next medium hold
highlights a visible item.
Navigation wraps in reading order. A mint outline and tinted background
mark the selection. Grid mode scrolls the selection into view. Tap to open
a test. Returning retains its highlight. Volume key repeats, release events
and presses inside tests or while the display is off do not move selection.
Tap Power to turn off the display. The monitor reports a zero-based
selected index (-1 for no selection) and accepted up/down press counts.

### Capture kernel errors on the host (task 246)

On a trusted cable with one serial Lab, start this from the workspace
root before a supervised RAM boot or during Lab. Use a fresh directory
outside source control for each run.

```sh
codes/os/spectre-lab/scripts/lab-logs --wait 90 "$HOME/lab-logs-$(date +%s)"
```

This waits for a matching device, binds to its USB port, checks pstore
read-only and streams the current kernel ring through authenticated
serial. It does not boot or reboot the phone. While running it owns
the serial command channel. Ctrl+C releases it. Use `--seconds 30`
for a shorter sample, or `--port BUS-PORT` to choose a device. The
default limit is 960 seconds and approximately 64 MiB per live stream.

Keep the private directory local. `kernel.kmsg` contains current logs,
`previous.log` contains any matching Lab ramoops records or skip notices,
and `summary.json` contains counts. A zero-byte previous file with a
successful check means no matching entries were found. Unexpected stream
end returns nonzero even on a normal timed reboot. Check device mode
separately. A USB disconnect cannot establish a panic. Counts are text
matches. Sequence gaps apply only between received records.

A panic can stop USB before the last lines arrive, or happen before the
gadget starts. Previous RAM contents may be lost during reboot. Preserve
the matching image manifest, config, vmlinux and System.map privately.
Compare the first failing stack with the exact source revision and local
patches. Do not copy raw logs into chat, Tasktree or commits. See the
[Sunfish crash capture report](runs/crash-capture.md).
