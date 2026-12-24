# Fajita interactive input trial

Build with `make input-image`. The output under `dist/os/spectre-lab/fajita/input`
uses the storage-disabled Lab kernel and a separate initramfs. The display-only
image remains byte-identical. Host tests exercise touch scaling, slot-zero
contacts, clipping, key filtering, switch masks and dropped reports.

During the 28-second screen, draw on the grid and tap again. Each contact
switches A/B. Briefly press Volume up, Volume down and Power separately.
Move the alert slider through all positions and back. The indicators latch.
The Hall sensor is monitored passively. The original CRTC is restored before
the independent 35-second recovery timer requests Fastboot.

The input reader opens five named evdev sources read-only. Device bits 0–4
represent touch, power, volume, slider and Hall. Press and release bits 0–2
represent volume up, volume down and power. Profile bits 0–2 represent silent,
vibrate and ring. Lid bits represent open and closed. Only aggregate counts
and masks are logged by the reader. A dropped report invalidates the run.

## Physical trial input.Y5USBakb

Image SHA-256 `41c48b70b24b5bdd3fdd12ebb01e432b15d7493048cb84a85bbbbca32d9ed2ec`.
The operator confirmed the grid, drawing and color changes. All five devices
opened. Four contacts produced 1,629 moves and four releases. Both key masks
were 7. Profile mask 2 confirms vibrate only. Lid mask 0 leaves Hall behavior
unverified. No evdev drops occurred. All 454 KMS commits passed readback,
then the original framebuffer 86 was restored at kernel time 29.579 s.

USB continuity failed at host time 13.94 s. ACM reopened at 15.44 s and the
last snapshot covered records 0–488 without gaps. The same Fastboot identity
returned on slot B at 44.70 s. The cause of the disconnect remains unknown.

## USB full-speed variant

Build with `make input-fs-image`. This variant sets configfs max_speed to
full-speed before binding ACM. The normal image remains unchanged. The live
slider and cover indicators read the initial state by ioctl separately from
events. Initial values never count towards the transition masks.

Run `python3 -B verify_input_fs.py RUN_DIRECTORY` for each private capture.
This includes the normal link verifier, checks negotiated speed, device
presence, display updates and restoration, and prints operator-dependent
counts. The prior disconnected capture fails this check as expected.

Image SHA-256 `3528f8743f91caac196d217c02d009eef2aaaa20b417760ff941b039c4cef68e`
was reproduced in two builds. On input.kbpUu1Xj one 12 Mbps connection
delivered 32 snapshots through record 498. Fastboot slot B returned at 44.58 s.
The run started with profile 0 and lid 0. Vibrate and ring generated events.
There were 9 contact starts and 8 releases within the capture window, button
masks 7/7, 86 checked commits, zero evdev drops and successful restoration.

Repeat input.bia1oofq also passed with one 12 Mbps link, 32 snapshots,
records 0–498 and Fastboot slot B at 44.51 s. It captured 22 contacts,
482 moves, 22 releases, key masks 7/7 and 107 checked commits. Initial
profile and lid were both zero. Profile mask 6 and lid mask 0 again leave
a transition into silent and Hall changes unverified. Neither run establishes
why the high-speed link sometimes disconnects. Use this reduced throughput
variant for interactive logging while investigating high-speed stability.

## Transition coverage (#132)

Run `python3 -B verify_input_fs.py RUN_DIRECTORY --require-all` to require
all slider, lid and key event masks plus moving, balanced touch contacts
in a single verified full-speed capture. Omit the flag for a diagnostic
report during a partial trial. Initial ioctl values never supply event bits.
The masks establish event presence only and cannot establish ordering.

Both archived full-speed captures lack silent, cover open and cover closed
events. The first also lacks one release. Recheck with the slider moved back
to silent while the grid is visible and a compatible flip cover closed and
reopened. Run `python3 -B test_input_fs.py` for host mask checks.

## Vibrate to silent defect (#134)

The operator observed silent → vibrate → ring → vibrate followed by no
response at silent. The diagnostic evidence in input.q8jcuaie shows initial
profile 0, event mask 6, lid mask 0, keys 7/7, no input drops and successful
display restoration. It cannot prove event order. USB reconnected repeatedly,
470 DWC3 remote wakeup messages appeared and the launcher could not verify
Fastboot recovery. Do not accept this capture as a continuous trial.

Run `bash display-image.sh --slider` for the diagnostic variant. Two builds
produced 59f282cdd6ab6de8acdbaf36b1c108fe6d7ae6315c42187a00858d3edb06b9d2.
The host fixture checks CPU totals, missing or duplicate labels, a short
row and a wakeup-only label. The kernel and DT remain unchanged.
Run `bash input-trial.sh --slider` only with the operator ready in Fastboot.
Hold each slider position for about two seconds. Keep the phone still.
Read slider-irq and slider-event in the last private snapshot after recovery.

Mainline sdm845-oneplus-common.dtsi assigns active-low GPIO 126, 52 and 24
to Silent, Vibrate and Ring and GPIO 124 to Hall Effect Sensor. gpio_keys.c
reports EV_ABS on assertion only. Compare the Silent interrupt delta on the
return movement with profile=0 events and EVIOCGABS state. An IRQ alone
does not establish assertion or debounce success. Missing labels yield
unavailable. Never synthesize silent from the absence of another event.

## #134 contact sampling trial

Prefer `bash input-trial.sh --contacts` for the next supervised RAM trial
once the recorded 6T returns to Fastboot. Keep --slider for isolation.
Move from silent through vibrate and ring and back through vibrate to silent.
Hold each position for two seconds and repeat. Keep the USB plug still.

The [published driver](https://github.com/LineageOS/android_kernel_oneplus_sdm845/blob/228c16bfcd256a546e3fde375215f6072135588f/drivers/extcon/tri_state_key.c#L85-L136)
uses three contacts except on HW 13. The local source matched its pinned Git
blob. [Trial #126](run126.md) reported HW 41. The published Fajita DT and
mainline agree on GPIOs 24, 52 and 126 with bias disabled and 2 mA drive.

Build with `bash slider-kernel.sh && bash display-image.sh --contacts`.
Only the gpio_keys.o archive member is replaced in a private kernel build.
The Lab-only read-only attribute samples the three existing logical input
descriptors without changing direction, debounce, interrupt or input logic.
A sample is sequential, so use repeated stable readings rather than a single
transition. Mask 1 means silent, 2 vibrate, 4 ring, 0 none and multiple bits
indicate overlapping assertions. Missing data fails verification. A stable 1
with profile 1 indicates an asserted silent contact with a stale vibrate
profile. Compare the IRQ delta and event sequence before assigning a cause.

Two builds matched SHA256
14f658c4862b0b07ddf0bc8b5a5642c08cfc36ed2d4f43bd85a7ec5668c5373a.
Kernel build took 7.92 seconds initially and 1.99 seconds warm. Packaging
took 1.11 seconds. Host tests exercised all eight masks, reversed ordering,
invalid descriptors and GPIO errors. Run `python3 -B test_contacts.py`
for the 28-sample trace and six negative controls. The launcher runs
verify_contacts.py after recovery. Physical validation remains pending.

[ARM64 virtual switch regression and expected IRQ sequence](run137.md)
