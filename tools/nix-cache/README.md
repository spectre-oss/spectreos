# SpectreOS Nix Binary Cache (`tools/nix-cache`)

A pure-Go Nix binary cache manager for **SpectreOS** backed by **Cloudflare R2** (`https://cache.spectre.foo`, bucket `spectreos-nix-cache`) with zero egress fees, build-time secret embedding, and a local **SQLite dependency graph** (`dist/state.db`) that tracks live vs. dead Nix store paths for safe garbage collection.

- **Public HTTPS cache URL**: `https://cache.spectre.foo`
- **R2 Bucket**: `spectreos-nix-cache` (`WEUR`, `Standard`)
- **Cloudflare Account ID**: `c2f5560cc169dcb300b6f7d309928930`
- **S3 Upload Endpoint**: `https://c2f5560cc169dcb300b6f7d309928930.r2.cloudflarestorage.com`

## Why a dedicated Go tool instead of `nix copy`?

- **Tracks live vs. dead store paths**: Plain `nix copy` pushes objects into S3/R2 and forgets them, so old builds accumulate forever. `spectre-nix-cache` maintains `dist/state.db` (always next to the binary) with all GC roots, OTA channels, and outgoing `store_refs` edges, enabling safe mark-and-sweep GC with grace periods and shared NAR refcounting.
- **Skips upstream `cache.nixos.org`**: Automatically detects nixpkgs paths already hosted upstream, records them as `upstream_skipped` in SQLite, and uploads only SpectreOS-specific delta layers.
- **Zero-config runtime**: `environment.yml` (gitignored) is embedded into the stripped binary at build time (`chmod 0311`: write + execute only, no read bits), and `prctl(PR_SET_DUMPABLE, 0)` disables core dumps and ptrace on Linux.
- **Supports custom workspace Nix stores**: Pass `--store <dir>` for `codes/os/spectre-nix` (`codes/os/nix-store`).
- **Fast incremental updates**: `diff` shows exactly which closure layers are new before uploading, and `--publish-channel` updates `channels/<name>.json` for fast device OTA switches.

---

## 1. One-time Setup & Build

Run inside `tools/nix-cache/`:

```bash
cd tools/nix-cache

# 1. Create untracked environment.yml (0600) from the tracked template
make init-env

# 2. Generate a Nix-compatible Ed25519 signing keypair (pure Go, no Nix daemon needed)
make keygen
```

Next, create a bucket-scoped R2 S3 API token in Cloudflare Dashboard → **R2 Object Storage** → **Manage R2 API Tokens** → **Create API token**:
- **Permissions**: *Object Read & Write*
- **Bucket**: `spectreos-nix-cache` only

Fill `access_key_id`, `secret_access_key`, and the generated `secret_key` into `tools/nix-cache/environment.yml`, then build and lock down the config file:

```bash
# 3. Compile stripped static binary into gitignored dist/spectre-nix-cache (chmod 0311)
make build

# 4. Remove read & write permissions from environment.yml (chmod 0000)
make lock-env

# 5. Verify R2 nix-cache-info and print the public key for SpectreOS devices
./dist/spectre-nix-cache init
./dist/spectre-nix-cache pubkey
```

> To rebuild after editing `environment.yml` later, run `make unlock-env`, edit the file, run `make build` (atomically replaces `dist/spectre-nix-cache` while keeping `dist/state.db` intact), and run `make lock-env`.

### Makefile Targets

| Target | Purpose |
| --- | --- |
| `make init-env` | Copy `environment.yml.example` → `environment.yml` (`0600`) |
| `make keygen` | Generate a Nix Ed25519 keypair (`cache.spectre.foo-1:...`) |
| `make build` | Build `CGO_ENABLED=0 -tags embed_env -trimpath -ldflags="-s -w"`, `chmod 0311`, atomically replace `dist/spectre-nix-cache` |
| `make lock-env` | `chmod 0000 environment.yml` (remove read & write) |
| `make unlock-env` | `chmod 0600 environment.yml` (restore owner read & write for editing/rebuilding) |
| `make test` | Run all Go unit and end-to-end tests (`go test -race -v ./...`, no `environment.yml` required) |
| `make vet` | Run `go vet ./...` |
| `make clean` | Delete compiled binary only (never deletes `dist/state.db`) |

---

## 2. CLI Commands

Global flags (before the subcommand): `--db <path>` (defaults to `<binary-dir>/state.db`), `--json`.

| Command | Purpose |
| --- | --- |
| `init` | Upload `nix-cache-info` (`StoreDir`, `WantMassQuery: 1`, `Priority`) to R2 |
| `diff [flags] <target...>` | Classify closure into cached in R2, upstream on `cache.nixos.org`, or new delta layers (`--store`, `--include-build-deps`, `--no-deps`, `--exit-code`, `--json`) |
| `push [flags] <target...>` | Compress (zstd), sign (Ed25519), upload only delta layers to R2, record closure & root in `state.db` (`--app`, `--version`, `--arch`, `--store`, `--include-build-deps`, `--pin`, `--no-deps`, `--include-upstream`, `--auto-retire`, `--keep-last`, `--publish-channel`, `--dry-run`) |
| `sign [flags] <target...>` | Compute canonical Nix Ed25519 signature(s) offline with the embedded key (`--store`, `--recursive`) |
| `retire [flags]` | Mark release root(s) retired (`--app`, `--version` or `--keep-last N`, `--arch`, `--force`) |
| `pin <id \| app@version>` | Pin a root so `retire` and `gc` never remove its closure |
| `unpin <id \| app@version>` | Remove pin from a root |
| `gc [flags]` | Delete dead store paths past grace window from R2 (`.narinfo` first, shared `.nar.zst` refcount-checked; `--dry-run`, `--grace-days N`, `--reconcile-r2`) |
| `status` | Show bucket, public key, DB path, active/pinned/retired roots, live vs. dead storage, channels, and timestamps |
| `list` | List tracked `--roots` (with optional `--app`), `--live`, `--dead`, or `--channels` |
| `verify` | Check SQLite integrity + local graph completeness (`--remote` also verifies every live object and channel via R2 `HEAD`) |
| `channels [list\|publish\|delete]` | Manage OTA channel manifests at `channels/<name>.json` |
| `pubkey` | Print the derived Nix public key (`cache.spectre.foo-1:<base64>`) |
| `url` | Print the public cache HTTPS URL (`https://cache.spectre.foo`) for build scripts |
| `keygen [--name <name>]` | Pure-Go Nix Ed25519 keypair generator |
| `backup-db [--output <file>] [--to-r2]` | Snapshot `state.db` via `VACUUM INTO` locally and/or to `_meta/state.db.zst` in R2 |
| `restore-db [--force]` | Download `_meta/state.db.zst`, verify SQLite integrity, and atomically restore `state.db` |

