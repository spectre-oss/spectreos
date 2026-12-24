# Fajita display trial · Tasktree #13

Build the separate display diagnostic with `make display-image` in this
directory. The normal inventory image and display image are separate.
The host renderer uses Cairo, FreeType and the installer's Manrope Bold
font under the SIL OFL. The two static CPU-rendered XRGB cards are
included in the display RAM filesystem. No GPU execution is claimed.

The ARM64 client looks up the active DSI connector and CRTC and requires
the existing 1080 × 2340 mode. It respects the DRM dumb buffer pitch.
It reads the CRTC back after each commit and after restoring the old
framebuffer, offsets and mode. The shared PID 1 retains the 35-second
bootloader timer. The client starts only after the storage checks.

## First physical run

The unpacked display image matched the kernel, appended DTB and initramfs.
Repeat packaging matched the tested SHA-256
`e50e8f54b2770402d90f07b05dae6e48c708997b138947b4607c28e1e1149463`.
Host UBSan fixtures covered success and injected set/readback failures
at each of the four frame changes and the restore.

| Time after Linux start | Checked CRTC result |
| --- | --- |
| 1.406 s | A, framebuffer 89 |
| 6.407 s | B, framebuffer 88 |
| 11.407 s | A, framebuffer 89 |
| 16.409 s | B, framebuffer 88 |
| 21.412 s | Original framebuffer 86 restored |

The original Fastboot serial returned on slot B at +44.72 seconds.
The USB stability test failed. The host lost the link twice and reopened
ACM both times. The final replay recovered kernel records 0–981 without
sequence gaps, including 482 DWC3 remote wakeup errors. No causal link
to display writes has been established. Task #12 was reopened.

Run `python3 -B verify_display.py RUN_DIRECTORY` against private evidence
under dist/os/spectre-lab/fajita/private/display.n71j1hAX. The inventory-only
control was rejected. CRTC readback alone cannot establish visible output.
