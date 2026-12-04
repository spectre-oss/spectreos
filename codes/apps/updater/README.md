# SpectreOS Updater (`spectre-updater`)

Native SpectreOS OTA system updater and NixOS generation manager built in Rust on [`libbhoo`](../../libs/libbhoo/README.md).

## What it does

- **Signed Nix delta OTA updates**: Fetches channel manifests from `https://cache.spectre.foo/channels/<channel>.json` (`p4a-stable`, `p4a-nightly`, `f1-stable`, `f1-nightly`), compares the remote `toplevel` store path against `/run/current-system`, downloads only changed delta layers via `nix build --no-link --max-jobs 0` (substituting across both `cache.spectre.foo` and `cache.nixos.org`, verified against `cache.spectre.foo-1:PhuFc3DCSqr3OIFfgFxamCpBPgL5akHlBk+o0xpbm18=`), and stages atomic activation for next reboot.
- **Responsive by design**: Renders the complete first frame from in-memory state immediately; all filesystem probes, network checks, Nix store transfers, rollbacks, and garbage collection run on a dedicated background worker thread communicating over `std::sync::mpsc` (`try_recv` on the UI thread, stale replies discarded via monotonic `request_id`).
- **System generations & rollback**: Lists installed `/nix/var/nix/profiles/system-*-link` generations with safe two-step rollback confirmation and old-generation cleanup.
- **Preferences & theme sync**: Persists channel, Wi-Fi-only check, startup auto-check, and generation retention under `~/.config/spectre-updater/config.conf` and syncs dark/light theme live with `~/.config/wisp/settings.conf`.

## Daily commands

Run inside `codes/apps/updater/`:

```bash
cargo dev               # Native Wayland development build (--features wayland)
cargo release           # Optimized production/phone binary (0 bytes of web-debug code)
cargo app-test          # Native Rust unit tests
cargo app-run           # Launch standalone Wayland window
cargo test-web          # Debug-only WASM browser workbench
cargo test-web-check    # Headless WASM + test/web-tests.json + .desktop check
nix build               # Reproducible Nix release package
```

## Graphical authorization on Wisp

The updater downloads through the Nix daemon as the session user. Wisp starts the LXQt polkit agent after creating its Wayland socket, in the same PAM login session as its applications. For each profile change or cleanup the updater invokes the OS-owned helper through pkexec with the terminal agent disabled. The three polkit actions require fresh administrator authentication in an active local session. Reboot uses systemd-logind's existing reboot policy. Terminal administrators can continue to use sudo.

The install helper checks the device family's official stable or nightly manifest over HTTPS, requires an exact match to the downloaded system path and verifies the Nix store signature before selecting the generation and installing its boot entry. Rollback accepts an existing system generation number. Cleanup accepts the retention choices 3, 5 or all. A root-owned lock serializes these operations. The helper attempts to restore the previous profile and boot entry after a reported boot installation failure. Power loss during boot entry installation requires a separate recovery check.

Ship Wisp, the updater, helper and policy together. For a device still on an older image, stage the first updated generation using the existing authenticated administrative update procedure for that device. Keep the prior bootable generation until the new system and the graphical prompt have been tested. If staging is interrupted, compare the system profile with the running system before rebooting. From an administrative terminal select the known-good generation with `sudo nix-env -p /nix/var/nix/profiles/system --switch-generation NUMBER`, then regenerate its boot entry with `sudo /nix/var/nix/profiles/system/bin/switch-to-configuration boot`. Confirm the selected and running paths after boot.

For device acceptance, record the installed generation, updater and polkit versions, session ID and active/local state. Inspect the Wisp and polkit journals and use `pkaction --verbose --action-id foo.spectre.update.install` to check the loaded policy. Exercise password entry and cancellation on the phone keyboard, incorrect credentials, missing agent, lock/unlock, logout, session restart, remote and inactive callers. Confirm cancellation leaves the generation unchanged. Exercise install and rollback on each device and record the actual profile, boot entry and post-reboot running paths. Desktop unit tests do not cover these steps.

### Validation evidence

The authorization configuration evaluated for both Poco F1 and Pixel 4a against the repository's Nixpkgs pin `0bb7ec54c848`, with polkit 127, the enabled pkexec wrapper, device-specific helper and policy, and LXQt agent 2.4.0. The native Wayland updater test suite passed all eight tests, and Wisp passed its compositor build check. An isolated helper harness checked invalid operation, argument, channel, path, generation and retention inputs for both device families. With simulated profile and boot tools it exercised rollback and restoration after a boot-entry failure. On the USB-connected Pixel 4a, the running system matched the selected generation 12 (store hash `1imnc0w57wijjznkdq6f069qsnj8cvkf`). Updater 0.1.0, Wisp and polkit 127 were installed. Wisp's tty1 session was active and local. The old updater rule was present. The setuid wrapper and new helper were absent, and no LXQt, GNOME, MATE or KDE polkit agent process was observed. An unprivileged USB SSH probe running `pkexec --disable-internal-agent /run/current-system/sw/bin/true` returned 127 with `pkexec must be setuid root`. This reproduces a failure before policy evaluation. The journal showed an updater launch but did not identify the original failing update step. The private USB repair was subsequently activated as generation 13 (store hash `x7myvcnljbsrxkc52azf0dllynqj9ka5`), preserving generation 12 and its kernel, initrd, firmware and SSH authorization. This build used the pinned native AArch64 LXQt agent. After restarting Wisp, the setuid wrapper and all three actions were present, the old updater rule was absent, and a remote request was denied. An interactive authorization-only install check for the active Wisp session reached the agent. Wisp mapped its dialog at 400 × 812 logical pixels and resized it to 400 × 548 for the on-screen keyboard. The 150-second authorization probe timed out without a successful credential response. A full OTA, interrupted activation and post-reboot state have not been tested on this generation.

## Bundled apps

The **Apps** section under **Installed system** opens the version list for the
bundled SpectreOS apps. New system builds provide their installed versions at
`/etc/spectreos/app-versions`. The Updater uses the same signed system update
and restart flow from this page. Bundled versions reflect the currently
running generation. Older builds without the manifest show an unavailable
message. The web workbench shows a sample eight-app inventory.