---

## 3. Common Workflows

### Push an app flake (`wisp`, `keyboard`, `settings`, `files`, `calendar`)

```bash
cd codes/apps/keyboard
nix build
../../../tools/nix-cache/dist/spectre-nix-cache push \
  --app keyboard \
  --version "$(cat .version)" \
  --arch aarch64-linux \
  --auto-retire --keep-last 3 \
  ./result
```

### Reuse across `poco-f1` and `pixel-4a` in `codes/os/spectre-nix` (`SPECTRE_NIX_CACHE_BIN`)

`codes/os/spectre-nix` reads **`SPECTRE_NIX_CACHE_BIN`** (auto-detecting `tools/nix-cache/dist/spectre-nix-cache` if unset). When set:
- Nix automatically pulls cached cross-compiled libraries (`qt5`, `webkitgtk_6_0`, `ffmpeg_8`, `systemd`, `mesa`, `gtk4`, `*-dev`, Cargo vendor layers, `wisp`, `keyboard`) using `url` and `pubkey` from the binary.
- Builds automatically push **both runtime and build-time layers (`--include-build-deps`)** tracked in SQLite `root_layers` so shared libs stay live while either `p4a` or `f1` needs them, and become reclaimable by `gc` once all owners retire.
- Built OS images also get `extra-substituters` and `extra-trusted-public-keys` configured for OTA updates.

```bash
export SPECTRE_NIX_CACHE_BIN="/path/to/tools/nix-cache/dist/spectre-nix-cache"

# Build Pixel 4a (automatically pulls & pushes runtime + build layers)
make -C codes/os/spectre-nix build DEVICE=pixel-4a

# Build Poco F1 (automatically reuses webkitgtk_6_0, qt5, ffmpeg_8, systemd, mesa, wisp, keyboard!)
make -C codes/os/spectre-nix build DEVICE=poco-f1 PANEL=tianma

# Optional env overrides:
#   SPECTRE_NIX_CACHE_PUSH=0          # pull-only (skip uploads)
#   SPECTRE_NIX_CACHE_CHANNEL=f1-stable
#   SPECTRE_NIX_CACHE_KEEP_LAST=3
```

Manual push of runtime + build-time layers for any target or `.drv`:

```bash
./tools/nix-cache/dist/spectre-nix-cache push \
  --store codes/os/nix-store \
  --include-build-deps \
  --app spectre-p4a \
  --version "$(date -u +%Y%m%d-%H%M)" \
  --arch aarch64-linux \
  --auto-retire --keep-last 3 \
  --publish-channel p4a-stable \
  /nix/store/<hash>-nixos-system-spectre-p4a
```

### Automated frequent incremental update check (`diff --exit-code` + `push` + `gc`)

```bash
#!/usr/bin/env bash
set -euo pipefail

CACHE="./tools/nix-cache/dist/spectre-nix-cache"
STORE="codes/os/nix-store"
TOPLEVEL="$1"
VERSION="$(date -u +%Y%m%d-%H%M%S)"

# Exit code 0 = zero new delta layers; exit code 2 = new layers ready to upload
if "$CACHE" diff --store "$STORE" --exit-code "$TOPLEVEL"; then
  echo "No new Nix store layers to upload."
  exit 0
fi

"$CACHE" push \
  --store "$STORE" \
  --app spectre-p4a \
  --version "$VERSION" \
  --arch aarch64-linux \
  --auto-retire --keep-last 3 \
  --publish-channel p4a-stable \
  "$TOPLEVEL"

# Reclaim dead paths older than the grace window and back up state.db to R2
"$CACHE" gc
"$CACHE" backup-db --to-r2
```

### Consume on NixOS / SpectreOS devices

Add to `configuration.nix` (or `~/.config/nix/nix.conf`):

```nix
nix.settings = {
  extra-substituters = [ "https://cache.spectre.foo" ];
  extra-trusted-public-keys = [
    "cache.spectre.foo-1:<OUTPUT_OF_spectre-nix-cache_pubkey>"
  ];
};
```

Fast delta OTA update on a SpectreOS device from a published channel:

```bash
TOPLEVEL="$(curl -fsSL https://cache.spectre.foo/channels/f1-stable.json | jq -r .toplevel)"
nix --extra-experimental-features nix-command build --no-link --max-jobs 0 "$TOPLEVEL"
sudo nix-env -p /nix/var/nix/profiles/system --set "$TOPLEVEL"
sudo "$TOPLEVEL/bin/switch-to-configuration" boot
```
