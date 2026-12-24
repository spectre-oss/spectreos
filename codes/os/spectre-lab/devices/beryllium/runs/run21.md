# Beryllium Lab Run 21 — Interactive SpectreOS Lab UI (`BERYLLIUM-UI-01`) Live Launch (#21)

## Scope

Ported and launched the interactive **`libbhoo` SpectreOS Lab UI** natively for **Xiaomi Pocophone F1 (`beryllium`, `1080×2246`, Tianma `nt36672a-ts`, `pm8941_pwrkey`/`pm8941_resin`/`gpio-keys`, WLED `backlight`, `white:flash`)** strictly in RAM (`fastboot boot`), keeping `devices/sunfish/ui/` untouched and cleaning up Cargo build intermediates automatically.

## Components Added / Updated

- **Rust `libbhoo` UI crate:** [ui/](../ui/) (`Cargo.toml`, `Cargo.lock`, `src/lib.rs`, `src/launcher.rs`, `src/main.rs`)
  - `1080×2246` (`360×748.67` dp @ `3x`), notch-safe header (`y=32 dp`), all 11 list rows fit cleanly without scrolling, scrollable 2-column grid (`HEIGHT=1198`), `xiaomi,beryllium-tianma` / `qcom,sdm845` report framing (`BERYLLIUM_LAB_BEGIN`/`END`).
  - Host tests: `cargo test --offline --locked` → **3/3 OK**.
- **Static AArch64 PID 1:** [init/ui-init.c](../init/ui-init.c) (zero shell/BusyBox, storage isolation guard, USB CDC-ACM `BERYLLIUM-UI-01`, 930 s watchdog, pipes `/bin/lab-view launcher` directly into `/bin/ui-present`).
- **Static AArch64 DRM/KMS + evdev presenter:** [init/ui-present.c](../init/ui-present.c)
  - Exact coordinate match to `ui/src/launcher.rs` (`list`/`grid` toggle, drag scroll, all 11 detail pages via direct `execv("/bin/lab-view", id)`, Touchscreen trace canvas, Colors/Contrast cycling, safe 3 s `white:flash` Torch).
  - Power key: tap sleep/wake, 0.5 s hold select/back, 1.5 s hold Power Menu (`Cancel`, `Restart`, `Go to Fastboot`, `Power off`); Volume Up/Down navigation.
  - **Idle burn-in guard:** auto-blanks display + backlight `0` after `120 s` without touch/key activity.
  - **USB CDC-ACM commands:** `STATUS`, `OFF`, `FASTBOOT`.
- **Image builder:** [init/ui-image.sh](../init/ui-image.sh) (`make -C codes/os/spectre-lab/devices/beryllium ui-image`)
  - Output: `dist/os/spectre-lab/beryllium/ui/ui-boot.img` (`12,505,088` bytes / `11.93 MiB`, `sha256=b8441e3c9d7deb15f6c74c2cd616751a8bf9d5fdf4bff9d3dd45abcbdce99b49`).
  - Automatically deletes `dist/os/spectre-lab/beryllium/ui-cargo/` on exit.
- **Host launcher & seamless state handoff:** [tests/ui-launch.sh](../tests/ui-launch.sh), updated [tests/screen-control.py](../tests/screen-control.py) (`state` reports `ui`, `fastboot`/`park` wake cleanly from `BERYLLIUM-UI-01`), [Makefile](../Makefile) (`ui-image`, `ui`), [clean-build.sh](../clean-build.sh), and [tests/test_screen_control.py](../tests/test_screen_control.py) (**8/8 OK**).

## Live Hardware Launch (`c2aa50ba`, `usb:1-7.2.1`)

Command: `make -C codes/os/spectre-lab/devices/beryllium ui` (**11 s** total from display-OFF park to live UI):

```text
FASTBOOT_READY serial=c2aa50ba
Sending 'boot.img' (12212 KB)                      OKAY [  0.308s]
Booting                                            OKAY [  0.072s]
Finished. Total time: 0.387s
UI_CONNECTED /dev/ttyACM0
LAB_TOUCH display=kms input=nt36672a-ts contacts=0 moves=0 lifts=0 frames=1 key=1 off=0 crtc=1 bl=2047 toggles=0 errors=0 page=-1 scroll=0 layout=list selected=0 up=0 down=0 trace=0 menu=-1 torch=0
UI_LIVE_OK serial=BERYLLIUM-UI-01
```

## Current Phone State

Phone is running the interactive **SpectreOS Lab UI** live (`BERYLLIUM-UI-01`). It auto-blanks after 120 s of inactivity to protect the panel; run `make -C codes/os/spectre-lab/devices/beryllium park` at any time to return to the dedicated display-OFF park session.
