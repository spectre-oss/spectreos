# SpectreOS Nix Binary Cache & Phone OTA Reference

## Cache Architecture (`tools/nix-cache`)

- **Binary**: `tools/nix-cache/dist/spectre-nix-cache` (`chmod 0311`, stripped static Go binary with embedded `environment.yml`, `PR_SET_DUMPABLE=0`).
- **SQLite graph**: `tools/nix-cache/dist/state.db` (always next to the binary; tracks GC roots, OTA channels, `store_refs`, and shared NAR refcounts).
- **R2 bucket**: `spectreos-nix-cache` (`https://cache.spectre.foo`).
- **Public signing key**: `cache.spectre.foo-1:PhuFc3DCSqr3OIFfgFxamCpBPgL5akHlBk+o0xpbm18=`.
- **Budget guard**: `tools/nix-cache/budget-guard/` protects R2 free-tier limits by disabling `cache.spectre.foo` if usage spikes. Keep uploads minimal by running `diff` first and avoiding `--include-upstream` outside offline installer staging.

## Supported OTA Channels (`codes/apps/updater/src/model.rs`)

| Channel | Device | App name in `state.db` |
| --- | --- | --- |
| `p4a-stable` | Google Pixel 4a (`sunfish`) | `spectre-p4a` |
| `p4a-nightly` | Google Pixel 4a (`sunfish`) | `spectre-p4a` |
| `f1-stable` | Xiaomi Poco F1 (`beryllium`) | `spectre-f1-tianma` (or `spectre-f1-ebbg`) |
| `f1-nightly` | Xiaomi Poco F1 (`beryllium`) | `spectre-f1-tianma` (or `spectre-f1-ebbg`) |

Channel manifests are served at `https://cache.spectre.foo/channels/<channel>.json` with fields `channel`, `app`, `version`, `arch`, `toplevel`, `root_store_hash`, `cache_url`, `updated_at`, `updated_at_iso`.

## Pushing a Single App Flake

When pushing a standalone app (for build-cache reuse across machines without moving an OS OTA channel):

```bash
cd codes/apps/wisp   # or keyboard, settings, files, calendar, updater, wallpaper
nix build
../../../tools/nix-cache/dist/spectre-nix-cache push \
  --app wisp \
  --version "$(cat .version)-$(git rev-parse --short HEAD)" \
  --arch aarch64-linux \
  --auto-retire --keep-last 3 \
  ./result
```

## Staging Offline Sunfish Installer Inputs

The native installer (`codes/utils/spectre-installer`) consumes a pinned closure that **must** include upstream nixpkgs dependencies (`--include-upstream --pin`) and excludes the 6 GB rootfs image. Use the dedicated staging script rather than `publish-ota.sh`:

```bash
SPECTRE_SUNFISH_REDISTRIBUTION_AUDITED=1 \
SUNFISH_KERNEL_RUN_ID=<gh-run-id> \
  bash codes/os/spectre-nix/scripts/stage-sunfish-cache.sh --build /tmp/sunfish-plan.json r2
```

## Kernel / Initrd / DTB Updates (Not Covered by `switch-to-configuration`)

`switch-to-configuration boot` switches `/nix/var/nix/profiles/system` (userspace, Wisp, systemd units, `/etc`, kernel modules in `/nix/store`), but does **not** rewrite the separate ESP or Android boot partition:

- **Pixel 4a (`sunfish`)**:
  - Rapid debug UMS loop (kernel + initrd + DTB + `spectreos.conf`):
    `bash codes/os/spectre-nix/scripts/pixel4a-debug.sh push --all`
  - Full rootless fastboot flash (replaces userdata):
    `make -C codes/os/spectre-nix build DEVICE=pixel-4a && make -C codes/os/spectre-nix install DEVICE=pixel-4a`
- **Poco F1 (`beryllium`)**:
  - Rebuild & flash Android boot image:
    `make -C codes/os/spectre-nix boot-image DEVICE=poco-f1 PANEL=tianma && make -C codes/os/spectre-nix boot DEVICE=poco-f1 PANEL=tianma`

## Cache Maintenance Commands

```bash
CACHE=./tools/nix-cache/dist/spectre-nix-cache

# Inspect health, roots, channels, and reclaimable space
"$CACHE" status
"$CACHE" list --roots
"$CACHE" list --channels

# Verify SQLite graph + every live object and channel on R2
"$CACHE" verify --remote

# Pin or unpin an important release root
"$CACHE" pin spectre-p4a@0.13.1
"$CACHE" unpin spectre-p4a@0.13.1

# Manually point a channel to an already-uploaded toplevel
"$CACHE" channels publish \
  --name p4a-stable --app spectre-p4a --version 0.13.1 --arch aarch64-linux \
  /nix/store/<hash>-nixos-system-spectre-nix-p4a-...

# Preview and run garbage collection for retired roots past grace window
"$CACHE" gc --dry-run
"$CACHE" gc

# Back up or restore state.db from R2 (_meta/state.db.zst)
"$CACHE" backup-db --to-r2
"$CACHE" restore-db
```

## Phone Rollback & Recovery (Over SSH)

```bash
# List installed NixOS generations on the phone
sudo nix-env -p /nix/var/nix/profiles/system --list-generations

# Roll back to a previous generation number N and stage for next boot
sudo nix-env -p /nix/var/nix/profiles/system --switch-generation <N>
sudo /nix/var/nix/profiles/system/bin/switch-to-configuration boot
sudo systemctl reboot
```

Check Wisp and updater logs on the phone if anything fails after activation:

```bash
systemctl status wisp --no-pager
journalctl -b -u wisp -n 100 --no-pager
```
