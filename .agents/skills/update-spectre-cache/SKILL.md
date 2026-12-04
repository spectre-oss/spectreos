---
name: update-spectre-cache
description: >-
  Build SpectreOS system closures or apps, push signed delta layers to the
  Cloudflare R2 Nix binary cache (https://cache.spectre.foo), publish OTA
  channels (p4a-stable, p4a-nightly, f1-stable, f1-nightly), and update a
  connected Pixel 4a or Poco F1 phone from the cache. Use when the user asks to
  update cache.spectre.foo, publish a SpectreOS OTA release or channel, push
  Wisp/OS updates to the binary cache, or update the phone from cache.spectre.foo.
---

# Update `cache.spectre.foo` and SpectreOS Phones

Use this skill to build SpectreOS NixOS `toplevel` closures (or single app flakes), upload signed zstd delta layers to Cloudflare R2 (`https://cache.spectre.foo`), publish OTA channel manifests (`channels/<name>.json`), and apply the update on a Pixel 4a (`sunfish`) or Poco F1 (`beryllium`).

## Core Facts & Safety Rules

- **Cache binary**: `tools/nix-cache/dist/spectre-nix-cache` (`chmod 0311`, embeds R2 credentials + Ed25519 signing key from locked `environment.yml`, SQLite state at `tools/nix-cache/dist/state.db`). **Never** `chmod` or read `tools/nix-cache/environment.yml`.
- **Public URL**: `https://cache.spectre.foo`
- **Public key**: `cache.spectre.foo-1:PhuFc3DCSqr3OIFfgFxamCpBPgL5akHlBk+o0xpbm18=`
- **Host Nix store**: If `/nix/store` does not exist, pass `--store codes/os/nix-store` (and `--option build-users-group ""` for `nix-build`). The helper scripts auto-detect this.
- **In-tree apps (`spectreSource`)**: `codes/os/spectre-nix/default.nix` only compiles monorepo apps (`wisp`, `wallpaper`, `updater`, `keyboard`, `settings`, `files`, `calendar`, plus `libbhoo`, `libbhoo-wayland`, `spectre-sdk`) when `--argstr spectreSource <staged-dir>` is passed. Always use [publish-ota.sh](./scripts/publish-ota.sh) (which stages `spectreSource` for both `pixel-4a` and `poco-f1`) rather than bare `make build DEVICE=poco-f1`.
- **Pixel 4a firmware redistribution rule**: `cache.spectre.foo` is a **public** R2 bucket. Default to `--local-firmware` (`localSunfishFirmware = true`, public Linux firmware subset) so proprietary Qualcomm blobs (`a615_zap.mbn`, `cdsp.mbn`, `modem.mbn`, `sunfish-firmware-payload`) are never uploaded publicly. Only pass `--with-extracted-firmware` if the user explicitly confirms updating a private legacy-flashed dev Pixel 4a that lacks local `/var/lib/sunfish-firmware` factory blobs.
- **Public vs. dev SSH keys**: Pass `--public` (`SPECTRE_PUBLIC_RELEASE=1`) for public channel pushes so developer SSH keys are never embedded in the published system closure.
- **Kernel/initrd caveat**: `switch-to-configuration boot` updates the NixOS userspace `toplevel` profile, **not** the kernel/initrd/DTB on the separate ESP / Android boot partition. If `codes/kernel` or stage-1 initrd changed, also flash boot assets (see [cache-and-ota-reference.md](./references/cache-and-ota-reference.md)).
- **Preview before mutating**: Run `--dry-run` (or `spectre-nix-cache diff`) before uploading, and `--check-only` before switching the phone. Never reboot the phone without explicit user approval (`--reboot`).

## Workflow 1: Inspect Cache & Phone State First

Run read-only status checks before building or pushing:

```bash
./tools/nix-cache/dist/spectre-nix-cache status
./tools/nix-cache/dist/spectre-nix-cache list --channels
```

If updating a connected phone over USB (`172.16.42.1`) or Wi-Fi, inspect its active generation and check for any local Wisp override script:

```bash
bash .agents/skills/update-spectre-cache/scripts/update-phone.sh --check-only
```

> If `/home/spectre/run-wisp.override.sh` exists and is executable on the phone, `wisp-launcher` runs it instead of the Nix-packaged `wisp` binary. Remove or rename it if you want OTA `wisp` updates to take effect.

## Workflow 2: Build & Publish a System OTA to `cache.spectre.foo`

Ensure modified Rust app `Cargo.lock` files are synced (`cargo check --locked` inside any changed crate under `codes/apps/`), because `common/spectre-app.nix` builds with `cargoLock.lockFile`.

### 1. Dry-run build + delta preview

```bash
# Pixel 4a (defaults: channel=p4a-stable, --local-firmware)
bash .agents/skills/update-spectre-cache/scripts/publish-ota.sh \
  --device pixel-4a --channel p4a-stable --dry-run

# Poco F1 Tianma panel (defaults: channel=f1-stable, panel=tianma)
bash .agents/skills/update-spectre-cache/scripts/publish-ota.sh \
  --device poco-f1 --panel tianma --channel f1-stable --dry-run
```

For nightly/testing channels, use `--channel p4a-nightly` or `--channel f1-nightly` (or `--channel none` to upload layers without moving any channel pointer).

### 2. Push signed delta layers & publish channel

Remove `--dry-run` (add `--public` for public releases to omit dev SSH keys):

```bash
bash .agents/skills/update-spectre-cache/scripts/publish-ota.sh \
  --device pixel-4a --channel p4a-stable --version "0.13.1-$(git rev-parse --short HEAD)"
```

What [publish-ota.sh](./scripts/publish-ota.sh) performs:
1. Stages `codes/apps/{wisp,wallpaper,updater,keyboard,settings,files,calendar}` and `codes/libs/{libbhoo,libbhoo-wayland,spectre-sdk}` (excluding `target`, `.git`, `.state.json*`).
2. Builds only `config.system.build.toplevel` (skipping the 6 GB ext4 `rootfs.img`), substituting cached layers from `https://cache.spectre.foo`.
3. Verifies `wisp` is in the built closure and checks that no legacy proprietary Sunfish firmware blobs leak when `--local-firmware` is active.
4. Runs `spectre-nix-cache diff`, then `spectre-nix-cache push --include-build-deps --auto-retire --keep-last 3 --publish-channel <channel>`.
5. Verifies the live manifest at `https://cache.spectre.foo/channels/<channel>.json` matches the pushed `toplevel`.
6. Backs up `tools/nix-cache/dist/state.db` to R2 (`backup-db --to-r2`).

To publish an already-built `toplevel` store path without rebuilding:

```bash
bash .agents/skills/update-spectre-cache/scripts/publish-ota.sh \
  --device pixel-4a --channel p4a-stable \
  --toplevel /nix/store/<hash>-nixos-system-spectre-nix-p4a-...
```

## Workflow 3: Update the Phone from `cache.spectre.foo`

### Option A: From the phone UI (`SpectreOS Updater`)

1. Open **Updater** (`spectre-updater`) on the phone.
2. Confirm the selected channel matches (`p4a-stable`, `p4a-nightly`, `f1-stable`, or `f1-nightly`).
3. Tap **Check for updates** → **Download & install** → **Reboot** when prompted.

### Option B: Over SSH from the host ([update-phone.sh](./scripts/update-phone.sh))

USB networking defaults to `spectre@172.16.42.1` (host USB interface `172.16.42.2/24`, auto-detecting `~/Keys/pixel-4a` or `~/Keys/poco-f1`). Pass `--host spectre@<lan-ip>` for Wi-Fi.

```bash
# 1. Stage next-boot generation safely (same flow as spectre-updater; no automatic reboot)
bash .agents/skills/update-spectre-cache/scripts/update-phone.sh \
  --host spectre@172.16.42.1 --channel p4a-stable --mode boot

# 2. Or switch live userspace immediately and restart Wisp (needed because wisp.service has restartIfChanged=false)
bash .agents/skills/update-spectre-cache/scripts/update-phone.sh \
  --host spectre@172.16.42.1 --channel p4a-stable --mode switch --restart-wisp

# 3. Or stage for next boot and reboot immediately (only when user requests reboot)
bash .agents/skills/update-spectre-cache/scripts/update-phone.sh \
  --host spectre@172.16.42.1 --channel p4a-stable --mode boot --reboot
```

To test a store path pushed with `--channel none` before moving a channel, pass `--toplevel /nix/store/<hash>-nixos-system-...`.

## Validation Checklist

After publishing and updating:
1. **Cache manifest check**: `curl -fsSL https://cache.spectre.foo/channels/<channel>.json` returns the expected `version` and `toplevel`.
2. **Cache graph & R2 check** (after major pushes or GC): `./tools/nix-cache/dist/spectre-nix-cache verify --remote`.
3. **Phone generation check**: `readlink -f /nix/var/nix/profiles/system` (and `/run/current-system` after reboot/switch) equals the published `toplevel`, and `systemctl status wisp --no-pager` is `active (running)`.

## Additional Operations

See [references/cache-and-ota-reference.md](./references/cache-and-ota-reference.md) for:
- Pushing single app flakes (`wisp`, `keyboard`, `settings`, `files`, `calendar`)
- Staging offline Sunfish installer closures (`stage-sunfish-cache.sh`)
- Updating kernel/initrd/DTB partitions on Pixel 4a or Poco F1
- Cache GC, root pinning/retirement, DB restore, and phone rollback commands
